# Safety & Risk Management

## ⚠️ CRITICAL WARNINGS

### Financial Risk
- **MEV is a zero-sum game** - you compete with professionals
- **Gas costs can exceed profits** - failed transactions cost money
- **Flash loan fees** - 0.05-0.09% on every arbitrage
- **Impermanent loss** - if positions get stuck

### Technical Risk
- **Smart contract bugs** - Can drain funds instantly
- **Reorgs** - Transactions may be undone
- **RPC failures** - Missed opportunities or stuck funds
- **Nonce collisions** - Transaction failures

## Circuit Breakers

### Automatic Shutdowns
```rust
pub struct CircuitBreakers {
    /// Halt after this many consecutive failures
    max_consecutive_failures: u32,
    /// Halt if daily loss exceeds this
    max_daily_loss_eth: f64,
    /// Halt if gas price spikes
    max_gas_price_gwei: u64,
    /// Halt if balance drops below
    min_balance_eth: f64,
}
```

### Health Checks
- Balance monitoring every 30s
- Gas price tracking every block
- Success rate calculation per strategy
- RPC endpoint rotation on failure

## Pre-Deployment Checklist

### Testnet Validation
- [ ] Run on Sepolia for 48 hours minimum
- [ ] Verify all strategy simulations pass
- [ ] Test emergency shutdown
- [ ] Validate profit calculations

### Mainnet Preparation
- [ ] Start with 0.1 ETH maximum
- [ ] Enable dry-run mode first
- [ ] Set conservative profit thresholds
- [ ] Have emergency withdrawal script ready

## Operational Security

### Wallet Management
```rust
// Use separate wallets for different strategies
pub struct WalletConfig {
    arb_wallet: LocalWallet,
    liquidation_wallet: LocalWallet,
    backup_wallet: LocalWallet,
}
```

### Secrets Management
- Never commit private keys
- Use environment variables or KMS
- Rotate RPC endpoints
- Monitor for leaked keys

## Monitoring Alerts

### Critical Alerts (Immediate Action)
- Balance drops 20% in 1 hour
- 10 consecutive failed transactions
- Gas price > 200 gwei sustained
- RPC down for > 2 minutes

### Warning Alerts (Review)
- Success rate drops below 50%
- No opportunities found in 6 hours
- Memory usage above 80%
- Disk space below 10%

## Emergency Procedures

### Immediate Shutdown
```bash
# Kill all bot processes
pkill -f "mev-bot"

# Cancel pending transactions
# (Script provided in scripts/emergency_cancel.sh)
```

### Fund Recovery
```bash
# Emergency withdrawal script
./scripts/emergency_withdraw.sh --to <SAFE_ADDRESS>
```
