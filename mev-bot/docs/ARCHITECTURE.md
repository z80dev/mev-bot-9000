# MEV Bot Architecture

## Overview
High-performance MEV extraction system with heavy parallelization for Ethereum.

## Core Components

### 1. Event Ingestion Layer (`src/ingestion/`)
- **Mempool Streamer**: Parallel websocket connections to multiple RPC nodes
- **Block Monitor**: Real-time block subscription with reorg handling
- **Event Parser**: Decodes transaction traces and logs concurrently

### 2. Opportunity Detection (`src/strategies/`)
- **Arbitrage Detector**: DEX price differential analysis
- **Liquidation Scanner**: Lending protocol liquidation opportunities
- **Sandwich Detector**: (Optional - High risk, included for completeness)
- **Cross-Chain Arb**: Bridge timing arbitrage

Each strategy runs in isolated tokio tasks with work-stealing queue.

### 3. Simulation Engine (`src/simulation/`)
- **State Provider**: Fork-aware state access
- **EVM Executor**: Parallel transaction simulation using revm
- **Profit Calculator**: Gas-adjusted profit computation

### 4. Execution Engine (`src/execution/`)
- **Bundle Builder**: Constructs Flashbots/EigenPhi bundles
- **Nonce Manager**: Atomic nonce tracking per account
- **Submission Queue**: Priority-ordered execution with backoffs
- **Confirmation Tracker**: Receipt monitoring with timeout handling

### 5. Risk Management (`src/risk/`)
- **Gas Oracle**: Dynamic gas pricing with EIP-1559 support
- **Balance Monitor**: Account health checks
- **Circuit Breakers**: Auto-shutdown on loss thresholds

## Parallelization Strategy

```
┌─────────────────────────────────────────────────────────────┐
│                    Mempool Stream                           │
└─────────────────────────────────────────────────────────────┘
                            │
        ┌───────────────────┼───────────────────┐
        ▼                   ▼                   ▼
   ┌─────────┐        ┌─────────┐        ┌─────────┐
   │ Parser  │        │ Parser  │        │ Parser  │  (N parallel)
   └────┬────┘        └────┬────┘        └────┬────┘
        └───────────────────┼───────────────────┘
                            ▼
              ┌─────────────────────────┐
              │    Opportunity Queue    │
              │   (Lock-free channel)   │
              └─────────────────────────┘
                            │
        ┌───────────────────┼───────────────────┐
        ▼                   ▼                   ▼
   ┌─────────┐        ┌─────────┐        ┌─────────┐
   │ Strategy│        │ Strategy│        │ Strategy│  (M workers)
   │ Worker  │        │ Worker  │        │ Worker  │
   └────┬────┘        └────┬────┘        └────┬────┘
        └───────────────────┼───────────────────┘
                            ▼
              ┌─────────────────────────┐
              │   Simulation Pool       │
              │   (Bounded parallelism) │
              └─────────────────────────┘
                            │
                            ▼
              ┌─────────────────────────┐
              │   Execution Engine      │
              │   (Serialized nonces)   │
              └─────────────────────────┘
```

## Data Flow
1. Raw transactions → Parser workers (parallel decode)
2. Decoded events → Strategy workers (parallel analysis)
3. Opportunities → Simulation pool (bounded parallelism)
4. Validated bundles → Execution queue (serial per account)
5. Submitted bundles → Confirmation tracker

## Concurrency Controls
- **Parser Pool**: 16 workers, CPU-bound
- **Strategy Workers**: 8 per strategy type
- **Simulation Pool**: 4 concurrent (state-heavy)
- **Execution Queue**: Single executor per account

## Safety Mechanisms
1. **Max Gas Price**: Reject bundles above threshold
2. **Daily Loss Limit**: Halt after N ETH loss
3. **Slippage Protection**: Min output enforcement
4. **Reorg Protection**: Wait for N confirmations
5. **Dry Run Mode**: Simulate without submission
