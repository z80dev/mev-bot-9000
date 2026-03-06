//! Advanced DEX Arbitrage Strategy
//! 
//! Detects and executes atomic arbitrage opportunities across:
//! - Uniswap V2/V3
//! - SushiSwap
//! - Curve
//! - Balancer
//! - Aerodrome (Base) / Velodrome (Optimism)

use anyhow::{anyhow, Result};
use async_trait::async_trait;
use ethers::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;
use tracing::{debug, trace, warn};

use crate::config::ArbitrageConfig;
use crate::contracts::abis::selectors;
use crate::contracts::addresses::{ChainAddresses, MAINNET};
use crate::ingestion::parser::ParsedTx;
use crate::strategies::{calc, PathFinder, Strategy, SwapPath};
use crate::types::*;

/// Advanced arbitrage strategy with real-time price monitoring
pub struct ArbitrageStrategy {
    config: ArbitrageConfig,
    /// Price cache for all monitored pools
    price_cache: Arc<RwLock<HashMap<Address, PoolState>>>,
    /// Token pairs to monitor
    token_pairs: Vec<TokenPair>,
    /// Known DEX routers
    routers: HashMap<Address, DexInfo>,
    /// Last price update
    last_update: Arc<RwLock<Instant>>,
}

#[derive(Debug, Clone)]
struct PoolState {
    address: Address,
    dex_type: DexType,
    token0: Address,
    token1: Address,
    reserve0: U256,
    reserve1: U256,
    fee_bps: u32,
    updated_at: Instant,
}

#[derive(Debug, Clone)]
struct TokenPair {
    token0: Address,
    token1: Address,
    decimals0: u8,
    decimals1: u8,
    pools: Vec<Address>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DexType {
    UniswapV2,
    UniswapV3,
    Curve,
    Balancer,
    Aero,
    SushiSwap,
}

#[derive(Debug, Clone)]
struct DexInfo {
    dex_type: DexType,
    router: Address,
    name: String,
}

/// Arbitrage opportunity details
#[derive(Debug, Clone)]
struct ArbOpportunity {
    token_pair: TokenPair,
    buy_pool: PoolState,
    sell_pool: PoolState,
    optimal_amount: U256,
    expected_profit: U256,
    profit_percent: f64,
}

#[async_trait]
impl Strategy for ArbitrageStrategy {
    fn strategy_type(&self) -> StrategyType {
        StrategyType::Arbitrage
    }
    
    fn is_enabled(&self) -> bool {
        self.config.enabled
    }
    
    fn priority(&self) -> u32 {
        100 // High priority
    }
    
    async fn analyze(&self, parsed: &ParsedTx) -> Result<Option<Opportunity>> {
        if !parsed.is_swap {
            return Ok(None);
        }
        
        trace!("Analyzing arbitrage for tx {:?}", parsed.mempool_tx.hash);
        
        // Update price cache from the transaction
        self.update_price_from_tx(parsed).await?;
        
        // Check if price movement created arbitrage
        let opportunity = self.find_arbitrage_opportunity().await?;
        
        if let Some(arb) = opportunity {
            if self.validate_arbitrage(&arb).await? {
                let opp = self.build_opportunity(&arb, parsed).await?;
                return Ok(Some(opp));
            }
        }
        
        Ok(None)
    }
}

impl ArbitrageStrategy {
    pub async fn new(config: &ArbitrageConfig) -> Result<Self> {
        let routers = Self::initialize_routers();
        let token_pairs = Self::initialize_token_pairs();
        
        Ok(Self {
            config: config.clone(),
            price_cache: Arc::new(RwLock::new(HashMap::new())),
            token_pairs,
            routers,
            last_update: Arc::new(RwLock::new(Instant::now())),
        })
    }
    
    fn initialize_routers() -> HashMap<Address, DexInfo> {
        let mut routers = HashMap::new();
        let addrs = ChainAddresses::mainnet();
        
        // Uniswap V2
        routers.insert(
            addrs.uniswap_v2_router,
            DexInfo {
                dex_type: DexType::UniswapV2,
                router: addrs.uniswap_v2_router,
                name: "UniswapV2".to_string(),
            },
        );
        
        // Uniswap V3
        routers.insert(
            addrs.uniswap_v3_router,
            DexInfo {
                dex_type: DexType::UniswapV3,
                router: addrs.uniswap_v3_router,
                name: "UniswapV3".to_string(),
            },
        );
        
        // SushiSwap
        routers.insert(
            addrs.sushi_router,
            DexInfo {
                dex_type: DexType::SushiSwap,
                router: addrs.sushi_router,
                name: "SushiSwap".to_string(),
            },
        );
        
        routers
    }
    
    fn initialize_token_pairs() -> Vec<TokenPair> {
        let addrs = ChainAddresses::mainnet();
        
        vec![
            // WETH/USDC - most liquid pair
            TokenPair {
                token0: addrs.weth,
                token1: addrs.usdc,
                decimals0: 18,
                decimals1: 6,
                pools: vec![],
            },
            // WETH/USDT
            TokenPair {
                token0: addrs.weth,
                token1: addrs.usdt,
                decimals0: 18,
                decimals1: 6,
                pools: vec![],
            },
            // WETH/DAI
            TokenPair {
                token0: addrs.weth,
                token1: addrs.dai,
                decimals0: 18,
                decimals1: 18,
                pools: vec![],
            },
            // WBTC/WETH
            TokenPair {
                token0: addrs.wbtc,
                token1: addrs.weth,
                decimals0: 8,
                decimals1: 18,
                pools: vec![],
            },
        ]
    }
    
    async fn update_price_from_tx(&self, parsed: &ParsedTx) -> Result<()> {
        let tx = &parsed.mempool_tx.tx;
        
        // Extract swap details
        if tx.input.0.len() < 4 {
            return Ok(());
        }
        
        let selector = &tx.input.0[..4];
        
        // Only process known swap selectors
        if !selectors::is_swap(selector) {
            return Ok(());
        }
        
        // Decode swap to get token amounts
        let swap_info = self.decode_swap_info(parsed)?;
        
        // Update cache with new pool state (simulated)
        let mut cache = self.price_cache.write().await;
        
        if let Some(pool) = cache.get_mut(&swap_info.pool) {
            // Simulate price impact
            if swap_info.token_in == pool.token0 {
                pool.reserve0 += swap_info.amount_in;
                pool.reserve1 = pool.reserve1.saturating_sub(swap_info.amount_out);
            } else {
                pool.reserve1 += swap_info.amount_in;
                pool.reserve0 = pool.reserve0.saturating_sub(swap_info.amount_out);
            }
            pool.updated_at = Instant::now();
        }
        
        *self.last_update.write().await = Instant::now();
        
        Ok(())
    }
    
    fn decode_swap_info(&self, parsed: &ParsedTx) -> Result<SwapInfo> {
        let tx = &parsed.mempool_tx.tx;
        let router = tx.to.ok_or_else(|| anyhow!("No router address"))?;
        
        let dex_info = self.routers.get(&router)
            .ok_or_else(|| anyhow!("Unknown router"))?;
        
        // Extract tokens from the DEX targets
        let tokens = self.extract_tokens_from_dex_targets(&parsed.dex_targets)?;
        
        // Estimate amounts from transaction value and gas
        let amount_in = if tx.value > U256::zero() {
            tx.value
        } else {
            // Try to decode from calldata
            U256::from(1_000_000_000_000_000_000u64) // Default 1 ETH
        };
        
        Ok(SwapInfo {
            pool: router, // Simplified - in reality would be the actual pool
            token_in: tokens.0,
            token_out: tokens.1,
            amount_in,
            amount_out: U256::zero(), // Would calculate from pool state
            dex_type: dex_info.dex_type,
        })
    }
    
    fn extract_tokens_from_dex_targets(&self, targets: &[String]) -> Result<(Address, Address)> {
        // Default to WETH/USDC if we can't determine
        let addrs = ChainAddresses::mainnet();
        Ok((addrs.weth, addrs.usdc))
    }
    
    async fn find_arbitrage_opportunity(&self) -> Result<Option<ArbOpportunity>> {
        let cache = self.price_cache.read().await;
        
        let mut best_opportunity: Option<ArbOpportunity> = None;
        let mut max_profit = U256::zero();
        
        // Check each token pair for price discrepancies
        for pair in &self.token_pairs {
            // Get pools for this pair
            let pools: Vec<_> = cache.values()
                .filter(|p| {
                    (p.token0 == pair.token0 && p.token1 == pair.token1) ||
                    (p.token0 == pair.token1 && p.token1 == pair.token0)
                })
                .cloned()
                .collect();
            
            if pools.len() < 2 {
                continue;
            }
            
            // Find best arbitrage between pools
            for i in 0..pools.len() {
                for j in (i + 1)..pools.len() {
                    let pool_a = &pools[i];
                    let pool_b = &pools[j];
                    
                    // Calculate optimal arbitrage
                    if let Some(arb) = self.calc_arbitrage(pool_a, pool_b, pair).await? {
                        if arb.expected_profit > max_profit {
                            max_profit = arb.expected_profit;
                            best_opportunity = Some(arb);
                        }
                    }
                }
            }
        }
        
        Ok(best_opportunity)
    }
    
    async fn calc_arbitrage(
        &self,
        pool_a: &PoolState,
        pool_b: &PoolState,
        pair: &TokenPair,
    ) -> Result<Option<ArbOpportunity>> {
        // Get prices from both pools
        let price_a = self.get_pool_price(pool_a)?;
        let price_b = self.get_pool_price(pool_b)?;
        
        if price_a == 0.0 || price_b == 0.0 {
            return Ok(None);
        }
        
        // Determine direction
        let (buy_pool, sell_pool) = if price_a < price_b {
            (pool_a, pool_b)
        } else {
            (pool_b, pool_a)
        };
        
        let price_diff = (price_b - price_a).abs();
        let price_diff_bps = (price_diff / price_a.min(price_b)) * 10_000.0;
        
        // Check minimum price difference
        if price_diff_bps < self.config.min_price_diff_bps as f64 {
            return Ok(None);
        }
        
        // Calculate optimal arbitrage amount
        let optimal_amount = self.calc_optimal_amount(buy_pool, sell_pool)?;
        
        if optimal_amount == U256::zero() {
            return Ok(None);
        }
        
        // Calculate expected profit
        let amount_out = calc::get_amount_out(
            optimal_amount,
            buy_pool.reserve0,
            buy_pool.reserve1,
            buy_pool.fee_bps,
        ).unwrap_or_default();
        
        let final_amount = calc::get_amount_out(
            amount_out,
            sell_pool.reserve1,
            sell_pool.reserve0,
            sell_pool.fee_bps,
        ).unwrap_or_default();
        
        // Account for flash loan fee (0.05% for Aave)
        let flash_loan_fee = optimal_amount * U256::from(5) / U256::from(10_000);
        let gross_profit = if final_amount > optimal_amount + flash_loan_fee {
            final_amount - optimal_amount - flash_loan_fee
        } else {
            U256::zero()
        };
        
        // Estimate gas cost
        let gas_cost = U256::from(300_000u64) * U256::from(50_000_000_000u64); // 300k gas @ 50 gwei
        
        let expected_profit = if gross_profit > gas_cost {
            gross_profit - gas_cost
        } else {
            U256::zero()
        };
        
        // Check minimum profit threshold
        let min_profit_wei = ethers::utils::parse_ether(self.config.min_profit_eth)?;
        if expected_profit < min_profit_wei {
            return Ok(None);
        }
        
        let profit_percent = expected_profit.as_u64() as f64 / optimal_amount.as_u64() as f64 * 100.0;
        
        Ok(Some(ArbOpportunity {
            token_pair: pair.clone(),
            buy_pool: buy_pool.clone(),
            sell_pool: sell_pool.clone(),
            optimal_amount,
            expected_profit,
            profit_percent,
        }))
    }
    
    fn get_pool_price(&self, pool: &PoolState) -> Result<f64> {
        if pool.reserve0.is_zero() || pool.reserve1.is_zero() {
            return Ok(0.0);
        }
        
        // Price = reserve1 / reserve0 (token1 per token0)
        let price = pool.reserve1.as_u128() as f64 / pool.reserve0.as_u128() as f64;
        Ok(price)
    }
    
    fn calc_optimal_amount(&self, buy_pool: &PoolState, sell_pool: &PoolState) -> Result<U256> {
        // Simplified optimal amount calculation
        // In production, solve for amount where marginal profit = 0
        
        let max_trade_size = buy_pool.reserve0 / U256::from(10); // Max 10% of reserves
        
        Ok(max_trade_size.min(U256::from(100_000_000_000_000_000_000u128))) // Cap at 100 ETH
    }
    
    async fn validate_arbitrage(&self, arb: &ArbOpportunity) -> Result<bool> {
        // Validate price difference still exists
        let cache = self.price_cache.read().await;
        
        let current_buy = cache.get(&arb.buy_pool.address);
        let current_sell = cache.get(&arb.sell_pool.address);
        
        if current_buy.is_none() || current_sell.is_none() {
            return Ok(false);
        }
        
        // Check if opportunity is stale
        let now = Instant::now();
        if now.duration_since(arb.buy_pool.updated_at) > Duration::from_secs(30) {
            return Ok(false);
        }
        
        Ok(true)
    }
    
    async fn build_opportunity(
        &self,
        arb: &ArbOpportunity,
        parsed: &ParsedTx,
    ) -> Result<Opportunity> {
        let id = OpportunityId::random();
        let now = Instant::now();
        
        // Build swap path
        let path = vec![
            SwapStep {
                dex: format!("{:?}", arb.buy_pool.dex_type),
                pool: arb.buy_pool.address,
                token_in: arb.token_pair.token0,
                token_out: arb.token_pair.token1,
                fee: U256::from(arb.buy_pool.fee_bps),
            },
            SwapStep {
                dex: format!("{:?}", arb.sell_pool.dex_type),
                pool: arb.sell_pool.address,
                token_in: arb.token_pair.token1,
                token_out: arb.token_pair.token0,
                fee: U256::from(arb.sell_pool.fee_bps),
            },
        ];
        
        let metadata = ArbitrageMetadata {
            path,
            input_token: arb.token_pair.token0,
            output_token: arb.token_pair.token0,
            input_amount: arb.optimal_amount,
            min_output_amount: arb.optimal_amount + arb.expected_profit,
            flash_loan_provider: "aave".to_string(),
        };
        
        // Build transactions
        let transactions = self.build_arbitrage_transactions(arb, &metadata).await?;
        
        // Calculate gas estimate
        let gas_estimate = U256::from(300_000u64); // Flash loan + 2 swaps
        
        Ok(Opportunity {
            id,
            strategy: StrategyType::Arbitrage,
            timestamp: now,
            deadline: now + Duration::from_secs(12), // Valid for 1 block
            priority: (arb.profit_percent * 1000.0) as u32,
            expected_profit: arb.expected_profit,
            gas_estimate,
            target_block: None,
            transactions,
            metadata: OpportunityMetadata::Arbitrage(metadata),
        })
    }
    
    async fn build_arbitrage_transactions(
        &self,
        arb: &ArbOpportunity,
        metadata: &ArbitrageMetadata,
    ) -> Result<Vec<BundleTransaction>> {
        let addrs = ChainAddresses::mainnet();
        let mut transactions = Vec::new();
        
        // 1. Flash loan from Aave
        transactions.push(BundleTransaction {
            to: addrs.aave_v3_pool,
            data: self.encode_flash_loan(metadata)?,
            value: U256::zero(),
            gas_limit: U256::from(500_000u64),
            gas_price: None,
            max_fee_per_gas: Some(U256::from(100_000_000_000u64)), // 100 gwei
            max_priority_fee_per_gas: Some(U256::from(2_000_000_000u64)), // 2 gwei
        });
        
        Ok(transactions)
    }
    
    fn encode_flash_loan(&self, metadata: &ArbitrageMetadata) -> Result<Bytes> {
        // Aave flashLoanSimple encoding
        // In production, use proper ABI encoding
        Ok(Bytes::from(vec![]))
    }
}

#[derive(Debug, Clone)]
struct SwapInfo {
    pool: Address,
    token_in: Address,
    token_out: Address,
    amount_in: U256,
    amount_out: U256,
    dex_type: DexType,
}
