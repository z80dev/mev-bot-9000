//! MEV Strategy Engine
//! 
//! High-performance strategy detection with multiple MEV extraction methods:
//! - Atomic arbitrage across DEXs
//! - Backrunning large swaps
//! - Liquidation opportunities
//! - JIT (Just-In-Time) liquidity provision
//! - Multi-hop path finding

use anyhow::Result;
use async_trait::async_trait;
use dashmap::DashMap;
use ethers::types::U256;
use priority_queue::PriorityQueue;
use std::cmp::Reverse;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, error, info, trace, warn};

use crate::config::StrategiesConfig;
use crate::ingestion::parser::ParsedTx;
use crate::risk::RiskManager;
use crate::monitoring::MetricsCollector;
use crate::types::{Opportunity, OpportunityId, StrategyType};

mod arbitrage;
mod backrun;
mod liquidation;
mod jit_liquidity;
mod path_finder;
mod sandwich;

pub use arbitrage::ArbitrageStrategy;
pub use backrun::BackrunStrategy;
pub use liquidation::LiquidationStrategy;
pub use jit_liquidity::JitLiquidityStrategy;
pub use path_finder::{PathFinder, SwapPath};

/// Strategy trait for MEV extraction
#[async_trait]
pub trait Strategy: Send + Sync {
    /// Strategy type identifier
    fn strategy_type(&self) -> StrategyType;
    
    /// Analyze a parsed transaction for MEV opportunities
    async fn analyze(&self, parsed: &ParsedTx) -> Result<Option<Opportunity>>;
    
    /// Check if strategy is enabled
    fn is_enabled(&self) -> bool;
    
    /// Get strategy priority (higher = more important)
    fn priority(&self) -> u32;
}

/// High-performance parallel strategy engine
pub struct StrategyEngine {
    config: StrategiesConfig,
    risk_manager: Arc<RiskManager>,
    metrics: Arc<MetricsCollector>,
    
    /// Registered strategies
    strategies: Vec<Arc<dyn Strategy>>,
    
    /// Opportunity queue with priority ordering
    opportunity_queue: Arc<RwLock<PriorityQueue<OpportunityId, Reverse<u64>>>>,
    
    /// Stored opportunities
    opportunities: Arc<DashMap<OpportunityId, Opportunity>>,
    
    /// Transaction processing channel
    tx_receiver: flume::Receiver<ParsedTx>,
    tx_sender: flume::Sender<ParsedTx>,
}

impl StrategyEngine {
    pub async fn new(
        config: &StrategiesConfig,
        risk_manager: Arc<RiskManager>,
        metrics: Arc<MetricsCollector>,
    ) -> Result<Self> {
        let (tx_sender, tx_receiver) = flume::bounded(config.queue_capacity);
        
        let opportunity_queue = Arc::new(RwLock::new(PriorityQueue::new()));
        let opportunities = Arc::new(DashMap::new());
        
        // Initialize strategies
        let mut strategies: Vec<Arc<dyn Strategy>> = Vec::new();
        
        // Arbitrage strategy
        let arb = ArbitrageStrategy::new(&config.arb).await?;
        if arb.is_enabled() {
            strategies.push(Arc::new(arb));
            info!("Arbitrage strategy enabled");
        }
        
        // Liquidation strategy
        let liq = LiquidationStrategy::new(&config.liquidation).await?;
        if liq.is_enabled() {
            strategies.push(Arc::new(liq));
            info!("Liquidation strategy enabled");
        }
        
        // Backrun strategy
        let backrun = BackrunStrategy::new(&config.arb).await?;
        if backrun.is_enabled() {
            strategies.push(Arc::new(backrun));
            info!("Backrun strategy enabled");
        }
        
        // JIT liquidity strategy
        let jit = JitLiquidityStrategy::new(&config.arb).await?;
        if jit.is_enabled() {
            strategies.push(Arc::new(jit));
            info!("JIT liquidity strategy enabled");
        }
        
        info!("Strategy engine initialized with {} strategies", strategies.len());
        
        Ok(Self {
            config: config.clone(),
            risk_manager,
            metrics,
            strategies,
            opportunity_queue,
            opportunities,
            tx_receiver,
            tx_sender,
        })
    }
    
    /// Submit a transaction for analysis
    pub async fn submit_transaction(&self, parsed: ParsedTx) -> Result<()> {
        if let Err(e) = self.tx_sender.try_send(parsed) {
            self.metrics.record_dropped_opportunity("queue_full").await;
            anyhow::bail!("Strategy queue full: {}", e);
        }
        Ok(())
    }
    
    /// Get next highest priority opportunity
    pub async fn next_opportunity(&self) -> Option<Opportunity> {
        let mut queue = self.opportunity_queue.write().await;
        
        // Clean expired opportunities
        let now = std::time::Instant::now();
        let to_remove: Vec<_> = queue
            .iter()
            .filter(|(id, _)| {
                self.opportunities
                    .get(id)
                    .map(|opp| now > opp.deadline)
                    .unwrap_or(true)
            })
            .map(|(id, _)| *id)
            .collect();
        
        for id in to_remove {
            queue.remove(&id);
            self.opportunities.remove(&id);
        }
        
        // Get highest priority opportunity
        if let Some((id, _)) = queue.pop() {
            self.opportunities.remove(&id).map(|(_, opp)| opp)
        } else {
            None
        }
    }
    
    /// Run the strategy engine
    pub async fn run(self: Arc<Self>) -> Result<()> {
        info!("Strategy engine started with {} workers", self.config.worker_count);
        
        let mut handles = Vec::new();
        
        // Spawn worker tasks
        for worker_id in 0..self.config.worker_count {
            let engine = self.clone();
            let handle = tokio::spawn(async move {
                engine.worker_loop(worker_id).await;
            });
            handles.push(handle);
        }
        
        // Wait for all workers
        for handle in handles {
            if let Err(e) = handle.await {
                error!("Strategy worker failed: {}", e);
            }
        }
        
        Ok(())
    }
    
    async fn worker_loop(&self, worker_id: usize) {
        trace!("Strategy worker {} started", worker_id);
        
        while let Ok(parsed) = self.tx_receiver.recv_async().await {
            let start = std::time::Instant::now();
            
            // Check circuit breakers
            if !self.risk_manager.can_execute().await {
                warn!("Circuit breaker active, skipping analysis");
                continue;
            }
            
            // Run all strategies in parallel
            let mut strategy_futures = Vec::new();
            
            for strategy in &self.strategies {
                let strategy = strategy.clone();
                let parsed = parsed.clone();
                
                let future = async move {
                    match strategy.analyze(&parsed).await {
                        Ok(Some(opp)) => Some((strategy.strategy_type(), opp)),
                        Ok(None) => None,
                        Err(e) => {
                            trace!("Strategy analysis error: {}", e);
                            None
                        }
                    }
                };
                
                strategy_futures.push(future);
            }
            
            // Execute all strategies concurrently
            let results: Vec<_> = futures::future::join_all(strategy_futures).await;
            
            // Process results
            for result in results.into_iter().flatten() {
                let (strategy_type, opp) = result;
                
                self.metrics.record_opportunity_found(&format!("{:?}", strategy_type)).await;
                
                if self.validate_opportunity(&opp).await {
                    self.queue_opportunity(opp).await;
                }
            }
            
            // Record processing time
            let process_time = start.elapsed().as_micros() as u64;
            self.metrics.record_strategy_time(process_time).await;
        }
        
        trace!("Strategy worker {} stopped", worker_id);
    }
    
    async fn validate_opportunity(&self, opp: &Opportunity) -> bool {
        // Check validity
        if !opp.is_valid() {
            trace!("Opportunity {} expired", opp.id);
            return false;
        }
        
        // Check profit threshold
        if opp.expected_profit == ethers::types::U256::zero() {
            return false;
        }
        
        // Check gas price limits
        let max_gas = ethers::types::U256::from(self.config.arb.max_gas_price_gwei) 
            * ethers::types::U256::from(1_000_000_000u64);
        
        for tx in &opp.transactions {
            if let Some(gas_price) = tx.max_fee_per_gas {
                if gas_price > max_gas {
                    trace!("Opportunity {} gas price too high", opp.id);
                    return false;
                }
            }
        }
        
        // Risk validation
        if !self.risk_manager.validate_opportunity(opp).await {
            trace!("Opportunity {} failed risk validation", opp.id);
            return false;
        }
        
        true
    }
    
    async fn queue_opportunity(&self, opp: Opportunity) {
        let id = opp.id;
        
        // Calculate priority score
        let priority = self.calculate_priority(&opp);
        
        // Store opportunity
        self.opportunities.insert(id, opp);
        
        // Add to priority queue
        let mut queue = self.opportunity_queue.write().await;
        queue.push(id, Reverse(priority));
        
        self.metrics.update_queue_size(self.opportunities.len()).await;
        
        trace!("Queued opportunity {} with priority {}", id, priority);
    }
    
    /// Calculate priority score for opportunity
    fn calculate_priority(&self, opp: &Opportunity) -> u64 {
        // Priority factors:
        // 1. Expected profit (higher = better)
        // 2. Time remaining (shorter = higher priority)
        // 3. Strategy type priority
        
        let profit_score: u64 = if opp.expected_profit <= U256::from(u64::MAX) {
            opp.expected_profit.as_u64()
        } else {
            u64::MAX
        };
        
        let time_remaining_ms = opp.time_remaining().as_millis() as u64;
        let urgency_score = if time_remaining_ms > 0 {
            10_000_000_000 / time_remaining_ms.min(10_000_000_000)
        } else {
            u64::MAX
        };
        
        let type_multiplier = match opp.strategy {
            StrategyType::Liquidation => 10,  // Liquidations are time-sensitive
            StrategyType::Sandwich => 5,       // Sandwiches need quick execution
            StrategyType::Arbitrage => 3,      // Regular arbitrage
            StrategyType::Backrun => 2,        // Backruns have more flexibility
            _ => 1,
        };
        
        (profit_score + urgency_score) * type_multiplier as u64
    }
    
    /// Get current opportunity count
    pub async fn opportunity_count(&self) -> usize {
        self.opportunities.len()
    }
    
    /// Clear all opportunities (emergency use)
    pub async fn clear_opportunities(&self) {
        self.opportunities.clear();
        let mut queue = self.opportunity_queue.write().await;
        queue.clear();
        self.metrics.update_queue_size(0).await;
    }
}

/// Opportunity filter criteria
#[derive(Debug, Clone)]
pub struct OpportunityFilter {
    pub min_profit_wei: ethers::types::U256,
    pub max_gas_price_gwei: u64,
    pub allowed_strategies: Vec<StrategyType>,
    pub max_slippage_bps: u32,
}

impl Default for OpportunityFilter {
    fn default() -> Self {
        Self {
            min_profit_wei: ethers::types::U256::from(1_000_000_000_000_000u64), // 0.001 ETH
            max_gas_price_gwei: 500,
            allowed_strategies: vec![
                StrategyType::Arbitrage,
                StrategyType::Liquidation,
                StrategyType::Backrun,
            ],
            max_slippage_bps: 100, // 1%
        }
    }
}

/// Helper functions for strategy calculations
pub mod calc {
    use ethers::types::U256;
    
    /// Calculate optimal arbitrage amount using constant product formula
    pub fn calc_optimal_arb_amount(
        reserve_in: U256,
        reserve_out: U256,
        fee_bps: u32,
    ) -> Option<U256> {
        // For Uniswap V2: optimal = sqrt((reserve_in * reserve_out * fee) / (1 - fee)) - reserve_in
        let fee_factor = U256::from(10_000 - fee_bps);
        let numerator = reserve_in * reserve_out * U256::from(fee_bps);
        let denominator = U256::from(10_000);
        
        let sqrt_term = integer_sqrt(numerator / denominator)?;
        
        if sqrt_term > reserve_in {
            Some(sqrt_term - reserve_in)
        } else {
            None
        }
    }
    
    /// Integer square root using Newton's method
    fn integer_sqrt(n: U256) -> Option<U256> {
        if n.is_zero() {
            return Some(U256::zero());
        }
        
        let mut x = n;
        let mut y = (x + U256::one()) / U256::from(2);
        
        while y < x {
            x = y;
            y = (x + n / x) / U256::from(2);
        }
        
        Some(x)
    }
    
    /// Calculate output amount for constant product AMM
    pub fn get_amount_out(
        amount_in: U256,
        reserve_in: U256,
        reserve_out: U256,
        fee_bps: u32,
    ) -> Option<U256> {
        if reserve_in.is_zero() || reserve_out.is_zero() {
            return None;
        }
        
        let amount_in_with_fee = amount_in * U256::from(10_000 - fee_bps);
        let numerator = amount_in_with_fee * reserve_out;
        let denominator = reserve_in * U256::from(10_000) + amount_in_with_fee;
        
        Some(numerator / denominator)
    }
    
    /// Calculate input amount for constant product AMM
    pub fn get_amount_in(
        amount_out: U256,
        reserve_in: U256,
        reserve_out: U256,
        fee_bps: u32,
    ) -> Option<U256> {
        if reserve_in.is_zero() || reserve_out.is_zero() || amount_out >= reserve_out {
            return None;
        }
        
        let numerator = reserve_in * amount_out * U256::from(10_000);
        let denominator = (reserve_out - amount_out) * U256::from(10_000 - fee_bps);
        
        Some(numerator / denominator + U256::one())
    }
    
    /// Calculate price impact
    pub fn calc_price_impact(amount_in: U256, reserve: U256) -> f64 {
        if reserve.is_zero() {
            return 0.0;
        }
        
        let impact = amount_in.as_u128() as f64 / reserve.as_u128() as f64;
        impact.min(1.0) * 100.0 // Return as percentage
    }
    
    /// Calculate optimal gas price for inclusion
    pub fn optimal_gas_price(
        base_fee: U256,
        priority_fee_percentile: f64,
    ) -> U256 {
        let priority_fee = U256::from((priority_fee_percentile * 1e9) as u64);
        base_fee + priority_fee
    }
}
