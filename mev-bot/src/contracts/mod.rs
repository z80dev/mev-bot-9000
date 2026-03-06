//! Contract bindings and ABIs for DeFi protocols
//! 
//! This module provides type-safe interfaces for interacting with
//! major DeFi protocols used in MEV extraction.

pub mod abis;
pub mod addresses;
pub mod flashbots;
pub mod mev_share;

use ethers::prelude::*;
use std::sync::Arc;

/// Common DEX router interface
#[derive(Debug, Clone)]
pub struct DexRouter<M: Middleware> {
    contract: Contract<M>,
    router_type: RouterType,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouterType {
    UniswapV2,
    UniswapV3,
    SushiSwap,
    Curve,
    Balancer,
    Aero,
}

impl<M: Middleware> DexRouter<M> {
    pub fn new(address: Address, client: Arc<M>, router_type: RouterType) -> Self {
        let abi = match router_type {
            RouterType::UniswapV2 | RouterType::SushiSwap => abis::UNISWAP_V2_ROUTER_ABI,
            RouterType::UniswapV3 => abis::UNISWAP_V3_ROUTER_ABI,
            RouterType::Curve => abis::CURVE_ROUTER_ABI,
            RouterType::Balancer => abis::BALANCER_VAULT_ABI,
            RouterType::Aero => abis::AERO_ROUTER_ABI,
        };
        
        let abi = ethers::abi::Abi::load(abi.as_bytes()).expect("Invalid ABI");
        let contract = Contract::new(address, abi, client);
        
        Self {
            contract,
            router_type,
        }
    }
    
    /// Encode swapExactTokensForTokens call
    pub fn encode_swap_exact_tokens_for_tokens(
        &self,
        amount_in: U256,
        amount_out_min: U256,
        path: Vec<Address>,
        to: Address,
        deadline: U256,
    ) -> Option<Bytes> {
        match self.router_type {
            RouterType::UniswapV2 | RouterType::SushiSwap => {
                self.contract
                    .method::<_, ()>("swapExactTokensForTokens", (
                        amount_in,
                        amount_out_min,
                        path,
                        to,
                        deadline,
                    ))
                    .ok()
                    .map(|m| m.calldata().unwrap_or_default())
            }
            _ => None,
        }
    }
    
    /// Encode exactInputSingle for Uniswap V3
    pub fn encode_exact_input_single(
        &self,
        token_in: Address,
        token_out: Address,
        fee: U256,
        recipient: Address,
        amount_in: U256,
        amount_out_minimum: U256,
        sqrt_price_limit_x96: U256,
    ) -> Option<Bytes> {
        match self.router_type {
            RouterType::UniswapV3 => {
                let params = abis::ExactInputSingleParams {
                    token_in,
                    token_out,
                    fee: fee.as_u32(),
                    recipient,
                    amount_in,
                    amount_out_minimum,
                    sqrt_price_limit_x96,
                };
                
                self.contract
                    .method::<_, ()>("exactInputSingle", params)
                    .ok()
                    .map(|m| m.calldata().unwrap_or_default())
            }
            _ => None,
        }
    }
}

/// Flash loan provider interface
#[derive(Debug, Clone)]
pub struct FlashLoanProvider<M: Middleware> {
    contract: Contract<M>,
    provider_type: FlashLoanType,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlashLoanType {
    AaveV3,
    Balancer,
    Maker,
    UniV3,
}

impl<M: Middleware> FlashLoanProvider<M> {
    pub fn new(address: Address, client: Arc<M>, provider_type: FlashLoanType) -> Self {
        let abi = match provider_type {
            FlashLoanType::AaveV3 => abis::AAVE_V3_POOL_ABI,
            FlashLoanType::Balancer => abis::BALANCER_VAULT_ABI,
            FlashLoanType::Maker => abis::MAKER_FLASH_ABI,
            FlashLoanType::UniV3 => abis::UNISWAP_V3_POOL_ABI,
        };
        
        let abi = ethers::abi::Abi::load(abi.as_bytes()).expect("Invalid ABI");
        let contract = Contract::new(address, abi, client);
        
        Self {
            contract,
            provider_type,
        }
    }
    
    /// Get flash loan fee in basis points
    pub fn flash_loan_fee_bps(&self) -> u64 {
        match self.provider_type {
            FlashLoanType::AaveV3 => 5,      // 0.05%
            FlashLoanType::Balancer => 0,    // Free
            FlashLoanType::Maker => 0,       // Free (DAI only)
            FlashLoanType::UniV3 => 0,       // N/A
        }
    }
    
    /// Encode flash loan call
    pub fn encode_flash_loan(
        &self,
        assets: Vec<Address>,
        amounts: Vec<U256>,
        receiver: Address,
        params: Bytes,
    ) -> Option<Bytes> {
        match self.provider_type {
            FlashLoanType::Balancer => {
                self.contract
                    .method::<_, ()>("flashLoan", (receiver, assets, amounts, params))
                    .ok()
                    .map(|m| m.calldata().unwrap_or_default())
            }
            FlashLoanType::AaveV3 if assets.len() == 1 => {
                self.contract
                    .method::<_, ()>("flashLoanSimple", (
                        receiver,
                        assets[0],
                        amounts[0],
                        params,
                        0u16, // referral code
                    ))
                    .ok()
                    .map(|m| m.calldata().unwrap_or_default())
            }
            _ => None,
        }
    }
}

/// Lending protocol interface for liquidations
#[derive(Debug, Clone)]
pub struct LendingProtocol<M: Middleware> {
    contract: Contract<M>,
    protocol_type: ProtocolType,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtocolType {
    AaveV3,
    CompoundV3,
    Morpho,
}

impl<M: Middleware> LendingProtocol<M> {
    pub fn new(address: Address, client: Arc<M>, protocol_type: ProtocolType) -> Self {
        let abi = match protocol_type {
            ProtocolType::AaveV3 => abis::AAVE_V3_POOL_ABI,
            ProtocolType::CompoundV3 => abis::COMPOUND_V3_ABI,
            ProtocolType::Morpho => abis::MORPHO_ABI,
        };
        
        let abi = ethers::abi::Abi::load(abi.as_bytes()).expect("Invalid ABI");
        let contract = Contract::new(address, abi, client);
        
        Self {
            contract,
            protocol_type,
        }
    }
    
    /// Encode liquidation call
    pub fn encode_liquidation(
        &self,
        collateral: Address,
        debt: Address,
        user: Address,
        debt_to_cover: U256,
        receive_atoken: bool,
    ) -> Option<Bytes> {
        match self.protocol_type {
            ProtocolType::AaveV3 => {
                self.contract
                    .method::<_, ()>("liquidationCall", (
                        collateral,
                        debt,
                        user,
                        debt_to_cover,
                        receive_atoken,
                    ))
                    .ok()
                    .map(|m| m.calldata().unwrap_or_default())
            }
            ProtocolType::CompoundV3 => {
                self.contract
                    .method::<_, ()>("absorb", (self.contract.address(), vec![user]))
                    .ok()
                    .map(|m| m.calldata().unwrap_or_default())
            }
            _ => None,
        }
    }
}
