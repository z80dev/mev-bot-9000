# MEV Bot Coordination Document

This document coordinates all components of the MEV bot system.

## System Overview

```
┌─────────────────────────────────────────────────────────────────────────┐
│                          MEV BOT SYSTEM                                  │
├─────────────────────────────────────────────────────────────────────────┤
│                                                                          │
│  ┌──────────────┐     ┌──────────────┐     ┌──────────────┐             │
│  │   INGESTION  │────▶│  STRATEGIES  │────▶│  EXECUTION   │             │
│  └──────────────┘     └──────────────┘     └──────────────┘             │
│         │                    │                    │                     │
│         ▼                    ▼                    ▼                     │
│  ┌──────────────┐     ┌──────────────┐     ┌──────────────┐             │
│  │   PARSER     │     │ SIMULATION   │     │    RISK      │             │
│  └──────────────┘     └──────────────┘     └──────────────┘             │
│                                                    │                     │
│                                                    ▼                     │
│                                           ┌──────────────┐              │
│                                           │   METRICS    │              │
│                                           └──────────────┘              │
│                                                                          │
└─────────────────────────────────────────────────────────────────────────┘
```

## Component Communication

### 1. Ingestion Layer
**Files**: `src/ingestion/`

**Responsibilities**:
- Connect to multiple RPC endpoints via WebSocket
- Stream pending transactions from mempool
- Parse and filter transactions

**Outputs**:
- `ParsedTx` → Strategy Engine (via channel)

**Parallelism**:
- 4 WebSocket connections (round-robin RPC selection)
- 16 parser workers (CPU-bound transaction decoding)

### 2. Strategy Engine
**Files**: `src/strategies/`

**Responsibilities**:
- Detect arbitrage opportunities
- Detect liquidation opportunities
- Prioritize opportunities by profit

**Inputs**:
- `ParsedTx` from Ingestion

**Outputs**:
- `Opportunity` → Execution Engine (via priority queue)

**Parallelism**:
- 8 strategy workers
- Lock-free opportunity queue

### 3. Execution Engine
**Files**: `src/execution/`

**Responsibilities**:
- Sign transactions
- Submit bundles to Flashbots
- Track confirmations

**Inputs**:
- `Opportunity` from Strategy Engine

**Outputs**:
- `ExecutionResult` → Risk Manager

**Parallelism**:
- Single executor (nonce serialization)
- Async bundle submission

### 4. Risk Manager
**Files**: `src/risk/`

**Responsibilities**:
- Circuit breaker management
- Daily loss tracking
- Emergency shutdown

**State**:
- `consecutive_failures`: Atomic counter
- `daily_loss_eth`: Atomic counter (resets at midnight)
- `circuit_open`: Atomic boolean

### 5. Metrics Collector
**Files**: `src/monitoring/`

**Responsibilities**:
- Prometheus metrics export
- Stats logging
- Performance tracking

**Port**: 9090 (configurable)

## Data Flow

```
1. RAW MEMPOOL TX
   └──► WebSocket Stream
        └──► Parser Workers (16 parallel)
             └──► Filtered ParsedTx
                  └──► Strategy Workers (8 parallel)
                       └──► Opportunity Detection
                            └──► Simulation
                                 └──► Priority Queue
                                      └──► Execution Engine
                                           └──► Bundle Submission
                                                └──► Confirmation
```

## Configuration Coordination

### Files and Their Purposes

| File | Purpose | Hot Reload |
|------|---------|------------|
| `config/bot.toml` | Main configuration | No |
| `config/production.toml` | Production settings | No |
| `.env` | Secrets and API keys | No |

### Environment Variables

```bash
# Required
ALCHEMY_KEY=<alchemy_api_key>
PRIVATE_KEY=<wallet_private_key>

# Optional
INFURA_KEY=<infura_key>
FLASHBOTS_AUTH_KEY=<flashbots_key>
ALERT_WEBHOOK_URL=<discord_webhook>
```

## Safety Checks

### Pre-Execution Validation
1. **Circuit Breaker**: Check if circuit is open
2. **Daily Loss**: Check if limit exceeded
3. **Gas Price**: Validate against max
4. **Balance**: Ensure sufficient funds

### Execution Validation
1. **Simulation**: Dry-run before submission
2. **Nonce**: Atomic nonce management
3. **Bundle Size**: Max 5 transactions
4. **Timeout**: 12 second submission window

## Parallelization Strategy

### CPU-Bound Tasks
- **Transaction Parsing**: 16 workers
  - Decodes transaction data
  - Identifies DEX interactions
  - Filters irrelevant transactions

- **Strategy Analysis**: 8 workers
  - Price calculation
  - Opportunity detection
  - Profit estimation

### I/O-Bound Tasks
- **WebSocket Connections**: 4 concurrent
  - Mempool streaming
  - Block monitoring
  - RPC failover

- **Bundle Submission**: 1 worker
  - Sequential nonce management
  - Flashbots API calls

### Bounded Parallelism
- **Simulation Pool**: 4 concurrent
  - State-heavy operations
  - EVM execution

## Error Handling

### RPC Failures
1. Log error with metrics
2. Retry with exponential backoff
3. Failover to next endpoint
4. Alert if all endpoints fail

### Transaction Failures
1. Record in risk manager
2. Increment consecutive failures
3. Check circuit breaker threshold
4. Alert if critical

### Strategy Failures
1. Log with context
2. Continue processing
3. Alert if pattern detected

## Monitoring

### Prometheus Metrics

```
mempool_transactions_total{source}
opportunities_found_total{strategy}
execution_success_total{strategy}
execution_failure_total
rpc_errors_total{endpoint}
parse_time_microseconds (histogram)
strategy_time_microseconds (histogram)
```

### Alert Conditions

| Condition | Severity | Action |
|-----------|----------|--------|
| Circuit breaker open | CRITICAL | Stop all execution |
| Daily loss exceeded | CRITICAL | Emergency shutdown |
| 10+ RPC errors/min | WARNING | Check connectivity |
| No opportunities 1hr | INFO | Review strategies |
| Memory > 80% | WARNING | Scale or restart |

## Deployment Checklist

### Pre-Deployment
- [ ] Run testnet for 48 hours
- [ ] Verify all circuit breakers work
- [ ] Test emergency scripts
- [ ] Review profit/loss on testnet
- [ ] Secure wallet with limited funds

### Deployment
- [ ] Start with dry-run mode
- [ ] Monitor for 24 hours
- [ ] Gradually reduce dry-run
- [ ] Set up alerts
- [ ] Document configuration

### Post-Deployment
- [ ] Monitor metrics daily
- [ ] Review opportunity detection
- [ ] Adjust gas prices
- [ ] Update DEX pools list
- [ ] Rotate API keys monthly

## Emergency Procedures

### 1. Circuit Breaker Triggered
```bash
# Check logs
tail -f logs/mev-bot.log | grep -i "circuit"

# Manual reset (if safe)
curl -X POST localhost:9090/reset-circuit

# Or restart with dry-run
./scripts/run.sh config/bot.toml --dry-run
```

### 2. Stuck Transactions
```bash
# Cancel pending transactions
./scripts/emergency_cancel.sh $PRIVATE_KEY
```

### 3. Fund Recovery
```bash
# Withdraw all funds
./scripts/emergency_withdraw.sh --to <SAFE_ADDRESS>
```

## Performance Tuning

### Increasing Throughput
1. Add more parser workers (CPU dependent)
2. Add more RPC endpoints
3. Optimize strategy algorithms

### Reducing Latency
1. Use geographically close RPC nodes
2. Reduce simulation depth
3. Increase gas price for faster inclusion

### Resource Limits
- **Memory**: 2GB recommended
- **CPU**: 2 cores minimum
- **Network**: Low-latency connection required

## Version Control

### Branching Strategy
- `main`: Stable releases
- `develop`: Integration branch
- `feature/*`: New features
- `hotfix/*`: Critical fixes

### Commit Messages
```
feat(ingestion): add WebSocket failover
fix(strategies): correct profit calculation
docs: update deployment guide
refactor(execution): simplify nonce management
```

## Testing Strategy

### Unit Tests
```bash
cargo test
```

### Integration Tests
```bash
# Testnet dry-run
cargo run -- --config config/testnet.toml --dry-run
```

### Load Tests
```bash
# Simulate high mempool volume
./scripts/load_test.sh --tps 1000
```

## Future Improvements

### Planned Features
1. [ ] Cross-chain arbitrage
2. [ ] MEV-Share integration
3. [ ] Machine learning for opportunity prediction
4. [ ] Multi-block bundle optimization
5. [ ] Gas price prediction

### Known Limitations
1. Single-chain only (Ethereum mainnet)
2. Limited DEX coverage
3. No mempool decryption
4. Basic liquidation detection

---

**Last Updated**: 2024-01
**Version**: 0.1.0
**Maintainer**: MEV Bot Team
