//! Mempool ingestion and block monitoring

use anyhow::Result;
use ethers::providers::{Middleware, Provider, StreamExt, Ws};
use flume::{Sender, Receiver};
use futures::future::join_all;
use std::sync::Arc;
use tracing::{debug, error, info, trace, warn};

use crate::config::IngestionConfig;
use crate::types::{BlockInfo, MempoolTx};
use crate::strategies::StrategyEngine;
use crate::monitoring::MetricsCollector;

pub mod parser;
mod rpc_pool;

use parser::TransactionParser;
use rpc_pool::RpcPool;

/// Manages parallel mempool ingestion from multiple RPC sources
pub struct MempoolIngestion {
    config: IngestionConfig,
    rpc_pool: Arc<RpcPool>,
    parser: Arc<TransactionParser>,
    strategy_engine: Arc<StrategyEngine>,
    metrics: Arc<MetricsCollector>,
    tx_sender: Sender<MempoolTx>,
    tx_receiver: Receiver<MempoolTx>,
}

impl MempoolIngestion {
    pub async fn new(
        config: &IngestionConfig,
        strategy_engine: Arc<StrategyEngine>,
        metrics: Arc<MetricsCollector>,
    ) -> Result<Self> {
        let rpc_pool = Arc::new(RpcPool::new(&config.rpc_endpoints).await?);
        let parser = Arc::new(TransactionParser::new(config.parser_workers));
        
        let (tx_sender, tx_receiver) = flume::bounded(config.mempool_buffer_size);

        Ok(Self {
            config: config.clone(),
            rpc_pool,
            parser,
            strategy_engine,
            metrics,
            tx_sender,
            tx_receiver,
        })
    }
    
    pub async fn run(self) -> Result<()> {
        info!("Starting mempool ingestion with {} workers", self.config.websocket_connections);

        // Spawn parser workers
        let parser_handles: Vec<_> = (0..self.config.parser_workers)
            .map(|i| {
                let parser = self.parser.clone();
                let receiver = self.tx_receiver.clone();
                let strategy = self.strategy_engine.clone();
                let metrics = self.metrics.clone();
                
                tokio::spawn(async move {
                    parser.run_worker(i, receiver, strategy, metrics).await;
                })
            })
            .collect();

        // Spawn WebSocket connections
        let ws_handles: Vec<_> = (0..self.config.websocket_connections)
            .map(|i| {
                let rpc_pool = self.rpc_pool.clone();
                let sender = self.tx_sender.clone();
                let metrics = self.metrics.clone();
                
                tokio::spawn(async move {
                    Self::websocket_worker(i, rpc_pool, sender, metrics).await;
                })
            })
            .collect();

        // Spawn block monitor
        let block_handle = tokio::spawn({
            let rpc_pool = self.rpc_pool.clone();
            let metrics = self.metrics.clone();
            async move {
                Self::block_monitor(rpc_pool, metrics).await;
            }
        });

        // Wait for all tasks
        let mut all_handles = parser_handles;
        all_handles.extend(ws_handles);
        all_handles.push(block_handle);

        join_all(all_handles).await;

        Ok(())
    }

    async fn websocket_worker(
        id: usize,
        rpc_pool: Arc<RpcPool>,
        sender: Sender<MempoolTx>,
        metrics: Arc<MetricsCollector>,
    ) {
        info!("WebSocket worker {} started", id);
        
        loop {
            match Self::run_websocket_stream(id, rpc_pool.clone(), sender.clone(), metrics.clone()).await {
                Ok(_) => {
                    warn!("WebSocket worker {} stream ended, reconnecting...", id);
                }
                Err(e) => {
                    error!("WebSocket worker {} error: {}, reconnecting in 5s...", id, e);
                    metrics.record_rpc_error("websocket").await;
                    tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
                }
            }
        }
    }

    async fn run_websocket_stream(
        worker_id: usize,
        rpc_pool: Arc<RpcPool>,
        sender: Sender<MempoolTx>,
        metrics: Arc<MetricsCollector>,
    ) -> Result<()> {
        let provider = rpc_pool.get_ws_provider().await?;
        let source = format!("ws_worker_{}", worker_id);

        let mut stream = provider.subscribe_pending_txs().await?;
        info!("WebSocket worker {} subscribed to pending transactions", worker_id);

        while let Some(tx_hash) = stream.next().await {

            // Fetch full transaction
            match provider.get_transaction(tx_hash).await {
                Ok(Some(tx)) => {
                    let mempool_tx = MempoolTx {
                        hash: tx_hash,
                        tx,
                        source: source.clone(),
                        received_at: std::time::Instant::now(),
                    };

                    if let Err(e) = sender.try_send(mempool_tx) {
                        metrics.record_dropped_tx("channel_full").await;
                        debug!("Failed to queue transaction: {}", e);
                    } else {
                        metrics.record_mempool_tx(&source).await;
                    }
                }
                Ok(None) => {
                    debug!("Transaction {} not found", tx_hash);
                }
                Err(e) => {
                    debug!("Failed to fetch transaction {}: {}", tx_hash, e);
                }
            }
        }

        Ok(())
    }

    async fn block_monitor(
        rpc_pool: Arc<RpcPool>,
        metrics: Arc<MetricsCollector>,
    ) {
        info!("Block monitor started");

        loop {
            match Self::run_block_stream(rpc_pool.clone(), metrics.clone()).await {
                Ok(_) => {
                    warn!("Block stream ended, reconnecting...");
                }
                Err(e) => {
                    error!("Block monitor error: {}, reconnecting in 5s...", e);
                    metrics.record_rpc_error("block_stream").await;
                    tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
                }
            }
        }
    }

    async fn run_block_stream(
        rpc_pool: Arc<RpcPool>,
        metrics: Arc<MetricsCollector>,
    ) -> Result<()> {
        let provider = rpc_pool.get_ws_provider().await?;
        let mut stream = provider.subscribe_blocks().await?;

        while let Some(block) = stream.next().await {
            let block_info = BlockInfo {
                number: block.number.unwrap_or_default(),
                hash: block.hash.unwrap_or_default(),
                timestamp: block.timestamp.as_u64(),
                gas_used: block.gas_used,
                gas_limit: block.gas_limit,
                base_fee_per_gas: block.base_fee_per_gas,
                transactions: block.transactions,
            };

            metrics.record_block(&block_info).await;
            debug!(
                "New block: {} ({} txs, {} gas used)",
                block_info.number,
                block_info.transactions.len(),
                block_info.gas_used
            );
        }

        Ok(())
    }
}
