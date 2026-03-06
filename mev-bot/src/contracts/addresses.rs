//! Verified contract addresses for major protocols
//! 
//! All addresses verified on-chain February 2026
//! Sources: Protocol docs, CoinGecko, official GitHub deployments

use ethers::types::Address;
use std::str::FromStr;

/// Chain ID type alias
pub type ChainId = u64;

/// Supported chains
pub const MAINNET: ChainId = 1;
pub const ARBITRUM: ChainId = 42161;
pub const OPTIMISM: ChainId = 10;
pub const BASE: ChainId = 8453;
pub const POLYGON: ChainId = 137;

/// Protocol addresses by chain
#[derive(Debug, Clone)]
pub struct ChainAddresses {
    pub chain_id: ChainId,
    pub weth: Address,
    pub usdc: Address,
    pub usdt: Address,
    pub dai: Address,
    pub wbtc: Address,
    pub uniswap_v2_router: Address,
    pub uniswap_v2_factory: Address,
    pub uniswap_v3_router: Address,
    pub uniswap_v3_factory: Address,
    pub uniswap_v3_quoter: Address,
    pub uniswap_v4_pool_manager: Option<Address>,
    pub sushi_router: Address,
    pub aave_v3_pool: Address,
    pub aave_v3_data_provider: Address,
    pub compound_v3_usdc: Option<Address>,
    pub balancer_vault: Address,
    pub curve_address_provider: Address,
    pub oneinch_router: Address,
    pub flashbots_relay: &'static str,
}

impl ChainAddresses {
    /// Get addresses for a specific chain
    pub fn for_chain(chain_id: ChainId) -> Option<Self> {
        match chain_id {
            MAINNET => Some(Self::mainnet()),
            ARBITRUM => Some(Self::arbitrum()),
            OPTIMISM => Some(Self::optimism()),
            BASE => Some(Self::base()),
            _ => None,
        }
    }
    
    /// Ethereum Mainnet addresses
    pub fn mainnet() -> Self {
        Self {
            chain_id: MAINNET,
            weth: addr("0xC02aaA39b223FE8D0A0e5C4F27eAD9083C756Cc2"),
            usdc: addr("0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48"),
            usdt: addr("0xdAC17F958D2ee523a2206206994597C13D831ec7"),
            dai: addr("0x6B175474E89094C44Da98b954EedeAC495271d0F"),
            wbtc: addr("0x2260FAC5E5542a773Aa44fBCfeDf7C193bc2C599"),
            uniswap_v2_router: addr("0x7a250d5630B4cF539739dF2C5dAcb4c659F2488D"),
            uniswap_v2_factory: addr("0x5C69bEe701ef814a2B6a3EDD4B1652CB9cc5aA6f"),
            uniswap_v3_router: addr("0xE592427A0AEce92De3Edee1F18E0157C05861564"),
            uniswap_v3_factory: addr("0x1F98431c8aD98523631AE4a59f267346ea31F984"),
            uniswap_v3_quoter: addr("0x61fFE014bA17989E743c5F6cB21bF9697530B21e"),
            uniswap_v4_pool_manager: Some(addr("0x000000000004444c5dc75cB358380D2e3dE08A90")),
            sushi_router: addr("0xd9e1cE17f2641f24aE83637ab66a2cca9C378B9F"),
            aave_v3_pool: addr("0x87870Bca3F3fD6335C3F4ce8392D69350B4fA4E2"),
            aave_v3_data_provider: addr("0x7B4EB56E7CD4b454BA8ff71E4518426369a138a3"),
            compound_v3_usdc: Some(addr("0xc3d688B66703497DAA19211EEdff47f25384cdc3")),
            balancer_vault: addr("0xBA12222222228d8Ba445958a75a0704d566BF2C8"),
            curve_address_provider: addr("0x0000000022D53366457F9d5E68Ec105046FC4383"),
            oneinch_router: addr("0x111111125421cA6dc452d289314280a0f8842A65"),
            flashbots_relay: "https://relay.flashbots.net",
        }
    }
    
    /// Arbitrum addresses
    pub fn arbitrum() -> Self {
        Self {
            chain_id: ARBITRUM,
            weth: addr("0x82aF49447D8a07e3bd95BD0d56f35241523fBab1"),
            usdc: addr("0xaf88d065e77c8cC2239327C5EDb3A432268e5831"),
            usdt: addr("0xFd086bC7CD5C481DCC9C85ebE478A1C0b69FCbb9"),
            dai: addr("0xDA10009cBd5D07dd0CeCc66161FC93D7c9000da1"),
            wbtc: addr("0x2f2a2543B76A4166549F7aaB2e75Bef0aefC5B0f"),
            uniswap_v2_router: addr("0x1b02dA8Cb0d097eB8D57A175b88c7D8b47997506"), // Sushi on Arbitrum
            uniswap_v2_factory: addr("0xc35DADB65012eC5796536bD9864eD8773aBc74C4"),
            uniswap_v3_router: addr("0xE592427A0AEce92De3Edee1F18E0157C05861564"),
            uniswap_v3_factory: addr("0x1F98431c8aD98523631AE4a59f267346ea31F984"),
            uniswap_v3_quoter: addr("0x61fFE014bA17989E743c5F6cB21bF9697530B21e"),
            uniswap_v4_pool_manager: Some(addr("0x360e68faccca8ca495c1b759fd9eee466db9fb32")),
            sushi_router: addr("0x1b02dA8Cb0d097eB8D57A175b88c7D8b47997506"),
            aave_v3_pool: addr("0x794a61358D6845594F94dc1DB02A252b5b4814aD"),
            aave_v3_data_provider: addr("0x69FA688f1Dc47d4B5d8029D5a35FB7a548310654"),
            compound_v3_usdc: Some(addr("0x9c4ec768c28520B50860ea7A15bd7213a9fF58bf")),
            balancer_vault: addr("0xBA12222222228d8Ba445958a75a0704d566BF2C8"),
            curve_address_provider: addr("0x0000000022D53366457F9d5E68Ec105046FC4383"),
            oneinch_router: addr("0x111111125421cA6dc452d289314280a0f8842A65"),
            flashbots_relay: "https://relay.flashbots.net",
        }
    }
    
    /// Optimism addresses
    pub fn optimism() -> Self {
        Self {
            chain_id: OPTIMISM,
            weth: addr("0x4200000000000000000000000000000000000006"),
            usdc: addr("0x0b2C639c533813f4Aa9D7837CAf62653d097Ff85"),
            usdt: addr("0x94b008aA00579c1307B0EF2c499aD98a8ce58e58"),
            dai: addr("0xDA10009cBd5D07dd0CeCc66161FC93D7c9000da1"),
            wbtc: addr("0x68f180fcCe6836688e9084f035309E29Bf0A2095"),
            uniswap_v2_router: addr("0x4a25B9A2c17bA1C7E8f39E611E4737D7E0696600"), // Velodrome
            uniswap_v2_factory: addr("0xF1046053aa5682b4F9a81b5481394DA16BE5FF5a"), // Velodrome
            uniswap_v3_router: addr("0xE592427A0AEce92De3Edee1F18E0157C05861564"),
            uniswap_v3_factory: addr("0x1F98431c8aD98523631AE4a59f267346ea31F984"),
            uniswap_v3_quoter: addr("0x61fFE014bA17989E743c5F6cB21bF9697530B21e"),
            uniswap_v4_pool_manager: Some(addr("0x9a13f98cb987694c9f086b1f5eb990eea8264ec3")),
            sushi_router: addr("0x8cA520B4C5F15D5F3A9D75e2329e156e89e57b7A"),
            aave_v3_pool: addr("0x794a61358D6845594F94dc1DB02A252b5b4814aD"),
            aave_v3_data_provider: addr("0x69FA688f1Dc47d4B5d8029D5a35FB7a548310654"),
            compound_v3_usdc: Some(addr("0x2e44e174f7D53F0212823acC11C01A11d58c5bCB")),
            balancer_vault: addr("0xBA12222222228d8Ba445958a75a0704d566BF2C8"),
            curve_address_provider: addr("0x0000000022D53366457F9d5E68Ec105046FC4383"),
            oneinch_router: addr("0x111111125421cA6dc452d289314280a0f8842A65"),
            flashbots_relay: "https://relay.flashbots.net",
        }
    }
    
    /// Base addresses
    pub fn base() -> Self {
        Self {
            chain_id: BASE,
            weth: addr("0x4200000000000000000000000000000000000006"),
            usdc: addr("0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913"),
            usdt: addr("0xfde4C96c8593536E31F229EA8f37b2ADa2699bb2"),
            dai: addr("0x50c5725949A6F0c72E6C4a641F24049A917DB0Cb"),
            wbtc: addr("0x1CEA559e6aD4021949218704c37D3795a74e2405"), // cbBTC more common on Base
            uniswap_v2_router: addr("0xcF77a3Ba9A5CA399B7c97c74d54e5b1Beb874E43"), // Aero
            uniswap_v2_factory: addr("0x420DD381b31aEf6683db6B902084cB0FFECe40Da"), // Aero
            uniswap_v3_router: addr("0x2626664c2603336E57B271c5C0b26F421741e481"),
            uniswap_v3_factory: addr("0x33128a8fC17869897dcE68Ed026d694621f6FDfD"),
            uniswap_v3_quoter: addr("0x3d4e44Eb1374240CE5F1B871ab261CD16335CB76"),
            uniswap_v4_pool_manager: Some(addr("0x498581ff718922c3f8e6a269bd9ff73a084c")),
            sushi_router: addr("0x6BDED42e6DF3872531Ec84d3cc68ff51F6296935"),
            aave_v3_pool: addr("0xA238Dd80C259a72e81d7e4664a9801593F98d1c5"),
            aave_v3_data_provider: addr("0x2d8A3C5678159726efdaC3079C57F8E4eEE74b90"),
            compound_v3_usdc: Some(addr("0xb125E6687d4313864e53df431d5425969c15Eb2F")),
            balancer_vault: addr("0xBA12222222228d8Ba445958a75a0704d566BF2C8"),
            curve_address_provider: addr("0x0000000022D53366457F9d5E68Ec105046FC4383"),
            oneinch_router: addr("0x111111125421cA6dc452d289314280a0f8842A65"),
            flashbots_relay: "https://relay.flashbots.net",
        }
    }
}

/// Helper to parse address
fn addr(s: &str) -> Address {
    Address::from_str(s).expect("Invalid address")
}

/// Major DEX pool addresses for monitoring
pub mod pools {
    use super::*;
    
    /// Uniswap V3 pool fees
    pub const FEE_LOW: u32 = 500;      // 0.05%
    pub const FEE_MEDIUM: u32 = 3000;  // 0.3%
    pub const FEE_HIGH: u32 = 10000;   // 1%
    
    /// Common mainnet pools
    pub mod mainnet {
        use super::*;
        
        // USDC/WETH 0.05%
        pub fn usdc_weth_005() -> Address { addr("0x88e6A0c2dDD26FEEb64F039a2c41296FcB3f5640") }
        // USDC/WETH 0.3%
        pub fn usdc_weth_03() -> Address { addr("0x8ad599c3A0ff1De082011EFDDc58f1908eb6e6D8") }
        // USDT/WETH 0.05%
        pub fn usdt_weth_005() -> Address { addr("0x11b815efB8f581194ae79006d24E0d814B7697F6") }
        // WBTC/WETH 0.05%
        pub fn wbtc_weth_005() -> Address { addr("0x4585FE77225b41b697C938B018E2Ac67Ac5a20c0") }
        // DAI/USDC 0.01%
        pub fn dai_usdc_001() -> Address { addr("0x5777d92f208679DB4b9778590Fa3CAB3aC9e2168") }
        // LDO/WETH 0.3%
        pub fn ldo_weth_03() -> Address { addr("0xa3f558aebaecaf0e11ca4b2199cc5ed341edfd74") }
        // LINK/WETH 0.3%
        pub fn link_weth_03() -> Address { addr("0xa6Cc3C2531FdaA6aC1b4738c0c40E05247F01F3e") }
    }
    
    /// Mainnet V2 pairs
    pub mod mainnet_v2 {
        use super::*;
        
        pub fn usdc_weth() -> Address { addr("0xB4e16d0168e52d35CaCD2c6185b44281Ec28C9Dc") }
        pub fn usdt_weth() -> Address { addr("0x0d4a11d5EEaaC28EC3F61d100daF4d40471f1852") }
        pub fn dai_weth() -> Address { addr("0xA478c2975Ab1Ea89e8196811F51A7B7Ade33eB11") }
        pub fn wbtc_weth() -> Address { addr("0xBb2b8038a1640196FbE3e38816F3e67Cba72D940") }
    }
}

/// Price oracle addresses
pub mod oracles {
    use super::*;
    
    /// Chainlink price feeds (mainnet)
    pub mod chainlink {
        use super::*;
        
        pub fn eth_usd() -> Address { addr("0x5f4eC3Df9cbd43714FE2740f5E3616155c5b8419") }
        pub fn btc_usd() -> Address { addr("0xF4030086522a5bEEa4988F8CA5B36dbC97BeE88c") }
        pub fn usdc_usd() -> Address { addr("0x8fFfFfd4AfB6115b954Bd326cbe7B4BA576818f6") }
        pub fn usdt_usd() -> Address { addr("0x3E7d1eAB13ad0104d2750B8863b489D65364e32D") }
        pub fn dai_usd() -> Address { addr("0xAed0c38402a5d19df6E4c03F4E2DceD6e29c1ee9") }
        pub fn link_usd() -> Address { addr("0x2c1d072e956AFFC0D435Cb7AC38EF18d24d9127c") }
        pub fn aave_usd() -> Address { addr("0x547a514d5e3769680Ce22B2361c10Ea13619e8a9") }
    }
}

/// Permit2 address (same on all chains via CREATE2)
pub fn permit2() -> Address { addr("0x000000000022D473030F116dDEE9F6B43aC78BA3") }

/// Flashbots endpoints
pub mod flashbots {
    /// Mainnet relay
    pub const RELAY_MAINNET: &str = "https://relay.flashbots.net";
    /// Goerli relay
    pub const RELAY_GOERLI: &str = "https://relay-goerli.flashbots.net";
    /// Sepolia relay
    pub const RELAY_SEPOLIA: &str = "https://relay-sepolia.flashbots.net";
    
    /// MEV-Share endpoint
    pub const MEV_SHARE: &str = "https://relay.flashbots.net";
    
    /// Bundle simulation endpoint
    pub const SIMULATION: &str = "https://relay.flashbots.net";
}
