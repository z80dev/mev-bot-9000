//! Transaction parser for mempool monitoring

use ethers::types::Transaction;
use flume::Receiver;
use std::sync::Arc;
use tracing::{debug, trace};

use crate::types::MempoolTx;
use crate::strategies::StrategyEngine;
use crate::monitoring::MetricsCollector;
use crate::contracts::abis::selectors;

/// Parses and filters mempool transactions
pub struct TransactionParser {
    worker_count: usize,
}

/// Parsed transaction with extracted information
#[derive(Debug, Clone)]
pub struct ParsedTx {
    pub mempool_tx: MempoolTx,
    pub is_swap: bool,
    pub dex_targets: Vec<String>,
    pub value_eth: f64,
    pub gas_price_gwei: f64,
    pub is_contract_call: bool,
    pub method_id: Option<String>,
}

impl TransactionParser {
    pub fn new(worker_count: usize) -> Self {
        Self { worker_count }
    }

    pub async fn run_worker(
        &self,
        worker_id: usize,
        receiver: Receiver<MempoolTx>,
        strategy_engine: Arc<StrategyEngine>,
        metrics: Arc<MetricsCollector>,
    ) {
        trace!("Parser worker {} started", worker_id);

        while let Ok(mempool_tx) = receiver.recv_async().await {
            let start = std::time::Instant::now();
            
            // Parse transaction
            let parsed = self.parse_transaction(&mempool_tx);
            
            // Update metrics
            let parse_time = start.elapsed().as_micros() as u64;
            metrics.record_parse_time(parse_time).await;

            // Route to strategy engine if relevant
            if self.is_relevant(&parsed) {
                trace!(
                    "Worker {}: Relevant tx {} (swap: {}, value: {:.4} ETH)",
                    worker_id,
                    mempool_tx.hash,
                    parsed.is_swap,
                    parsed.value_eth
                );
                
                if let Err(e) = strategy_engine.submit_transaction(parsed).await {
                    debug!("Failed to submit to strategy engine: {}", e);
                }
            }
        }

        trace!("Parser worker {} stopped", worker_id);
    }

    fn parse_transaction(&self, mempool_tx: &MempoolTx) -> ParsedTx {
        let tx = &mempool_tx.tx;
        
        // Extract method ID from data
        let method_id = tx.input.0.get(0..4).map(|bytes| {
            hex::encode(bytes)
        });

        // Check if it's a contract call
        let is_contract_call = tx.to.map(|to| !to.as_fixed_bytes().iter().all(|&b| b == 0)).unwrap_or(false);

        // Detect DEX targets based on method signatures
        let dex_targets = self.detect_dex_targets(&tx.input.0, tx.to);
        let is_swap = !dex_targets.is_empty();

        // Convert values
        let value_eth = ethers::utils::format_ether(tx.value).parse::<f64>().unwrap_or(0.0);
        let gas_price_gwei = tx.gas_price
            .map(|g| ethers::utils::format_units(g, "gwei").unwrap_or_default().parse::<f64>().unwrap_or(0.0))
            .unwrap_or(0.0);

        ParsedTx {
            mempool_tx: mempool_tx.clone(),
            is_swap,
            dex_targets,
            value_eth,
            gas_price_gwei,
            is_contract_call,
            method_id,
        }
    }

    fn detect_dex_targets(&self, data: &[u8], to: Option<ethers::types::Address>) -> Vec<String> {
        let mut targets = Vec::new();

        if data.len() < 4 {
            return targets;
        }

        let selector = &data[0..4];

        // Uniswap V2 / SushiSwap swap methods
        let uniswap_v2_selectors = [
            0x47, 0x2b, 0x43, 0xf3, // swapExactTokensForTokens
            0x88, 0x03, 0xdb, 0xee, // swapTokensForExactTokens
            0x7f, 0xf3, 0x6a, 0xb5, // swapExactETHForTokens
            0x18, 0xcb, 0xaf, 0xe5, // swapExactTokensForETH
            0xb6, 0xf9, 0xde, 0x95, // swapExactTokensForTokensSupportingFeeOnTransferTokens
            0x79, 0x1a, 0xc9, 0x47, // swapExactTokensForETHSupportingFeeOnTransferTokens
        ];

        // Uniswap V3 methods
        let uniswap_v3_selectors = [
            0x41, 0x4b, 0xf3, 0x89, // exactInputSingle
            0xb8, 0x58, 0x18, 0x3f, // exactOutputSingle
            0xc0, 0x4b, 0x8d, 0x59, // exactInput
            0xf2, 0x8c, 0x04, 0x98, // exactOutput
        ];

        // Curve methods
        let curve_selectors = [
            0x3d, 0xf0, 0x21, 0x24, // exchange
            0xa6, 0x41, 0x7e, 0xd6, // exchange_underlying
        ];

        if uniswap_v2_selectors.chunks(4).any(|s| s == selector) {
            targets.push("uniswap_v2".to_string());
        }
        if uniswap_v3_selectors.chunks(4).any(|s| s == selector) {
            targets.push("uniswap_v3".to_string());
        }
        if curve_selectors.chunks(4).any(|s| s == selector) {
            targets.push("curve".to_string());
        }

        targets
    }

    fn is_relevant(&self, parsed: &ParsedTx) -> bool {
        // Filter criteria for relevant transactions
        if !parsed.is_swap && parsed.value_eth < 0.01 {
            return false;
        }

        if parsed.gas_price_gwei > 500.0 {
            // Too expensive
            return false;
        }

        true
    }
}
