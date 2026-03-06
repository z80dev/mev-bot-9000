//! Backrun Strategy
//! 
//! Detects large pending transactions and submits backrun transactions
//! to capture price movements. Works with MEV-Share for private execution.

use anyhow::Result;
use async_trait::async_trait;
use ethers::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;
use tracing::{debug, trace, warn};

use crate::config::ArbitrageConfig;
use crate::contracts::abis::selectors;
use crate::ingestion::parser::ParsedTx;
use crate::strategies::{calc, Strategy};
use crate::types::*;

/// Backrun strategy for capturing price movements
pub struct BackrunStrategy {
    config: ArbitrageConfig,
    /// Minimum trade size to consider (in ETH)
    min_trade_size_eth: f64,
    /// Price impact threshold to trigger backrun
    min_price_impact_bps: u32,
    /// Recent large transactions cache
    large_swaps: Arc<RwLock<HashMap<H256, LargeSwap>>>,
    /// Token price impact trackers
    price_impacts: Arc<RwLock<HashMap<Address, PriceImpactState>>>,
}

#[derive(Debug, Clone)]
struct LargeSwap {
    tx_hash: H256,
    token_in: Address,
    token_out: Address,
    amount_in: U256,
    estimated_impact: f64,
    detected_at: Instant,
    pool: Address,
}

#[derive(Debug, Clone)]
struct PriceImpactState {
    token: Address,
    recent_swaps: Vec<SwapImpact>,
    cumulative_impact: f64,
    last_update: Instant,
}

#[derive(Debug, Clone)]
struct SwapImpact {
    direction: ImpactDirection,
    amount: U256,
    impact_bps: f64,
    timestamp: Instant,
}

#[derive(Debug, Clone, Copy)]
enum ImpactDirection {
    Buy,   // Buying the token (price goes up)
    Sell,  // Selling the token (price goes down)
}

/// Backrun opportunity
#[derive(Debug, Clone)]
struct BackrunOpportunity {
    target_tx: H256,
    token: Address,
    direction: BackrunDirection,
    expected_price_change: f64,
    optimal_size: U256,
    target_pool: Address,
}

#[derive(Debug, Clone, Copy)]
enum BackrunDirection {
    Buy,   // Buy after a large sell
    Sell,  // Sell after a large buy
}

#[async_trait]
impl Strategy for BackrunStrategy {
    fn strategy_type(&self) -> StrategyType {
        StrategyType::Backrun
    }
    
    fn is_enabled(&self) -> bool {
        self.config.enabled
    }
    
    fn priority(&self) -> u32 {
        50 // Medium priority
    }
    
    async fn analyze(&self, parsed: &ParsedTx) -> Result<Option<Opportunity>> {
        if !parsed.is_swap {
            return Ok(None);
        }
        
        // Check if this is a large swap
        if parsed.value_eth < self.min_trade_size_eth {
            return Ok(None);
        }
        
        trace!("Analyzing backrun for large swap: {:?}", parsed.mempool_tx.hash);
        
        // Calculate price impact
        let impact = self.calculate_price_impact(parsed).await?;
        
        if impact.impact_bps < self.min_price_impact_bps {
            return Ok(None);
        }
        
        // Store large swap
        let large_swap = LargeSwap {
            tx_hash: parsed.mempool_tx.hash,
            token_in: impact.token_in,
            token_out: impact.token_out,
            amount_in: impact.amount_in,
            estimated_impact: impact.impact_bps as f64 / 100.0,
            detected_at: Instant::now(),
            pool: impact.pool,
        };
        
        self.large_swaps.write().await.insert(
            parsed.mempool_tx.hash,
            large_swap.clone(),
        );
        
        // Generate backrun opportunity
        let backrun = self.generate_backrun(&large_swap).await?;
        
        if let Some(opp) = backrun {
            if self.validate_backrun(&opp).await? {
                let opportunity = self.build_opportunity(&opp, parsed).await?;
                return Ok(Some(opportunity));
            }
        }
        
        Ok(None)
    }
}

impl BackrunStrategy {
    pub async fn new(config: &ArbitrageConfig) -> Result<Self> {
        Ok(Self {
            config: config.clone(),
            min_trade_size_eth: 5.0,  // 5 ETH minimum
            min_price_impact_bps: 30, // 0.3% minimum impact
            large_swaps: Arc::new(RwLock::new(HashMap::new())),
            price_impacts: Arc::new(RwLock::new(HashMap::new())),
        })
    }
    
    async fn calculate_price_impact(&self, parsed: &ParsedTx) -> Result<PriceImpact> {
        let tx = &parsed.mempool_tx.tx;
        
        // Decode the swap to get details
        let (token_in, token_out, amount_in, pool) = self.decode_swap_details(parsed)?;
        
        // Estimate price impact based on pool liquidity
        // In production, query actual pool reserves
        let estimated_liquidity = U256::from(1_000_000_000_000_000_000_000u128); // 1000 ETH
        let impact_bps = ((amount_in.as_u128() as f64 / estimated_liquidity.as_u128() as f64) 
            * 10_000.0) as u32;
        
        Ok(PriceImpact {
            token_in,
            token_out,
            amount_in,
            impact_bps,
            pool,
        })
    }
    
    fn decode_swap_details(&self, parsed: &ParsedTx) -> Result<(Address, Address, U256, Address)> {
        let tx = &parsed.mempool_tx.tx;
        
        // Extract from transaction data
        // This is simplified - production would properly decode each DEX type
        let data = &tx.input.0;
        
        if data.len() < 4 {
            anyhow::bail!("Invalid transaction data");
        }
        
        let selector = &data[0..4];
        
        // Default values
        let token_in = Address::from_low_u64_be(0);
        let token_out = Address::from_low_u64_be(0);
        let amount_in = if tx.value > U256::zero() {
            tx.value
        } else {
            U256::from(10_000_000_000_000_000_000u64) // 10 ETH default
        };
        let pool = tx.to.unwrap_or_default();
        
        Ok((token_in, token_out, amount_in, pool))
    }
    
    async fn generate_backrun(&self, large_swap: &LargeSwap) -> Result<Option<BackrunOpportunity>> {
        // Determine backrun direction
        // If large swap is buying token A, we should sell token A after
        // If large swap is selling token A, we should buy token A after
        
        let direction = BackrunDirection::Sell; // Simplified
        
        // Calculate expected price change
        let expected_change = large_swap.estimated_impact;
        
        // Calculate optimal backrun size
        let optimal_size = self.calculate_optimal_backrun_size(large_swap).await?;
        
        if optimal_size == U256::zero() {
            return Ok(None);
        }
        
        Ok(Some(BackrunOpportunity {
            target_tx: large_swap.tx_hash,
            token: large_swap.token_out,
            direction,
            expected_price_change: expected_change,
            optimal_size,
            target_pool: large_swap.pool,
        }))
    }
    
    async fn calculate_optimal_backrun_size(&self, large_swap: &LargeSwap) -> Result<U256> {
        // Optimal size depends on:
        // 1. Size of the target swap
        // 2. Expected price impact
        // 3. Available liquidity
        
        // Conservative approach: backrun with 10-20% of target size
        let factor = U256::from(15); // 15%
        let optimal = large_swap.amount_in * factor / U256::from(100);
        
        // Cap at reasonable limits
        let max_size = U256::from(100_000_000_000_000_000_000u128); // 100 ETH
        let min_size = U256::from(1_000_000_000_000_000_000u64); // 1 ETH
        
        if optimal < min_size {
            Ok(U256::zero())
        } else {
            Ok(optimal.min(max_size))
        }
    }
    
    async fn validate_backrun(&self, backrun: &BackrunOpportunity) -> Result<bool> {
        // Check if target transaction is still pending
        let swaps = self.large_swaps.read().await;
        if !swaps.contains_key(&backrun.target_tx) {
            return Ok(false);
        }
        
        // Check expected profit
        if backrun.expected_price_change < 0.1 {
            return Ok(false); // Less than 0.1% expected change
        }
        
        Ok(true)
    }
    
    async fn build_opportunity(
        &self,
        backrun: &BackrunOpportunity,
        parsed: &ParsedTx,
    ) -> Result<Opportunity> {
        let id = OpportunityId::random();
        let now = Instant::now();
        
        // Calculate expected profit
        let profit_wei = backrun.optimal_size 
            * U256::from((backrun.expected_price_change * 100.0) as u64) 
            / U256::from(10_000);
        
        let metadata = BackrunMetadata {
            target_tx_hash: backrun.target_tx,
            target_address: parsed.mempool_tx.tx.from,
        };
        
        // Build backrun transactions
        let transactions = self.build_backrun_transactions(backrun).await?;
        
        // Gas estimate for single swap
        let gas_estimate = U256::from(150_000u64);
        
        Ok(Opportunity {
            id,
            strategy: StrategyType::Backrun,
            timestamp: now,
            deadline: now + Duration::from_secs(6), // Very short window
            priority: (backrun.expected_price_change * 1000.0) as u32 + 1000, // High priority
            expected_profit: profit_wei,
            gas_estimate,
            target_block: None,
            transactions,
            metadata: OpportunityMetadata::Backrun(metadata),
        })
    }
    
    async fn build_backrun_transactions(
        &self,
        backrun: &BackrunOpportunity,
    ) -> Result<Vec<BundleTransaction>> {
        let mut transactions = Vec::new();
        
        // Build swap transaction to backrun
        transactions.push(BundleTransaction {
            to: backrun.target_pool,
            data: self.encode_backrun_swap(backrun)?,
            value: U256::zero(),
            gas_limit: U256::from(200_000u64),
            gas_price: None,
            max_fee_per_gas: Some(U256::from(100_000_000_000u64)),
            max_priority_fee_per_gas: Some(U256::from(5_000_000_000u64)),
        });
        
        Ok(transactions)
    }
    
    fn encode_backrun_swap(&self, backrun: &BackrunOpportunity) -> Result<Bytes> {
        // Encode swap based on direction
        match backrun.direction {
            BackrunDirection::Buy => {
                // Buy the token after a sell
            }
            BackrunDirection::Sell => {
                // Sell the token after a buy
            }
        }
        
        Ok(Bytes::from(vec![]))
    }
    
    /// Clean up old swap records
    pub async fn cleanup_old_swaps(&self) {
        let mut swaps = self.large_swaps.write().await;
        let now = Instant::now();
        swaps.retain(|_, swap| now.duration_since(swap.detected_at) < Duration::from_secs(60));
    }
}

#[derive(Debug, Clone)]
struct PriceImpact {
    token_in: Address,
    token_out: Address,
    amount_in: U256,
    impact_bps: u32,
    pool: Address,
}
