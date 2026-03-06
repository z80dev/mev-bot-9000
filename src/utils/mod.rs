/// Utility functions for the MEV bot

use ethers::types::{Address, U256, H256};
use std::time::{SystemTime, UNIX_EPOCH};

/// Get current timestamp in milliseconds
pub fn current_timestamp_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}

/// Format wei amount to ETH string with 6 decimal places
pub fn format_eth(wei: U256) -> String {
    let eth = ethers::utils::format_ether(wei);
    format!("{:.6} ETH", eth.parse::<f64>().unwrap_or(0.0))
}

/// Calculate gas cost in ETH
pub fn gas_cost_eth(gas_used: U256, gas_price: U256) -> f64 {
    let cost_wei = gas_used * gas_price;
    ethers::utils::format_ether(cost_wei)
        .parse::<f64>()
        .unwrap_or(0.0)
}

/// Check if an address is a known DEX router
pub fn is_dex_router(addr: &Address) -> bool {
    let known_routers = [
        "0x7a250d5630B4cF539739dF2C5dAcb4c659F2488D", // Uniswap V2
        "0xE592427A0AEce92De3Edee1F18E0157C05861564", // Uniswap V3
        "0xd9e1cE17f2641f24aE83637ab66a2cca9C378B9F", // SushiSwap
        "0x68b3465833fb72A70ecDF485E0e4C7bD8665Fc45", // Uniswap V3 Universal Router
    ];

    known_routers.iter().any(|&r| {
        r.parse::<Address>().map(|known| known == *addr).unwrap_or(false)
    })
}

/// Generate unique opportunity ID
pub fn generate_opportunity_id() -> H256 {
    H256::random()
}

/// Parse method selector from transaction data
pub fn parse_method_selector(data: &[u8]) -> Option<String> {
    if data.len() >= 4 {
        Some(hex::encode(&data[0..4]))
    } else {
        None
    }
}

/// Calculate price impact percentage
pub fn calculate_price_impact(amount_in: U256, reserves: U256) -> f64 {
    if reserves.is_zero() {
        return 0.0;
    }
    
    let impact = (amount_in.as_u128() as f64 / reserves.as_u128() as f64) * 100.0;
    impact.min(100.0) // Cap at 100%
}

/// Convert basis points to percentage
pub fn bps_to_percent(bps: u32) -> f64 {
    bps as f64 / 100.0
}

/// Slippage protection: calculate minimum output
pub fn apply_slippage(amount: U256, slippage_bps: u32) -> U256 {
    let slippage_factor = U256::from(10000 - slippage_bps);
    amount * slippage_factor / U256::from(10000u32)
}

/// Safe division with zero check
pub fn safe_div(a: U256, b: U256) -> Option<U256> {
    if b.is_zero() {
        None
    } else {
        Some(a / b)
    }
}

/// Truncate bytes to maximum length for logging
pub fn truncate_bytes(data: &[u8], max_len: usize) -> String {
    if data.len() <= max_len {
        hex::encode(data)
    } else {
        format!("{}... ({} bytes)", hex::encode(&data[..max_len]), data.len())
    }
}

/// Validate Ethereum address
pub fn validate_address(addr: &str) -> Option<Address> {
    addr.parse().ok()
}

/// Convert U256 to f64 safely
pub fn u256_to_f64(value: U256) -> f64 {
    // Limit precision to avoid overflow
    if value > U256::from(u64::MAX) {
        value.as_u128() as f64
    } else {
        value.as_u64() as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_eth() {
        let wei = ethers::utils::parse_ether("1.5").unwrap();
        let formatted = format_eth(wei);
        assert!(formatted.contains("1.500000"));
    }

    #[test]
    fn test_apply_slippage() {
        let amount = U256::from(10000u64);
        let result = apply_slippage(amount, 50); // 0.5% slippage
        assert_eq!(result, U256::from(9950u64));
    }

    #[test]
    fn test_parse_method_selector() {
        let data = hex::decode("a9059cbb0000000000").unwrap();
        let selector = parse_method_selector(&data);
        assert_eq!(selector, Some("a9059cbb".to_string()));
    }

    #[test]
    fn test_bps_to_percent() {
        assert_eq!(bps_to_percent(100), 1.0);
        assert_eq!(bps_to_percent(50), 0.5);
        assert_eq!(bps_to_percent(1), 0.01);
    }
}
