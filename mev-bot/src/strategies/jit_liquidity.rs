//! Just-In-Time (JIT) Liquidity Strategy
//! 
//! Provides liquidity immediately before a large swap and removes it after,
//! earning fees without impermanent loss risk.

use anyhow::Result;
use async_trait::async_trait;
use ethers::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;
use tracing::{debug, trace, warn};

use crate::config::ArbitrageConfig;
use crate::ingestion::parser::ParsedTx;
use crate::strategies::Strategy;
use crate::types::*;

/// JIT liquidity provision strategy
pub struct JitLiquidityStrategy {
    config: ArbitrageConfig,
    /// Minimum swap size to trigger JIT
    min_swap_size_eth: f64,
    /// Pool fee tier preference
    preferred_fee_tier: u32,
    /// Active JIT positions
    active_positions: Arc<RwLock<HashMap<H256, JitPosition>>>,
    /// Pool liquidity states
    pool_states: Arc<RwLock<HashMap<Address, PoolLiquidity>>>,
}

#[derive(Debug, Clone)]
struct JitPosition {
    position_id: H256,
    pool: Address,
    token0: Address,
    token1: Address,
    amount0: U256,
    amount1: U256,
    tick_lower: i32,
    tick_upper: i32,
    entry_price: f64,
    fees_earned: U256,
    opened_at: Instant,
}

#[derive(Debug, Clone)]
struct PoolLiquidity {
    pool: Address,
    token0: Address,
    token1: Address,
    sqrt_price_x96: U256,
    liquidity: u128,
    tick: i32,
    fee_growth_global0: U256,
    fee_growth_global1: U256,
    updated_at: Instant,
}

/// JIT opportunity
#[derive(Debug, Clone)]
struct JitOpportunity {
    target_swap: H256,
    pool: Address,
    token0: Address,
    token1: Address,
    optimal_range: (i32, i32),
    liquidity_amount: u128,
    expected_fees: U256,
}

#[async_trait]
impl Strategy for JitLiquidityStrategy {
    fn strategy_type(&self) -> StrategyType {
        StrategyType::Sandwich  // Reusing sandwich type for JIT
    }
    
    fn is_enabled(&self) -> bool {
        self.config.enabled
    }
    
    fn priority(&self) -> u32 {
        75 // High priority for JIT
    }
    
    async fn analyze(&self, parsed: &ParsedTx) -> Result<Option<Opportunity>> {
        if !parsed.is_swap {
            return Ok(None);
        }
        
        // Check swap size
        if parsed.value_eth < self.min_swap_size_eth {
            return Ok(None);
        }
        
        trace!("Analyzing JIT opportunity for swap: {:?}", parsed.mempool_tx.hash);
        
        // Calculate optimal JIT position
        let jit_opp = self.calculate_jit_opportunity(parsed).await?;
        
        if let Some(opp) = jit_opp {
            if self.validate_jit_opportunity(&opp).await? {
                let opportunity = self.build_opportunity(&opp, parsed).await?;
                return Ok(Some(opportunity));
            }
        }
        
        Ok(None)
    }
}

impl JitLiquidityStrategy {
    pub async fn new(config: &ArbitrageConfig) -> Result<Self> {
        Ok(Self {
            config: config.clone(),
            min_swap_size_eth: 10.0, // 10 ETH minimum
            preferred_fee_tier: 500, // 0.05%
            active_positions: Arc::new(RwLock::new(HashMap::new())),
            pool_states: Arc::new(RwLock::new(HashMap::new())),
        })
    }
    
    async fn calculate_jit_opportunity(&self, parsed: &ParsedTx) -> Result<Option<JitOpportunity>> {
        let tx = &parsed.mempool_tx.tx;
        
        // Extract pool and swap details
        let pool = tx.to.ok_or_else(|| anyhow::anyhow!("No pool address"))?;
        
        // Get pool state
        let pool_state = self.get_pool_state(pool).await?;
        
        // Calculate optimal tick range around current price
        let current_tick = pool_state.tick;
        let tick_spacing = self.get_tick_spacing(self.preferred_fee_tier);
        
        // Place ticks tightly around current price (narrow range = higher fee share)
        let tick_lower = ((current_tick - 10) / tick_spacing) * tick_spacing;
        let tick_upper = ((current_tick + 10) / tick_spacing) * tick_spacing;
        
        // Calculate liquidity amount based on swap size
        let swap_value = U256::from((parsed.value_eth * 1e18) as u128);
        let liquidity_amount = self.calculate_liquidity_amount(&pool_state, swap_value)?;
        
        // Estimate fees earned
        let expected_fees = self.estimate_fees(
            &pool_state,
            liquidity_amount,
            parsed.value_eth,
        ).await?;
        
        // Check if profitable
        let gas_cost = U256::from(300_000u64) * U256::from(50_000_000_000u64); // 300k gas @ 50 gwei
        if expected_fees <= gas_cost {
            return Ok(None);
        }
        
        // Extract tokens from pool
        let token0 = pool_state.token0;
        let token1 = pool_state.token1;
        
        Ok(Some(JitOpportunity {
            target_swap: parsed.mempool_tx.hash,
            pool,
            token0,
            token1,
            optimal_range: (tick_lower, tick_upper),
            liquidity_amount,
            expected_fees,
        }))
    }
    
    async fn get_pool_state(&self, pool: Address) -> Result<PoolLiquidity> {
        // Check cache first
        if let Some(state) = self.pool_states.read().await.get(&pool) {
            if state.updated_at.elapsed() < Duration::from_secs(30) {
                return Ok(state.clone());
            }
        }
        
        // In production, query pool contract for slot0 and liquidity
        // This is a placeholder
        let state = PoolLiquidity {
            pool,
            token0: Address::from_low_u64_be(0),
            token1: Address::from_low_u64_be(0),
            sqrt_price_x96: U256::from(2u64).pow(96.into()),
            liquidity: 0u128,
            tick: 0,
            fee_growth_global0: U256::zero(),
            fee_growth_global1: U256::zero(),
            updated_at: Instant::now(),
        };
        
        self.pool_states.write().await.insert(pool, state.clone());
        
        Ok(state)
    }
    
    fn get_tick_spacing(&self, fee_tier: u32) -> i32 {
        match fee_tier {
            100 => 1,    // 0.01%
            500 => 10,   // 0.05%
            3000 => 60,  // 0.3%
            10000 => 200,// 1%
            _ => 60,
        }
    }
    
    fn calculate_liquidity_amount(
        &self,
        pool_state: &PoolLiquidity,
        swap_value: U256,
    ) -> Result<u128> {
        // Calculate how much liquidity to provide
        // We want to provide proportional liquidity to capture meaningful fees
        
        // Simplified: provide liquidity equal to 5-10% of swap value
        let liquidity_value = swap_value / U256::from(20); // 5%
        
        // Convert to liquidity units
        // L = Δx * sqrt(P) = Δy / sqrt(P)
        let sqrt_price = (pool_state.sqrt_price_x96.as_u128() as f64) / (2f64.powi(96));
        let liquidity = (liquidity_value.as_u128() as f64 * sqrt_price) as u128;
        
        Ok(liquidity.max(1))
    }
    
    async fn estimate_fees(
        &self,
        pool_state: &PoolLiquidity,
        liquidity_amount: u128,
        swap_value_eth: f64,
    ) -> Result<U256> {
        // Fee calculation:
        // fees = swap_value * fee_tier * (our_liquidity / total_liquidity)
        
        let fee_tier = self.preferred_fee_tier as f64 / 10_000.0;
        let total_liquidity = pool_state.liquidity as f64;
        
        if total_liquidity == 0.0 {
            return Ok(U256::from((swap_value_eth * fee_tier * 1e18) as u128));
        }
        
        let our_share = liquidity_amount as f64 / total_liquidity;
        let estimated_fees = swap_value_eth * fee_tier * our_share;
        
        Ok(U256::from((estimated_fees * 1e18) as u128))
    }
    
    async fn validate_jit_opportunity(&self, opp: &JitOpportunity) -> Result<bool> {
        // Check if pool has sufficient liquidity
        let pool_state = self.get_pool_state(opp.pool).await?;
        
        if pool_state.liquidity == 0 {
            return Ok(false);
        }
        
        // Check if we're not already in this pool
        let positions = self.active_positions.read().await;
        for pos in positions.values() {
            if pos.pool == opp.pool {
                return Ok(false);
            }
        }
        
        // Check expected fees are positive
        if opp.expected_fees == U256::zero() {
            return Ok(false);
        }
        
        Ok(true)
    }
    
    async fn build_opportunity(
        &self,
        jit: &JitOpportunity,
        parsed: &ParsedTx,
    ) -> Result<Opportunity> {
        let id = OpportunityId::random();
        let now = Instant::now();
        
        let metadata = SandwichMetadata {
            victim_tx_hash: jit.target_swap,
            front_run: Some(self.build_mint_transaction(jit)),
            back_run: Some(self.build_burn_transaction(jit)),
        };
        
        // Build 3-transaction bundle: mint -> victim swap -> burn
        let mut transactions = Vec::new();
        
        // 1. Add liquidity (front-run)
        transactions.push(BundleTransaction {
            to: jit.pool,
            data: self.encode_mint(jit)?,
            value: U256::zero(),
            gas_limit: U256::from(250_000u64),
            gas_price: None,
            max_fee_per_gas: Some(U256::from(100_000_000_000u64)),
            max_priority_fee_per_gas: Some(U256::from(5_000_000_000u64)),
        });
        
        // 2. Remove liquidity (back-run) - will be placed after victim
        transactions.push(BundleTransaction {
            to: jit.pool,
            data: self.encode_burn(jit)?,
            value: U256::zero(),
            gas_limit: U256::from(200_000u64),
            gas_price: None,
            max_fee_per_gas: Some(U256::from(100_000_000_000u64)),
            max_priority_fee_per_gas: Some(U256::from(5_000_000_000u64)),
        });
        
        let gas_estimate = U256::from(450_000u64); // mint + burn
        
        Ok(Opportunity {
            id,
            strategy: StrategyType::Sandwich,
            timestamp: now,
            deadline: now + Duration::from_secs(6),
            priority: 2000, // Very high priority
            expected_profit: jit.expected_fees,
            gas_estimate,
            target_block: None,
            transactions,
            metadata: OpportunityMetadata::Sandwich(metadata),
        })
    }
    
    fn build_mint_transaction(&self, jit: &JitOpportunity) -> BundleTransaction {
        BundleTransaction {
            to: jit.pool,
            data: Bytes::default(),
            value: U256::zero(),
            gas_limit: U256::from(250_000u64),
            gas_price: None,
            max_fee_per_gas: Some(U256::from(100_000_000_000u64)),
            max_priority_fee_per_gas: Some(U256::from(5_000_000_000u64)),
        }
    }
    
    fn build_burn_transaction(&self, jit: &JitOpportunity) -> BundleTransaction {
        BundleTransaction {
            to: jit.pool,
            data: Bytes::default(),
            value: U256::zero(),
            gas_limit: U256::from(200_000u64),
            gas_price: None,
            max_fee_per_gas: Some(U256::from(100_000_000_000u64)),
            max_priority_fee_per_gas: Some(U256::from(5_000_000_000u64)),
        }
    }
    
    fn encode_mint(&self, jit: &JitOpportunity) -> Result<Bytes> {
        // Encode Uniswap V3 mint call
        // mint(address recipient, int24 tickLower, int24 tickUpper, uint128 amount, bytes data)
        Ok(Bytes::from(vec![]))
    }
    
    fn encode_burn(&self, jit: &JitOpportunity) -> Result<Bytes> {
        // Encode Uniswap V3 burn/collect call
        // burn(int24 tickLower, int24 tickUpper, uint128 amount)
        // collect(...)
        Ok(Bytes::from(vec![]))
    }
    
    /// Track active position
    pub async fn track_position(&self, position: JitPosition) {
        self.active_positions.write().await.insert(position.position_id, position);
    }
    
    /// Clean up old positions
    pub async fn cleanup_positions(&self) {
        let mut positions = self.active_positions.write().await;
        let now = Instant::now();
        positions.retain(|_, pos| now.duration_since(pos.opened_at) < Duration::from_secs(300));
    }
}
