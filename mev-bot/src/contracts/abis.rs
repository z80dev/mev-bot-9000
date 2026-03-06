//! Contract ABIs for DeFi protocols
//! 
//! These are simplified ABIs for common operations.

use ethers::prelude::*;
use serde::{Deserialize, Serialize};

// ============================================================================
// Uniswap V2 ABI
// ============================================================================
pub const UNISWAP_V2_ROUTER_ABI: &str = r#"[
    {
        "inputs": [
            {"name": "amountIn", "type": "uint256"},
            {"name": "amountOutMin", "type": "uint256"},
            {"name": "path", "type": "address[]"},
            {"name": "to", "type": "address"},
            {"name": "deadline", "type": "uint256"}
        ],
        "name": "swapExactTokensForTokens",
        "outputs": [{"name": "amounts", "type": "uint256[]"}],
        "stateMutability": "nonpayable",
        "type": "function"
    },
    {
        "inputs": [
            {"name": "amountOutMin", "type": "uint256"},
            {"name": "path", "type": "address[]"},
            {"name": "to", "type": "address"},
            {"name": "deadline", "type": "uint256"}
        ],
        "name": "swapExactETHForTokens",
        "outputs": [{"name": "amounts", "type": "uint256[]"}],
        "stateMutability": "payable",
        "type": "function"
    },
    {
        "inputs": [
            {"name": "amountIn", "type": "uint256"},
            {"name": "amountOutMin", "type": "uint256"},
            {"name": "path", "type": "address[]"},
            {"name": "to", "type": "address"},
            {"name": "deadline", "type": "uint256"}
        ],
        "name": "swapExactTokensForETH",
        "outputs": [{"name": "amounts", "type": "uint256[]"}],
        "stateMutability": "nonpayable",
        "type": "function"
    },
    {
        "inputs": [{"name": "a", "type": "uint256"}, {"name": "b", "type": "uint256"}],
        "name": "quote",
        "outputs": [{"name": "amountOut", "type": "uint256"}],
        "stateMutability": "pure",
        "type": "function"
    },
    {
        "inputs": [{"name": "amountIn", "type": "uint256"}, {"name": "reserveIn", "type": "uint256"}, {"name": "reserveOut", "type": "uint256"}],
        "name": "getAmountOut",
        "outputs": [{"name": "amountOut", "type": "uint256"}],
        "stateMutability": "pure",
        "type": "function"
    },
    {
        "inputs": [{"name": "amountOut", "type": "uint256"}, {"name": "reserveIn", "type": "uint256"}, {"name": "reserveOut", "type": "uint256"}],
        "name": "getAmountIn",
        "outputs": [{"name": "amountIn", "type": "uint256"}],
        "stateMutability": "pure",
        "type": "function"
    },
    {
        "inputs": [{"name": "amountIn", "type": "uint256"}, {"name": "path", "type": "address[]"}],
        "name": "getAmountsOut",
        "outputs": [{"name": "amounts", "type": "uint256[]"}],
        "stateMutability": "view",
        "type": "function"
    }
]"#;

pub const UNISWAP_V2_FACTORY_ABI: &str = r#"[
    {
        "inputs": [{"name": "tokenA", "type": "address"}, {"name": "tokenB", "type": "address"}],
        "name": "getPair",
        "outputs": [{"name": "pair", "type": "address"}],
        "stateMutability": "view",
        "type": "function"
    },
    {
        "inputs": [],
        "name": "allPairsLength",
        "outputs": [{"name": "length", "type": "uint256"}],
        "stateMutability": "view",
        "type": "function"
    }
]"#;

pub const UNISWAP_V2_PAIR_ABI: &str = r#"[
    {
        "inputs": [],
        "name": "getReserves",
        "outputs": [
            {"name": "reserve0", "type": "uint112"},
            {"name": "reserve1", "type": "uint112"},
            {"name": "blockTimestampLast", "type": "uint32"}
        ],
        "stateMutability": "view",
        "type": "function"
    },
    {
        "inputs": [],
        "name": "token0",
        "outputs": [{"name": "", "type": "address"}],
        "stateMutability": "view",
        "type": "function"
    },
    {
        "inputs": [],
        "name": "token1",
        "outputs": [{"name": "", "type": "address"}],
        "stateMutability": "view",
        "type": "function"
    },
    {
        "inputs": [],
        "name": "swap",
        "outputs": [],
        "stateMutability": "nonpayable",
        "type": "function"
    },
    {
        "anonymous": false,
        "inputs": [
            {"indexed": true, "name": "sender", "type": "address"},
            {"indexed": false, "name": "amount0In", "type": "uint256"},
            {"indexed": false, "name": "amount1In", "type": "uint256"},
            {"indexed": false, "name": "amount0Out", "type": "uint256"},
            {"indexed": false, "name": "amount1Out", "type": "uint256"},
            {"indexed": true, "name": "to", "type": "address"}
        ],
        "name": "Swap",
        "type": "event"
    }
]"#;

// ============================================================================
// Uniswap V3 ABI
// ============================================================================
pub const UNISWAP_V3_ROUTER_ABI: &str = r#"[
    {
        "inputs": [
            {
                "components": [
                    {"name": "tokenIn", "type": "address"},
                    {"name": "tokenOut", "type": "address"},
                    {"name": "fee", "type": "uint24"},
                    {"name": "recipient", "type": "address"},
                    {"name": "amountIn", "type": "uint256"},
                    {"name": "amountOutMinimum", "type": "uint256"},
                    {"name": "sqrtPriceLimitX96", "type": "uint160"}
                ],
                "name": "params",
                "type": "tuple"
            }
        ],
        "name": "exactInputSingle",
        "outputs": [{"name": "amountOut", "type": "uint256"}],
        "stateMutability": "payable",
        "type": "function"
    },
    {
        "inputs": [
            {
                "components": [
                    {"name": "path", "type": "bytes"},
                    {"name": "recipient", "type": "address"},
                    {"name": "amountIn", "type": "uint256"},
                    {"name": "amountOutMinimum", "type": "uint256"}
                ],
                "name": "params",
                "type": "tuple"
            }
        ],
        "name": "exactInput",
        "outputs": [{"name": "amountOut", "type": "uint256"}],
        "stateMutability": "payable",
        "type": "function"
    },
    {
        "inputs": [
            {
                "components": [
                    {"name": "tokenIn", "type": "address"},
                    {"name": "tokenOut", "type": "address"},
                    {"name": "fee", "type": "uint24"},
                    {"name": "recipient", "type": "address"},
                    {"name": "amountOut", "type": "uint256"},
                    {"name": "amountInMaximum", "type": "uint256"},
                    {"name": "sqrtPriceLimitX96", "type": "uint160"}
                ],
                "name": "params",
                "type": "tuple"
            }
        ],
        "name": "exactOutputSingle",
        "outputs": [{"name": "amountIn", "type": "uint256"}],
        "stateMutability": "payable",
        "type": "function"
    },
    {
        "inputs": [],
        "name": "multicall",
        "outputs": [{"name": "results", "type": "bytes[]"}],
        "stateMutability": "payable",
        "type": "function"
    }
]"#;

pub const UNISWAP_V3_FACTORY_ABI: &str = r#"[
    {
        "inputs": [{"name": "token0", "type": "address"}, {"name": "token1", "type": "address"}, {"name": "fee", "type": "uint24"}],
        "name": "getPool",
        "outputs": [{"name": "pool", "type": "address"}],
        "stateMutability": "view",
        "type": "function"
    },
    {
        "inputs": [],
        "name": "feeAmountTickSpacing",
        "outputs": [{"name": "tickSpacing", "type": "int24"}],
        "stateMutability": "view",
        "type": "function"
    }
]"#;

pub const UNISWAP_V3_POOL_ABI: &str = r#"[
    {
        "inputs": [],
        "name": "slot0",
        "outputs": [
            {"name": "sqrtPriceX96", "type": "uint160"},
            {"name": "tick", "type": "int24"},
            {"name": "observationIndex", "type": "uint16"},
            {"name": "observationCardinality", "type": "uint16"},
            {"name": "observationCardinalityNext", "type": "uint16"},
            {"name": "feeProtocol", "type": "uint8"},
            {"name": "unlocked", "type": "bool"}
        ],
        "stateMutability": "view",
        "type": "function"
    },
    {
        "inputs": [],
        "name": "liquidity",
        "outputs": [{"name": "", "type": "uint128"}],
        "stateMutability": "view",
        "type": "function"
    },
    {
        "inputs": [{"name": "tick", "type": "int24"}],
        "name": "ticks",
        "outputs": [
            {"name": "liquidityGross", "type": "uint128"},
            {"name": "liquidityNet", "type": "int128"},
            {"name": "feeGrowthOutside0X128", "type": "uint256"},
            {"name": "feeGrowthOutside1X128", "type": "uint256"},
            {"name": "tickCumulativeOutside", "type": "int56"},
            {"name": "secondsPerLiquidityOutsideX128", "type": "uint160"},
            {"name": "secondsOutside", "type": "uint32"},
            {"name": "initialized", "type": "bool"}
        ],
        "stateMutability": "view",
        "type": "function"
    },
    {
        "inputs": [{"name": "recipient", "type": "address"}, {"name": "zeroForOne", "type": "bool"}, {"name": "amountSpecified", "type": "int256"}, {"name": "sqrtPriceLimitX96", "type": "uint160"}, {"name": "data", "type": "bytes"}],
        "name": "swap",
        "outputs": [{"name": "amount0", "type": "int256"}, {"name": "amount1", "type": "int256"}],
        "stateMutability": "nonpayable",
        "type": "function"
    },
    {
        "inputs": [{"name": "secondsAgos", "type": "uint32[]"}],
        "name": "observe",
        "outputs": [{"name": "tickCumulatives", "type": "int56[]"}, {"name": "secondsPerLiquidityCumulativeX128s", "type": "uint160[]"}],
        "stateMutability": "view",
        "type": "function"
    },
    {
        "anonymous": false,
        "inputs": [
            {"indexed": true, "name": "sender", "type": "address"},
            {"indexed": true, "name": "recipient", "type": "address"},
            {"indexed": false, "name": "amount0", "type": "int256"},
            {"indexed": false, "name": "amount1", "type": "int256"},
            {"indexed": false, "name": "sqrtPriceX96", "type": "uint160"},
            {"indexed": false, "name": "liquidity", "type": "uint128"},
            {"indexed": false, "name": "tick", "type": "int24"}
        ],
        "name": "Swap",
        "type": "event"
    }
]"#;

pub const UNISWAP_V3_QUOTER_ABI: &str = r#"[
    {
        "inputs": [
            {"name": "tokenIn", "type": "address"},
            {"name": "tokenOut", "type": "address"},
            {"name": "fee", "type": "uint24"},
            {"name": "amountIn", "type": "uint256"},
            {"name": "sqrtPriceLimitX96", "type": "uint160"}
        ],
        "name": "quoteExactInputSingle",
        "outputs": [{"name": "amountOut", "type": "uint256"}, {"name": "sqrtPriceX96After", "type": "uint160"}, {"name": "initializedTicksCrossed", "type": "uint32"}, {"name": "gasEstimate", "type": "uint256"}],
        "stateMutability": "nonpayable",
        "type": "function"
    }
]"#;

// ============================================================================
// Aave V3 ABI
// ============================================================================
pub const AAVE_V3_POOL_ABI: &str = r#"[
    {
        "inputs": [
            {"name": "receiverAddress", "type": "address"},
            {"name": "assets", "type": "address[]"},
            {"name": "amounts", "type": "uint256[]"},
            {"name": "interestRateModes", "type": "uint256[]"},
            {"name": "onBehalfOf", "type": "address"},
            {"name": "params", "type": "bytes"},
            {"name": "referralCode", "type": "uint16"}
        ],
        "name": "flashLoan",
        "outputs": [],
        "stateMutability": "nonpayable",
        "type": "function"
    },
    {
        "inputs": [
            {"name": "receiverAddress", "type": "address"},
            {"name": "asset", "type": "address"},
            {"name": "amount", "type": "uint256"},
            {"name": "params", "type": "bytes"},
            {"name": "referralCode", "type": "uint16"}
        ],
        "name": "flashLoanSimple",
        "outputs": [],
        "stateMutability": "nonpayable",
        "type": "function"
    },
    {
        "inputs": [
            {"name": "collateralAsset", "type": "address"},
            {"name": "debtAsset", "type": "address"},
            {"name": "user", "type": "address"},
            {"name": "debtToCover", "type": "uint256"},
            {"name": "receiveAToken", "type": "bool"}
        ],
        "name": "liquidationCall",
        "outputs": [],
        "stateMutability": "nonpayable",
        "type": "function"
    },
    {
        "inputs": [{"name": "asset", "type": "address"}],
        "name": "getReserveData",
        "outputs": [
            {
                "components": [
                    {"name": "configuration", "type": "uint256"},
                    {"name": "liquidityIndex", "type": "uint128"},
                    {"name": "currentLiquidityRate", "type": "uint128"},
                    {"name": "variableBorrowIndex", "type": "uint128"},
                    {"name": "currentVariableBorrowRate", "type": "uint128"},
                    {"name": "currentStableBorrowRate", "type": "uint128"},
                    {"name": "lastUpdateTimestamp", "type": "uint40"},
                    {"name": "id", "type": "uint16"},
                    {"name": "aTokenAddress", "type": "address"},
                    {"name": "stableDebtTokenAddress", "type": "address"},
                    {"name": "variableDebtTokenAddress", "type": "address"},
                    {"name": "interestRateStrategyAddress", "type": "address"},
                    {"name": "accruedToTreasury", "type": "uint128"},
                    {"name": "unbacked", "type": "uint128"},
                    {"name": "isolationModeTotalDebt", "type": "uint128"}
                ],
                "name": "",
                "type": "tuple"
            }
        ],
        "stateMutability": "view",
        "type": "function"
    },
    {
        "inputs": [{"name": "user", "type": "address"}],
        "name": "getUserAccountData",
        "outputs": [
            {"name": "totalCollateralBase", "type": "uint256"},
            {"name": "totalDebtBase", "type": "uint256"},
            {"name": "availableBorrowsBase", "type": "uint256"},
            {"name": "currentLiquidationThreshold", "type": "uint256"},
            {"name": "ltv", "type": "uint256"},
            {"name": "healthFactor", "type": "uint256"}
        ],
        "stateMutability": "view",
        "type": "function"
    },
    {
        "anonymous": false,
        "inputs": [
            {"indexed": true, "name": "collateralAsset", "type": "address"},
            {"indexed": true, "name": "debtAsset", "type": "address"},
            {"indexed": true, "name": "user", "type": "address"},
            {"indexed": false, "name": "debtToCover", "type": "uint256"},
            {"indexed": false, "name": "liquidatedCollateralAmount", "type": "uint256"},
            {"indexed": false, "name": "liquidator", "type": "address"},
            {"indexed": false, "name": "receiveAToken", "type": "bool"}
        ],
        "name": "LiquidationCall",
        "type": "event"
    }
]"#;

pub const AAVE_V3_DATA_PROVIDER_ABI: &str = r#"[
    {
        "inputs": [{"name": "user", "type": "address"}],
        "name": "getUserReservesData",
        "outputs": [
            {"name": "reservesData", "type": "tuple[]"}
        ],
        "stateMutability": "view",
        "type": "function"
    },
    {
        "inputs": [],
        "name": "getAllReservesTokens",
        "outputs": [
            {"name": "", "type": "tuple[]"}
        ],
        "stateMutability": "view",
        "type": "function"
    }
]"#;

// ============================================================================
// Balancer ABI
// ============================================================================
pub const BALANCER_VAULT_ABI: &str = r#"[
    {
        "inputs": [
            {"name": "recipient", "type": "address"},
            {"name": "tokens", "type": "address[]"},
            {"name": "amounts", "type": "uint256[]"},
            {"name": "userData", "type": "bytes"}
        ],
        "name": "flashLoan",
        "outputs": [],
        "stateMutability": "nonpayable",
        "type": "function"
    },
    {
        "inputs": [
            {
                "components": [
                    {"name": "poolId", "type": "bytes32"},
                    {"name": "kind", "type": "uint8"},
                    {"name": "assetIn", "type": "address"},
                    {"name": "assetOut", "type": "address"},
                    {"name": "amount", "type": "uint256"},
                    {"name": "userData", "type": "bytes"}
                ],
                "name": "singleSwap",
                "type": "tuple"
            },
            {
                "components": [
                    {"name": "sender", "type": "address"},
                    {"name": "fromInternalBalance", "type": "bool"},
                    {"name": "recipient", "type": "address"},
                    {"name": "toInternalBalance", "type": "bool"}
                ],
                "name": "funds",
                "type": "tuple"
            },
            {"name": "limit", "type": "uint256"},
            {"name": "deadline", "type": "uint256"}
        ],
        "name": "swap",
        "outputs": [{"name": "amountCalculated", "type": "uint256"}],
        "stateMutability": "payable",
        "type": "function"
    }
]"#;

// ============================================================================
// Curve ABI
// ============================================================================
pub const CURVE_ROUTER_ABI: &str = r#"[
    {
        "inputs": [
            {"name": "_route", "type": "address[9]"},
            {"name": "_swap_params", "type": "uint256[3][4]"},
            {"name": "_amount", "type": "uint256"},
            {"name": "_min_dy", "type": "uint256"}
        ],
        "name": "exchange",
        "outputs": [{"name": "", "type": "uint256"}],
        "stateMutability": "payable",
        "type": "function"
    },
    {
        "inputs": [
            {"name": "i", "type": "int128"},
            {"name": "j", "type": "int128"},
            {"name": "dx", "type": "uint256"},
            {"name": "min_dy", "type": "uint256"}
        ],
        "name": "exchange",
        "outputs": [{"name": "", "type": "uint256"}],
        "stateMutability": "nonpayable",
        "type": "function"
    }
]"#;

// ============================================================================
// Compound V3 ABI
// ============================================================================
pub const COMPOUND_V3_ABI: &str = r#"[
    {
        "inputs": [
            {"name": "absorber", "type": "address"},
            {"name": "accounts", "type": "address[]"}
        ],
        "name": "absorb",
        "outputs": [],
        "stateMutability": "nonpayable",
        "type": "function"
    },
    {
        "inputs": [{"name": "account", "type": "address"}],
        "name": "isLiquidatable",
        "outputs": [{"name": "", "type": "bool"}],
        "stateMutability": "view",
        "type": "function"
    },
    {
        "inputs": [{"name": "account", "type": "address"}],
        "name": "getBorrowLiquidity",
        "outputs": [{"name": "liquidity", "type": "int256"}],
        "stateMutability": "view",
        "type": "function"
    },
    {
        "inputs": [{"name": "account", "type": "address"}],
        "name": "getAccountLiquidity",
        "outputs": [{"name": "", "type": "int256"}],
        "stateMutability": "view",
        "type": "function"
    }
]"#;

// ============================================================================
// Aerodrome (Base) / Velodrome (Optimism) ABI
// ============================================================================
pub const AERO_ROUTER_ABI: &str = r#"[
    {
        "inputs": [
            {"name": "amountIn", "type": "uint256"},
            {"name": "amountOutMin", "type": "uint256"},
            {"name": "routes", "type": "tuple[]"},
            {"name": "to", "type": "address"},
            {"name": "deadline", "type": "uint256"}
        ],
        "name": "swapExactTokensForTokens",
        "outputs": [{"name": "amounts", "type": "uint256[]"}],
        "stateMutability": "nonpayable",
        "type": "function"
    },
    {
        "inputs": [
            {"name": "amountIn", "type": "uint256"},
            {"name": "tokenIn", "type": "address"},
            {"name": "tokenOut", "type": "address"}
        ],
        "name": "getAmountsOut",
        "outputs": [{"name": "amounts", "type": "uint256[]"}],
        "stateMutability": "view",
        "type": "function"
    }
]"#;

// ============================================================================
// Maker Flash ABI
// ============================================================================
pub const MAKER_FLASH_ABI: &str = r#"[
    {
        "inputs": [
            {"name": "token", "type": "address"},
            {"name": "amount", "type": "uint256"},
            {"name": "data", "type": "bytes"}
        ],
        "name": "flashLoan",
        "outputs": [],
        "stateMutability": "nonpayable",
        "type": "function"
    }
]"#;

// ============================================================================
// Morpho ABI
// ============================================================================
pub const MORPHO_ABI: &str = r#"[
    {
        "inputs": [
            {"name": "marketParams", "type": "tuple"},
            {"name": "borrower", "type": "address"},
            {"name": "seizedAssets", "type": "uint256"},
            {"name": "repaidShares", "type": "uint256"},
            {"name": "data", "type": "bytes"}
        ],
        "name": "liquidate",
        "outputs": [{"name": "", "type": "uint256"}, {"name": "", "type": "uint256"}],
        "stateMutability": "nonpayable",
        "type": "function"
    }
]"#;

// ============================================================================
// ERC20 ABI
// ============================================================================
pub const ERC20_ABI: &str = r#"[
    {
        "inputs": [{"name": "spender", "type": "address"}, {"name": "amount", "type": "uint256"}],
        "name": "approve",
        "outputs": [{"name": "", "type": "bool"}],
        "stateMutability": "nonpayable",
        "type": "function"
    },
    {
        "inputs": [{"name": "account", "type": "address"}],
        "name": "balanceOf",
        "outputs": [{"name": "", "type": "uint256"}],
        "stateMutability": "view",
        "type": "function"
    },
    {
        "inputs": [],
        "name": "decimals",
        "outputs": [{"name": "", "type": "uint8"}],
        "stateMutability": "view",
        "type": "function"
    },
    {
        "inputs": [{"name": "owner", "type": "address"}, {"name": "spender", "type": "address"}],
        "name": "allowance",
        "outputs": [{"name": "", "type": "uint256"}],
        "stateMutability": "view",
        "type": "function"
    },
    {
        "anonymous": false,
        "inputs": [
            {"indexed": true, "name": "owner", "type": "address"},
            {"indexed": true, "name": "spender", "type": "address"},
            {"indexed": false, "name": "value", "type": "uint256"}
        ],
        "name": "Approval",
        "type": "event"
    },
    {
        "anonymous": false,
        "inputs": [
            {"indexed": true, "name": "from", "type": "address"},
            {"indexed": true, "name": "to", "type": "address"},
            {"indexed": false, "name": "value", "type": "uint256"}
        ],
        "name": "Transfer",
        "type": "event"
    }
]"#;

// ============================================================================
// Struct definitions for ABI encoding
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, EthAbiType)]
pub struct ExactInputSingleParams {
    pub token_in: Address,
    pub token_out: Address,
    pub fee: u32,
    pub recipient: Address,
    pub amount_in: U256,
    pub amount_out_minimum: U256,
    pub sqrt_price_limit_x96: U256,
}

#[derive(Debug, Clone, Serialize, Deserialize, EthAbiType)]
pub struct ExactInputParams {
    pub path: Bytes,
    pub recipient: Address,
    pub amount_in: U256,
    pub amount_out_minimum: U256,
}

#[derive(Debug, Clone, Serialize, Deserialize, EthAbiType)]
pub struct ExactOutputSingleParams {
    pub token_in: Address,
    pub token_out: Address,
    pub fee: u32,
    pub recipient: Address,
    pub amount_out: U256,
    pub amount_in_maximum: U256,
    pub sqrt_price_limit_x96: U256,
}

#[derive(Debug, Clone, Serialize, Deserialize, EthAbiType)]
pub struct FlashLoanSimpleParams {
    pub receiver_address: Address,
    pub asset: Address,
    pub amount: U256,
    pub params: Bytes,
    pub referral_code: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, EthAbiType)]
pub struct LiquidationCallParams {
    pub collateral_asset: Address,
    pub debt_asset: Address,
    pub user: Address,
    pub debt_to_cover: U256,
    pub receive_atoken: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, EthAbiType)]
pub struct SwapDesc {
    pub src_token: Address,
    pub dst_token: Address,
    pub src_receiver: Address,
    pub dst_receiver: Address,
    pub amount: U256,
    pub min_return_amount: U256,
    pub flags: U256,
}

/// Method selectors for common DEX operations
pub mod selectors {
    // Uniswap V2
    pub const SWAP_EXACT_TOKENS_FOR_TOKENS: [u8; 4] = [0x47, 0x2b, 0x43, 0xf3];
    pub const SWAP_TOKENS_FOR_EXACT_TOKENS: [u8; 4] = [0x88, 0x03, 0xdb, 0xee];
    pub const SWAP_EXACT_ETH_FOR_TOKENS: [u8; 4] = [0x7f, 0xf3, 0x6a, 0xb5];
    pub const SWAP_EXACT_TOKENS_FOR_ETH: [u8; 4] = [0x18, 0xcb, 0xaf, 0xe5];
    pub const SWAP_EXACT_TOKENS_FOR_TOKENS_SUPPORTING_FEE: [u8; 4] = [0xb6, 0xf9, 0xde, 0x95];
    pub const SWAP_EXACT_TOKENS_FOR_ETH_SUPPORTING_FEE: [u8; 4] = [0x79, 0x1a, 0xc9, 0x47];
    
    // Uniswap V3
    pub const EXACT_INPUT_SINGLE: [u8; 4] = [0x41, 0x4b, 0xf3, 0x89];
    pub const EXACT_OUTPUT_SINGLE: [u8; 4] = [0xb8, 0x58, 0x18, 0x3f];
    pub const EXACT_INPUT: [u8; 4] = [0xc0, 0x4b, 0x8d, 0x59];
    pub const EXACT_OUTPUT: [u8; 4] = [0xf2, 0x8c, 0x04, 0x98];
    pub const MULTICALL: [u8; 4] = [0xac, 0x96, 0x5d, 0xcd];
    
    // Uniswap V4 / Universal Router
    pub const UNISWAP_V4_SWAP: [u8; 4] = [0x30, 0x2d, 0x91, 0x0b];
    pub const EXECUTE: [u8; 4] = [0x35, 0x93, 0x56, 0x4c];
    
    // Aave
    pub const FLASH_LOAN: [u8; 4] = [0xab, 0x9c, 0x4b, 0x5b];
    pub const FLASH_LOAN_SIMPLE: [u8; 4] = [0x30, 0x2a, 0x85, 0x1c];
    pub const LIQUIDATION_CALL: [u8; 4] = [0x62, 0x5c, 0xae, 0x30];
    pub const SUPPLY: [u8; 4] = [0x61, 0x73, 0xba, 0x25];
    pub const WITHDRAW: [u8; 4] = [0x69, 0x3c, 0x28, 0xde];
    pub const BORROW: [u8; 4] = [0xc5, 0x99, 0x19, 0x58];
    pub const REPAY: [u8; 4] = [0x57, 0x32, 0xad, 0xe3];
    
    // Compound
    pub const ABSORB: [u8; 4] = [0x60, 0x19, 0x34, 0x03];
    
    // ERC20
    pub const TRANSFER: [u8; 4] = [0xa9, 0x05, 0x9c, 0xbb];
    pub const TRANSFER_FROM: [u8; 4] = [0x23, 0xb8, 0x72, 0xdd];
    pub const APPROVE: [u8; 4] = [0x09, 0x5e, 0xa7, 0xb3];
    
    // Curve
    pub const EXCHANGE: [u8; 4] = [0x3d, 0xf0, 0x21, 0x24];
    pub const EXCHANGE_UNDERLYING: [u8; 4] = [0xa6, 0x41, 0x7e, 0xd6];
    
    /// Check if a selector is a swap method
    pub fn is_swap(selector: &[u8]) -> bool {
        if selector.len() < 4 {
            return false;
        }
        let s = [selector[0], selector[1], selector[2], selector[3]];
        matches!(s,
            SWAP_EXACT_TOKENS_FOR_TOKENS |
            SWAP_TOKENS_FOR_EXACT_TOKENS |
            SWAP_EXACT_ETH_FOR_TOKENS |
            SWAP_EXACT_TOKENS_FOR_ETH |
            SWAP_EXACT_TOKENS_FOR_TOKENS_SUPPORTING_FEE |
            SWAP_EXACT_TOKENS_FOR_ETH_SUPPORTING_FEE |
            EXACT_INPUT_SINGLE |
            EXACT_OUTPUT_SINGLE |
            EXACT_INPUT |
            EXACT_OUTPUT |
            EXCHANGE |
            EXCHANGE_UNDERLYING
        )
    }
    
    /// Check if a selector is a liquidation method
    pub fn is_liquidation(selector: &[u8]) -> bool {
        if selector.len() < 4 {
            return false;
        }
        let s = [selector[0], selector[1], selector[2], selector[3]];
        matches!(s, LIQUIDATION_CALL | ABSORB)
    }
}
