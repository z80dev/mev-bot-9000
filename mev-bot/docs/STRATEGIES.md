# MEV Strategies Implementation

## 1. DEX Arbitrage

### Detected Opportunities
- **Same-chain**: Uniswap V2/V3, SushiSwap, Curve pools
- **Calculation**: `profit = output - input - gas_cost - flash_loan_fee`

### Execution Flow
1. Monitor `Swap` events across DEXs
2. Calculate price discrepancies with gas costs
3. Build flash loan + swap path
4. Submit via Flashbots

### Parameters
```yaml
min_profit_eth: 0.001
max_gas_price_gwei: 100
min_price_diff_bps: 50
```

## 2. Liquidation Arbitrage

### Detected Opportunities
- Aave V2/V3, Compound, MakerDAO
- Underwater positions with sufficient collateral

### Execution Flow
1. Monitor `Borrow`, `Repay`, `LiquidationCall` events
2. Query position health factor
3. Calculate liquidation bonus vs gas
4. Execute liquidation with flash loan

### Parameters
```yaml
min_profit_eth: 0.005
min_health_factor: 1.01
max_collateral_value_eth: 100
```

## 3. Cross-Exchange Arbitrage (CEX-DEX)

### Requirements
- WebSocket connections to Binance, Coinbase
- Compare on-chain prices vs CEX prices
- Account for withdrawal/deposit times

### Risk
- High latency between chains
- Bridge risks
- **Not implemented in v1**

## Strategy Priority Matrix

| Strategy | Frequency | Avg Profit | Competition | Priority |
|----------|-----------|------------|-------------|----------|
| DEX Arb  | High      | Low        | Extreme     | 2        |
| Liquidation | Medium | Medium     | High        | 1        |
| Backrun  | High      | Low        | Extreme     | 3        |

## Gas Optimization

### Bundle Ordering
1. High-profit opportunities first
2. Account for gas price changes
3. Batch related transactions

### Flash Loan Selection
- Aave V3: 0.05% fee, multi-asset
- Balancer: 0% fee, single-asset
- Maker: 0% fee, DAI only
