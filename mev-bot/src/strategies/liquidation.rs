//! Advanced Liquidation Strategy
//! 
//! Monitors lending protocols for underwater positions and executes
//! profitable liquidations with flash loan support.

use anyhow::Result;
use async_trait::async_trait;
use ethers::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;
use tracing::{debug, trace, warn};

use crate::config::LiquidationConfig;
use crate::contracts::addresses::ChainAddresses;
use crate::ingestion::parser::ParsedTx;
use crate::strategies::{calc, Strategy};
use crate::types::*;

/// Advanced liquidation strategy
pub struct LiquidationStrategy {
    config: LiquidationConfig,
    /// Monitored positions cache
    positions: Arc<RwLock<HashMap<Address, LiquidationPosition>>>,
    /// Protocol instances
    protocols: Vec<ProtocolInstance>,
    /// Liquidation bonus by asset
    liquidation_bonuses: HashMap<Address, u32>, // basis points
    /// Recent liquidations to avoid duplicates
    recent_liquidations: Arc<RwLock<Vec<H256>>>,
}

#[derive(Debug, Clone)]
struct LiquidationPosition {
    borrower: Address,
    protocol: ProtocolType,
    collateral_tokens: Vec<Address>,
    debt_tokens: Vec<Address>,
    total_collateral_value: U256,
    total_debt_value: U256,
    health_factor: U256, // 1e18 = 1.0
    last_updated: Instant,
}

#[derive(Debug, Clone, Copy)]
enum ProtocolType {
    AaveV3,
    CompoundV3,
    Morpho,
}

#[derive(Debug, Clone)]
struct ProtocolInstance {
    protocol_type: ProtocolType,
    address: Address,
    name: String,
}

/// Liquidation opportunity
#[derive(Debug, Clone)]
struct LiquidationOpportunity {
    position: LiquidationPosition,
    collateral_asset: Address,
    debt_asset: Address,
    debt_to_cover: U256,
    expected_bonus: U256,
    expected_profit: U256,
    gas_estimate: U256,
}

#[async_trait]
impl Strategy for LiquidationStrategy {
    fn strategy_type(&self) -> StrategyType {
        StrategyType::Liquidation
    }
    
    fn is_enabled(&self) -> bool {
        self.config.enabled
    }
    
    fn priority(&self) -> u32 {
        150 // Highest priority - liquidations are time-sensitive
    }
    
    async fn analyze(&self, parsed: &ParsedTx) -> Result<Option<Opportunity>> {
        // Check if transaction affects lending protocol state
        if !self.is_protocol_interaction(parsed) {
            return Ok(None);
        }
        
        trace!("Checking liquidations after tx {:?}", parsed.mempool_tx.hash);
        
        // Scan for new liquidation opportunities
        let opportunities = self.scan_for_liquidations().await?;
        
        for opp in opportunities {
            if self.validate_liquidation(&opp).await? {
                let opportunity = self.build_opportunity(&opp).await?;
                return Ok(Some(opportunity));
            }
        }
        
        Ok(None)
    }
}

impl LiquidationStrategy {
    pub async fn new(config: &LiquidationConfig) -> Result<Self> {
        let addrs = ChainAddresses::mainnet();
        
        let mut protocols = vec![
            ProtocolInstance {
                protocol_type: ProtocolType::AaveV3,
                address: addrs.aave_v3_pool,
                name: "Aave V3".to_string(),
            },
        ];
        
        // Add Compound if available
        if let Some(compound) = addrs.compound_v3_usdc {
            protocols.push(ProtocolInstance {
                protocol_type: ProtocolType::CompoundV3,
                address: compound,
                name: "Compound V3".to_string(),
            });
        }
        
        // Liquidation bonuses by asset (basis points)
        let mut liquidation_bonuses = HashMap::new();
        liquidation_bonuses.insert(addrs.weth, 500);  // 5%
        liquidation_bonuses.insert(addrs.wbtc, 500);  // 5%
        liquidation_bonuses.insert(addrs.usdc, 500);  // 5%
        liquidation_bonuses.insert(addrs.usdt, 500);  // 5%
        liquidation_bonuses.insert(addrs.dai, 500);   // 5%
        
        Ok(Self {
            config: config.clone(),
            positions: Arc::new(RwLock::new(HashMap::new())),
            protocols,
            liquidation_bonuses,
            recent_liquidations: Arc::new(RwLock::new(Vec::new())),
        })
    }
    
    fn is_protocol_interaction(&self, parsed: &ParsedTx) -> bool {
        let method_id = parsed.method_id.as_deref().unwrap_or("");
        
        // Aave/Compound method signatures
        let relevant_methods = [
            "617ba037", // borrow
            "573ade81", // supply
            "69328dec", // withdraw
            "e8eda9df", // repay
            "625cae30", // liquidationCall
            "60193403", // absorb (Compound)
        ];
        
        relevant_methods.contains(&method_id) || parsed.is_contract_call
    }
    
    async fn scan_for_liquidations(&self) -> Result<Vec<LiquidationOpportunity>> {
        let mut opportunities = Vec::new();
        
        // Query each protocol for underwater positions
        for protocol in &self.protocols {
            match protocol.protocol_type {
                ProtocolType::AaveV3 => {
                    let aave_opps = self.scan_aave(protocol.address).await?;
                    opportunities.extend(aave_opps);
                }
                ProtocolType::CompoundV3 => {
                    let comp_opps = self.scan_compound(protocol.address).await?;
                    opportunities.extend(comp_opps);
                }
                _ => {}
            }
        }
        
        // Sort by expected profit
        opportunities.sort_by(|a, b| b.expected_profit.cmp(&a.expected_profit));
        
        Ok(opportunities)
    }
    
    async fn scan_aave(&self, pool: Address) -> Result<Vec<LiquidationOpportunity>> {
        // In production, query Aave for all accounts with health factor < 1
        // This is a placeholder implementation
        
        let mut opportunities = Vec::new();
        let addrs = ChainAddresses::mainnet();
        
        // Simulate finding an underwater position
        let mock_health_factor = U256::from(95u64) * U256::from(10u64).pow(16.into()); // 0.95
        
        if mock_health_factor < U256::from(10u64).pow(18.into()) {
            let position = LiquidationPosition {
                borrower: Address::from_low_u64_be(0x1234),
                protocol: ProtocolType::AaveV3,
                collateral_tokens: vec![addrs.weth],
                debt_tokens: vec![addrs.usdc],
                total_collateral_value: U256::from(50_000u64) * U256::from(10u64).pow(6u8.into()),
                total_debt_value: U256::from(48_000u64) * U256::from(10u64).pow(6u8.into()),
                health_factor: mock_health_factor,
                last_updated: Instant::now(),
            };
            
            if let Some(opp) = self.evaluate_position(&position).await? {
                opportunities.push(opp);
            }
        }
        
        Ok(opportunities)
    }
    
    async fn scan_compound(&self, comet: Address) -> Result<Vec<LiquidationOpportunity>> {
        // Query Compound for absorbable accounts
        // Placeholder
        Ok(Vec::new())
    }
    
    async fn evaluate_position(
        &self,
        position: &LiquidationPosition,
    ) -> Result<Option<LiquidationOpportunity>> {
        // Check health factor threshold
        let min_hf = U256::from((self.config.min_health_factor * 1e18) as u128);
        if position.health_factor > min_hf {
            return Ok(None);
        }
        
        // Find best liquidation path
        let collateral = position.collateral_tokens.first()
            .ok_or_else(|| anyhow::anyhow!("No collateral"))?;
        let debt = position.debt_tokens.first()
            .ok_or_else(|| anyhow::anyhow!("No debt"))?;
        
        // Calculate debt to cover (close factor)
        let close_factor = U256::from(5000); // 50% in basis points
        let debt_to_cover = position.total_debt_value * close_factor / U256::from(10_000);
        
        // Calculate liquidation bonus
        let bonus_bps = self.liquidation_bonuses.get(collateral).copied()
            .unwrap_or(500); // Default 5%
        let expected_bonus = debt_to_cover * U256::from(bonus_bps) / U256::from(10_000);
        
        // Calculate flash loan fee (Aave: 0.05%)
        let flash_loan_fee = debt_to_cover * U256::from(5) / U256::from(10_000);
        
        // Calculate gas cost
        let gas_estimate = U256::from(600_000u64); // Flash loan + liquidation + swap
        let gas_cost = gas_estimate * U256::from(50_000_000_000u64); // @ 50 gwei
        
        // Calculate expected profit
        let expected_profit = if expected_bonus > flash_loan_fee + gas_cost {
            expected_bonus - flash_loan_fee - gas_cost
        } else {
            U256::zero()
        };
        
        // Check minimum profit threshold
        let min_profit_wei = ethers::utils::parse_ether(self.config.min_profit_eth)?;
        if expected_profit < min_profit_wei {
            return Ok(None);
        }
        
        Ok(Some(LiquidationOpportunity {
            position: position.clone(),
            collateral_asset: *collateral,
            debt_asset: *debt,
            debt_to_cover,
            expected_bonus,
            expected_profit,
            gas_estimate,
        }))
    }
    
    async fn validate_liquidation(&self, opp: &LiquidationOpportunity) -> Result<bool> {
        // Check if position is still liquidatable
        if opp.position.health_factor >= U256::from(10u64).pow(18.into()) {
            return Ok(false);
        }
        
        // Check if we haven't recently liquidated this position
        let recent = self.recent_liquidations.read().await;
        // Would check position.borrower
        drop(recent);
        
        // Verify profit calculation
        if opp.expected_profit == U256::zero() {
            return Ok(false);
        }
        
        Ok(true)
    }
    
    async fn build_opportunity(&self, liq: &LiquidationOpportunity) -> Result<Opportunity> {
        let id = OpportunityId::random();
        let now = Instant::now();
        
        let metadata = LiquidationMetadata {
            protocol: format!("{:?}", liq.position.protocol),
            borrower: liq.position.borrower,
            collateral_token: liq.collateral_asset,
            debt_token: liq.debt_asset,
            debt_amount: liq.debt_to_cover,
            health_factor: self.u256_to_f64(liq.position.health_factor),
        };
        
        // Build liquidation transactions
        let transactions = self.build_liquidation_transactions(liq).await?;
        
        // Priority based on how underwater the position is
        let health_factor_normalized = liq.position.health_factor.as_u64() as f64 / 1e18;
        let priority = ((1.0 - health_factor_normalized) * 10_000.0) as u32 + 
                       (self.u256_to_f64(liq.expected_profit) * 1000.0) as u32;
        
        Ok(Opportunity {
            id,
            strategy: StrategyType::Liquidation,
            timestamp: now,
            deadline: now + Duration::from_secs(60), // Longer validity for liquidations
            priority,
            expected_profit: liq.expected_profit,
            gas_estimate: liq.gas_estimate,
            target_block: None,
            transactions,
            metadata: OpportunityMetadata::Liquidation(metadata),
        })
    }
    
    async fn build_liquidation_transactions(
        &self,
        liq: &LiquidationOpportunity,
    ) -> Result<Vec<BundleTransaction>> {
        let mut transactions = Vec::new();
        let addrs = ChainAddresses::mainnet();
        
        // 1. Flash loan for debt tokens
        transactions.push(BundleTransaction {
            to: addrs.aave_v3_pool,
            data: self.encode_flash_loan(liq)?,
            value: U256::zero(),
            gas_limit: U256::from(200_000u64),
            gas_price: None,
            max_fee_per_gas: Some(U256::from(100_000_000_000u64)),
            max_priority_fee_per_gas: Some(U256::from(3_000_000_000u64)),
        });
        
        // 2. Execute liquidation
        let liq_target = match liq.position.protocol {
            ProtocolType::AaveV3 => addrs.aave_v3_pool,
            ProtocolType::CompoundV3 => addrs.compound_v3_usdc.unwrap_or_default(),
            _ => addrs.aave_v3_pool,
        };
        
        transactions.push(BundleTransaction {
            to: liq_target,
            data: self.encode_liquidation(liq)?,
            value: U256::zero(),
            gas_limit: U256::from(400_000u64),
            gas_price: None,
            max_fee_per_gas: Some(U256::from(100_000_000_000u64)),
            max_priority_fee_per_gas: Some(U256::from(3_000_000_000u64)),
        });
        
        // 3. Swap collateral back to debt token and repay flash loan
        transactions.push(BundleTransaction {
            to: addrs.uniswap_v3_router,
            data: self.encode_collateral_swap(liq)?,
            value: U256::zero(),
            gas_limit: U256::from(200_000u64),
            gas_price: None,
            max_fee_per_gas: Some(U256::from(100_000_000_000u64)),
            max_priority_fee_per_gas: Some(U256::from(3_000_000_000u64)),
        });
        
        Ok(transactions)
    }
    
    fn encode_flash_loan(&self, liq: &LiquidationOpportunity) -> Result<Bytes> {
        // Encode Aave flashLoanSimple
        // flashLoanSimple(address receiver, address asset, uint256 amount, bytes params, uint16 referral)
        Ok(Bytes::from(vec![]))
    }
    
    fn encode_liquidation(&self, liq: &LiquidationOpportunity) -> Result<Bytes> {
        match liq.position.protocol {
            ProtocolType::AaveV3 => {
                // Encode liquidationCall
                // liquidationCall(address collateral, address debt, address user, uint256 debtToCover, bool receiveAToken)
                Ok(Bytes::from(vec![]))
            }
            ProtocolType::CompoundV3 => {
                // Encode absorb
                // absorb(address absorber, address[] accounts)
                Ok(Bytes::from(vec![]))
            }
            _ => Ok(Bytes::from(vec![])),
        }
    }
    
    fn encode_collateral_swap(&self, liq: &LiquidationOpportunity) -> Result<Bytes> {
        // Encode swap from collateral token back to debt token
        Ok(Bytes::from(vec![]))
    }
    
    fn u256_to_f64(&self, value: U256) -> f64 {
        if value > U256::from(u64::MAX) {
            value.as_u128() as f64 / 1e18
        } else {
            value.as_u64() as f64 / 1e18
        }
    }
    
    /// Add recently liquidated position
    pub async fn add_recent_liquidation(&self, tx_hash: H256) {
        let mut recent = self.recent_liquidations.write().await;
        recent.push(tx_hash);
        
        // Keep only last 100
        if recent.len() > 100 {
            recent.remove(0);
        }
    }
    
    /// Update position cache
    pub async fn update_position(&self, position: LiquidationPosition) {
        self.positions.write().await.insert(position.borrower, position);
    }
}
