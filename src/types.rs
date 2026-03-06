//! Core types for the MEV bot

use ethers::types::{Address, Bytes, H256, Transaction, U256, U64};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Unique identifier for an opportunity
pub type OpportunityId = H256;

/// Represents a detected MEV opportunity
#[derive(Debug, Serialize, Deserialize)]
pub struct Opportunity {
    pub id: OpportunityId,
    pub strategy: StrategyType,
    #[serde(skip, default = "Instant::now")]
    pub timestamp: Instant,
    #[serde(skip, default = "Instant::now")]
    pub deadline: Instant,
    pub priority: u32,
    
    /// Expected profit in wei
    #[serde(with = "u256_serde")]
    pub expected_profit: U256,
    
    /// Gas estimate for execution
    #[serde(with = "u256_serde")]
    pub gas_estimate: U256,
    
    /// Target block number (optional)
    pub target_block: Option<U64>,
    
    /// Transaction bundle to execute
    pub transactions: Vec<BundleTransaction>,
    
    /// Metadata for the specific strategy
    pub metadata: OpportunityMetadata,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrategyType {
    Arbitrage,
    Liquidation,
    Sandwich,
    Backrun,
    CrossChainArb,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum OpportunityMetadata {
    Arbitrage(ArbitrageMetadata),
    Liquidation(LiquidationMetadata),
    Sandwich(SandwichMetadata),
    Backrun(BackrunMetadata),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArbitrageMetadata {
    pub path: Vec<SwapStep>,
    #[serde(with = "address_serde")]
    pub input_token: Address,
    #[serde(with = "address_serde")]
    pub output_token: Address,
    #[serde(with = "u256_serde")]
    pub input_amount: U256,
    #[serde(with = "u256_serde")]
    pub min_output_amount: U256,
    pub flash_loan_provider: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwapStep {
    pub dex: String,
    #[serde(with = "address_serde")]
    pub pool: Address,
    #[serde(with = "address_serde")]
    pub token_in: Address,
    #[serde(with = "address_serde")]
    pub token_out: Address,
    #[serde(with = "u256_serde")]
    pub fee: U256,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiquidationMetadata {
    pub protocol: String,
    #[serde(with = "address_serde")]
    pub borrower: Address,
    #[serde(with = "address_serde")]
    pub collateral_token: Address,
    #[serde(with = "address_serde")]
    pub debt_token: Address,
    #[serde(with = "u256_serde")]
    pub debt_amount: U256,
    pub health_factor: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SandwichMetadata {
    #[serde(with = "h256_serde")]
    pub victim_tx_hash: H256,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub front_run: Option<BundleTransaction>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub back_run: Option<BundleTransaction>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackrunMetadata {
    #[serde(with = "h256_serde")]
    pub target_tx_hash: H256,
    #[serde(with = "address_serde")]
    pub target_address: Address,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BundleTransaction {
    #[serde(with = "address_serde")]
    pub to: Address,
    #[serde(with = "bytes_serde")]
    pub data: Bytes,
    #[serde(with = "u256_serde")]
    pub value: U256,
    #[serde(with = "u256_serde")]
    pub gas_limit: U256,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gas_price: Option<U256>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_fee_per_gas: Option<U256>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_priority_fee_per_gas: Option<U256>,
}

/// Raw mempool transaction
#[derive(Debug, Clone)]
pub struct MempoolTx {
    pub hash: H256,
    pub tx: Transaction,
    pub source: String,
    pub received_at: Instant,
}

/// Block information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockInfo {
    pub number: U64,
    pub hash: H256,
    pub timestamp: u64,
    #[serde(with = "u256_serde")]
    pub gas_used: U256,
    #[serde(with = "u256_serde")]
    pub gas_limit: U256,
    pub base_fee_per_gas: Option<U256>,
    pub transactions: Vec<H256>,
}

/// Simulation result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimulationResult {
    pub success: bool,
    #[serde(with = "u256_serde")]
    pub gas_used: U256,
    pub actual_profit: Option<U256>,
    pub error_message: Option<String>,
    pub logs: Vec<String>,
    pub state_changes: HashMap<Address, AccountState>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountState {
    #[serde(with = "u256_serde")]
    pub balance: U256,
    #[serde(with = "u256_serde")]
    pub nonce: U256,
    pub code_hash: Option<H256>,
    pub storage: HashMap<U256, U256>,
}

/// Execution result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionResult {
    #[serde(with = "h256_serde")]
    pub opportunity_id: OpportunityId,
    pub bundle_hash: Option<H256>,
    pub status: ExecutionStatus,
    pub gas_used: Option<U256>,
    pub effective_gas_price: Option<U256>,
    pub actual_profit: Option<U256>,
    pub error: Option<String>,
    pub block_number: Option<U64>,
    #[serde(skip, default = "Instant::now")]
    pub timestamp: Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionStatus {
    Pending,
    Submitted,
    Confirmed,
    Failed,
    Cancelled,
    Expired,
}

/// Risk metrics
#[derive(Debug, Default, Clone)]
pub struct RiskMetrics {
    pub consecutive_failures: u32,
    pub daily_profit_eth: f64,
    pub daily_loss_eth: f64,
    pub total_tx_count: u64,
    pub successful_tx_count: u64,
    pub failed_tx_count: u64,
}

impl Opportunity {
    /// Calculate net profit after gas costs
    pub fn net_profit(&self, gas_price: U256) -> U256 {
        let gas_cost = self.gas_estimate * gas_price;
        if self.expected_profit > gas_cost {
            self.expected_profit - gas_cost
        } else {
            U256::zero()
        }
    }

    /// Check if opportunity is still valid
    pub fn is_valid(&self) -> bool {
        Instant::now() < self.deadline
    }

    /// Calculate time remaining
    pub fn time_remaining(&self) -> Duration {
        let now = Instant::now();
        if self.deadline > now {
            self.deadline - now
        } else {
            Duration::ZERO
        }
    }
}

/// Priority ordering for opportunities
impl Ord for Opportunity {
    fn cmp(&self, other: &Self) -> Ordering {
        // Higher priority first, then higher profit
        self.priority
            .cmp(&other.priority)
            .then_with(|| other.expected_profit.cmp(&self.expected_profit))
    }
}

impl PartialOrd for Opportunity {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Opportunity {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for Opportunity {}

/// Serialization helpers for ethers types
mod u256_serde {
    use ethers::types::U256;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(value: &U256, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&value.to_string())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<U256, D::Error> {
        let s = String::deserialize(deserializer)?;
        U256::from_dec_str(&s).map_err(serde::de::Error::custom)
    }
}

mod address_serde {
    use ethers::types::Address;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(value: &Address, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&format!("{:?}", value))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Address, D::Error> {
        let s = String::deserialize(deserializer)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

mod h256_serde {
    use ethers::types::H256;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(value: &H256, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&format!("{:?}", value))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<H256, D::Error> {
        let s = String::deserialize(deserializer)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

mod bytes_serde {
    use ethers::types::Bytes;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(value: &Bytes, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&hex::encode(&value.0))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Bytes, D::Error> {
        let s = String::deserialize(deserializer)?;
        hex::decode(&s)
            .map(Bytes::from)
            .map_err(serde::de::Error::custom)
    }
}

/// Opportunity filter criteria
#[derive(Debug, Clone)]
pub struct OpportunityFilter {
    pub min_profit_wei: U256,
    pub max_gas_price_gwei: u64,
    pub allowed_strategies: Vec<StrategyType>,
    pub max_slippage_bps: u32,
}

impl Default for OpportunityFilter {
    fn default() -> Self {
        Self {
            min_profit_wei: U256::from(1_000_000_000_000_000u64), // 0.001 ETH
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

/// Chain configuration
#[derive(Debug, Clone)]
pub struct ChainConfig {
    pub chain_id: u64,
    pub name: String,
    pub rpc_url: String,
    pub ws_url: String,
    pub block_time_secs: u64,
    pub native_token: Address,
}

/// Token information
#[derive(Debug, Clone)]
pub struct TokenInfo {
    pub address: Address,
    pub symbol: String,
    pub decimals: u8,
    pub is_stable: bool,
}

/// DEX pool information
#[derive(Debug, Clone)]
pub struct PoolInfo {
    pub address: Address,
    pub dex_type: String,
    pub token0: Address,
    pub token1: Address,
    pub fee_bps: u32,
    pub liquidity: U256,
    pub volume_24h: U256,
}
