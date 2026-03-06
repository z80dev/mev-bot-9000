//! Configuration management for the MEV bot

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Main bot configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BotConfig {
    pub ingestion: IngestionConfig,
    pub strategies: StrategiesConfig,
    pub execution: ExecutionConfig,
    pub risk: RiskConfig,
    pub monitoring: MonitoringConfig,
    pub simulation: SimulationConfig,
    pub flashbots: FlashbotsConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngestionConfig {
    pub rpc_endpoints: Vec<RpcConfig>,
    pub websocket_connections: usize,
    pub parser_workers: usize,
    pub block_buffer_size: usize,
    pub mempool_buffer_size: usize,
    pub enable_event_logs: bool,
    pub monitored_contracts: Vec<MonitoredContract>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RpcConfig {
    pub url: String,
    pub ws_url: Option<String>,
    pub priority: u8,
    pub timeout_ms: u64,
    pub rate_limit_rps: u32,
    pub chain_id: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitoredContract {
    pub address: String,
    pub name: String,
    pub events: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrategiesConfig {
    pub worker_count: usize,
    pub queue_capacity: usize,
    pub arb: ArbitrageConfig,
    pub liquidation: LiquidationConfig,
    pub backrun: BackrunConfig,
    pub jit: JitConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArbitrageConfig {
    pub enabled: bool,
    pub min_profit_eth: f64,
    pub max_gas_price_gwei: u64,
    pub min_price_diff_bps: u32,
    pub dex_pools: Vec<PoolConfig>,
    pub flash_loan_providers: Vec<String>,
    pub max_hops: usize,
    pub enable_multi_hop: bool,
    pub update_interval_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PoolConfig {
    pub address: String,
    pub dex_type: DexType,
    pub token_a: String,
    pub token_b: String,
    pub fee_bps: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DexType {
    UniswapV2,
    UniswapV3,
    Curve,
    Balancer,
    SushiSwap,
    Aero,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiquidationConfig {
    pub enabled: bool,
    pub min_profit_eth: f64,
    pub min_health_factor: f64,
    pub protocols: Vec<String>,
    pub max_liquidation_value_eth: f64,
    pub min_collateral_value_eth: f64,
    pub enable_flash_loans: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackrunConfig {
    pub enabled: bool,
    pub min_trade_size_eth: f64,
    pub min_price_impact_bps: u32,
    pub max_slippage_protection: bool,
    pub target_dexes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JitConfig {
    pub enabled: bool,
    pub min_swap_size_eth: f64,
    pub preferred_fee_tier: u32,
    pub max_position_duration_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionConfig {
    pub private_key: String,
    pub flashbots_relay_url: String,
    pub max_bundle_size: usize,
    pub submission_timeout_ms: u64,
    pub confirmation_blocks: u64,
    pub gas_bump_percent: u32,
    pub max_pending_bundles: usize,
    pub bundle_retry_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskConfig {
    pub max_consecutive_failures: u32,
    pub max_daily_loss_eth: f64,
    pub max_gas_price_gwei: u64,
    pub min_balance_eth: f64,
    pub circuit_breaker_enabled: bool,
    pub dry_run: bool,
    pub max_position_size_eth: f64,
    pub stop_loss_percent: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitoringConfig {
    pub metrics_port: u16,
    pub log_level: String,
    pub alert_webhook: Option<String>,
    pub stats_interval_secs: u64,
    pub enable_detailed_logging: bool,
    pub log_file_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimulationConfig {
    pub enabled: bool,
    pub rpc_url: String,
    pub block_offset: i64,
    pub gas_estimate_multiplier: f64,
    pub timeout_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlashbotsConfig {
    pub enabled: bool,
    pub auth_key: String,
    pub relay_url: String,
    pub simulate_before_submit: bool,
    pub min_profit_for_bundle_eth: f64,
    pub max_bundle_wait_ms: u64,
    pub builder_endpoints: Vec<String>,
}

impl BotConfig {
    /// Load configuration from file
    pub async fn load<P: AsRef<Path>>(path: P) -> Result<Self> {
        let content = tokio::fs::read_to_string(path).await?;
        let config: BotConfig = toml::from_str(&content)?;
        config.validate()?;
        Ok(config)
    }
    
    /// Validate configuration
    fn validate(&self) -> Result<()> {
        // Validate RPC endpoints
        if self.ingestion.rpc_endpoints.is_empty() {
            anyhow::bail!("At least one RPC endpoint required");
        }
        
        // Validate worker counts
        if self.strategies.worker_count == 0 {
            anyhow::bail!("Worker count must be > 0");
        }
        
        // Validate risk parameters
        if self.risk.max_daily_loss_eth <= 0.0 {
            anyhow::bail!("Daily loss limit must be positive");
        }
        
        if self.risk.min_balance_eth < 0.0 {
            anyhow::bail!("Minimum balance must be non-negative");
        }
        
        // Validate execution config
        if self.execution.max_bundle_size == 0 {
            anyhow::bail!("Max bundle size must be > 0");
        }
        
        Ok(())
    }
}

impl Default for BotConfig {
    fn default() -> Self {
        Self {
            ingestion: IngestionConfig {
                rpc_endpoints: vec![
                    RpcConfig {
                        url: "https://eth-mainnet.g.alchemy.com/v2/${ALCHEMY_KEY}".to_string(),
                        ws_url: Some("wss://eth-mainnet.g.alchemy.com/v2/${ALCHEMY_KEY}".to_string()),
                        priority: 1,
                        timeout_ms: 5000,
                        rate_limit_rps: 100,
                        chain_id: 1,
                    },
                ],
                websocket_connections: 4,
                parser_workers: 16,
                block_buffer_size: 1000,
                mempool_buffer_size: 10000,
                enable_event_logs: true,
                monitored_contracts: vec![
                    MonitoredContract {
                        address: "0x87870Bca3F3fD6335C3F4ce8392D69350B4fA4E2".to_string(),
                        name: "Aave V3 Pool".to_string(),
                        events: vec!["LiquidationCall".to_string(), "Borrow".to_string()],
                    },
                ],
            },
            strategies: StrategiesConfig {
                worker_count: 8,
                queue_capacity: 10000,
                arb: ArbitrageConfig {
                    enabled: true,
                    min_profit_eth: 0.001,
                    max_gas_price_gwei: 100,
                    min_price_diff_bps: 50,
                    dex_pools: vec![
                        PoolConfig {
                            address: "0xB4e16d0168e52d35CaCD2c6185b44281Ec28C9Dc".to_string(),
                            dex_type: DexType::UniswapV2,
                            token_a: "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48".to_string(),
                            token_b: "0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2".to_string(),
                            fee_bps: 30,
                        },
                    ],
                    flash_loan_providers: vec!["aave".to_string(), "balancer".to_string()],
                    max_hops: 3,
                    enable_multi_hop: true,
                    update_interval_ms: 1000,
                },
                liquidation: LiquidationConfig {
                    enabled: true,
                    min_profit_eth: 0.005,
                    min_health_factor: 1.01,
                    protocols: vec!["aave_v3".to_string(), "compound_v3".to_string()],
                    max_liquidation_value_eth: 100.0,
                    min_collateral_value_eth: 1.0,
                    enable_flash_loans: true,
                },
                backrun: BackrunConfig {
                    enabled: true,
                    min_trade_size_eth: 5.0,
                    min_price_impact_bps: 30,
                    max_slippage_protection: true,
                    target_dexes: vec!["uniswap_v3".to_string(), "uniswap_v2".to_string()],
                },
                jit: JitConfig {
                    enabled: false,
                    min_swap_size_eth: 10.0,
                    preferred_fee_tier: 500,
                    max_position_duration_secs: 12,
                },
            },
            execution: ExecutionConfig {
                private_key: "${PRIVATE_KEY}".to_string(),
                flashbots_relay_url: "https://relay.flashbots.net".to_string(),
                max_bundle_size: 5,
                submission_timeout_ms: 12000,
                confirmation_blocks: 1,
                gas_bump_percent: 10,
                max_pending_bundles: 10,
                bundle_retry_count: 3,
            },
            risk: RiskConfig {
                max_consecutive_failures: 10,
                max_daily_loss_eth: 1.0,
                max_gas_price_gwei: 200,
                min_balance_eth: 0.1,
                circuit_breaker_enabled: true,
                dry_run: true,
                max_position_size_eth: 50.0,
                stop_loss_percent: 5.0,
            },
            monitoring: MonitoringConfig {
                metrics_port: 9090,
                log_level: "info".to_string(),
                alert_webhook: None,
                stats_interval_secs: 60,
                enable_detailed_logging: false,
                log_file_path: None,
            },
            simulation: SimulationConfig {
                enabled: true,
                rpc_url: "https://eth-mainnet.g.alchemy.com/v2/${ALCHEMY_KEY}".to_string(),
                block_offset: -1,
                gas_estimate_multiplier: 1.2,
                timeout_ms: 5000,
            },
            flashbots: FlashbotsConfig {
                enabled: true,
                auth_key: "${FLASHBOTS_AUTH_KEY}".to_string(),
                relay_url: "https://relay.flashbots.net".to_string(),
                simulate_before_submit: true,
                min_profit_for_bundle_eth: 0.001,
                max_bundle_wait_ms: 2000,
                builder_endpoints: vec![
                    "https://builder0x69.io".to_string(),
                    "https://rpc.beaverbuild.org".to_string(),
                ],
            },
        }
    }
}
