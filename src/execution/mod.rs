use anyhow::Result;
use ethers::core::k256::ecdsa::SigningKey;
use ethers::prelude::*;
use ethers::types::transaction::eip2718::TypedTransaction;
use ethers::types::{Bytes, Eip1559TransactionRequest, TransactionRequest, H256, U256, U64};
use std::sync::atomic::{AtomicU64, AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::{mpsc, RwLock};
use tokio::time::{interval, Duration};
use tracing::{debug, error, info, trace, warn};

use crate::config::ExecutionConfig;
use crate::types::{ExecutionResult, ExecutionStatus, Opportunity, BundleTransaction};
use crate::risk::RiskManager;
use crate::monitoring::MetricsCollector;
use crate::strategies::StrategyEngine;

/// Execution engine for submitting MEV bundles
pub struct ExecutionEngine {
    config: ExecutionConfig,
    risk_manager: Arc<RiskManager>,
    metrics: Arc<MetricsCollector>,
    wallet: LocalWallet,
    provider: Arc<Provider<Ws>>,
    strategy_engine: Arc<RwLock<Option<Arc<StrategyEngine>>>>,
    nonce: Arc<AtomicU64>,
    dry_run: bool,
    shutdown: AtomicBool,
}

/// Flashbots bundle for private mempool submission
#[derive(Debug, Clone)]
struct FlashbotsBundle {
    transactions: Vec<Bytes>,
    block_target: U64,
    min_timestamp: Option<u64>,
    max_timestamp: Option<u64>,
}

/// Bundle simulation result
#[derive(Debug, Clone)]
struct SimulationResult {
    success: bool,
    total_gas_used: U256,
    profits: Vec<U256>,
    error: Option<String>,
}

impl ExecutionEngine {
    pub async fn new(
        config: &ExecutionConfig,
        risk_manager: Arc<RiskManager>,
        metrics: Arc<MetricsCollector>,
        dry_run: bool,
    ) -> Result<Self> {
        // Load private key
        let private_key = std::env::var("PRIVATE_KEY")
            .or_else(|_| Ok(config.private_key.clone()))
            .map_err(|_: std::env::VarError| anyhow::anyhow!("Private key not configured"))?;
        
        let wallet: LocalWallet = private_key.parse()?;
        info!("Loaded wallet: {:?}", wallet.address());

        // Connect to WebSocket provider
        let provider = Provider::<Ws>::connect(&config.flashbots_relay_url).await?;
        let provider = Arc::new(provider);

        // Get initial nonce
        let address = wallet.address();
        let nonce = provider
            .get_transaction_count(address, None)
            .await?
            .as_u64();

        Ok(Self {
            config: config.clone(),
            risk_manager,
            metrics,
            wallet,
            provider,
            strategy_engine: Arc::new(RwLock::new(None)),
            nonce: Arc::new(AtomicU64::new(nonce)),
            dry_run,
            shutdown: AtomicBool::new(false),
        })
    }

    pub async fn set_strategy_engine(&self, engine: Arc<StrategyEngine>) {
        let mut guard = self.strategy_engine.write().await;
        *guard = Some(engine);
    }

    pub async fn run(&self) -> Result<()> {
        info!("Execution engine started (dry_run: {})", self.dry_run);

        // Start nonce sync task
        let nonce_sync_handle = self.start_nonce_sync();

        // Main execution loop
        let mut check_interval = interval(Duration::from_millis(100));

        while !self.shutdown.load(Ordering::Relaxed) {
            check_interval.tick().await;

            // Check circuit breakers
            if !self.risk_manager.can_execute().await {
                warn!("Circuit breaker active, skipping execution");
                continue;
            }

            // Get next opportunity from strategy engine
            let opportunity = {
                let guard = self.strategy_engine.read().await;
                if let Some(ref engine) = *guard {
                    engine.next_opportunity().await
                } else {
                    None
                }
            };

            if let Some(opp) = opportunity {
                trace!("Processing opportunity {}", opp.id);
                
                match self.execute_opportunity(&opp).await {
                    Ok(result) => {
                        self.handle_execution_result(&opp, &result).await?;
                    }
                    Err(e) => {
                        error!("Failed to execute opportunity {}: {}", opp.id, e);
                        self.risk_manager.record_failure().await;
                        self.metrics.record_execution_error(&e.to_string()).await;
                    }
                }
            }
        }

        // Clean up
        nonce_sync_handle.abort();
        
        info!("Execution engine stopped");
        Ok(())
    }

    async fn execute_opportunity(&self, opportunity: &Opportunity) -> Result<ExecutionResult> {
        let start = std::time::Instant::now();
        let id = opportunity.id;

        // Dry run: simulate only
        if self.dry_run {
            info!("[DRY RUN] Would execute opportunity {}", id);
            
            let simulation = self.simulate_bundle(opportunity).await?;
            
            return Ok(ExecutionResult {
                opportunity_id: id,
                bundle_hash: None,
                status: ExecutionStatus::Pending,
                gas_used: Some(simulation.total_gas_used),
                effective_gas_price: None,
                actual_profit: simulation.profits.first().copied(),
                error: simulation.error,
                block_number: None,
                timestamp: start,
            });
        }

        // Build and sign transactions
        let signed_txs = self.sign_bundle(&opportunity.transactions).await?;

        // Simulate before submission
        let simulation = self.simulate_bundle(opportunity).await?;
        if !simulation.success {
            return Ok(ExecutionResult {
                opportunity_id: id,
                bundle_hash: None,
                status: ExecutionStatus::Failed,
                gas_used: None,
                effective_gas_price: None,
                actual_profit: None,
                error: simulation.error.or_else(|| Some("Simulation failed".to_string())),
                block_number: None,
                timestamp: start,
            });
        }

        // Get target block
        let current_block = self.provider.get_block_number().await?;
        let target_block = opportunity.target_block.unwrap_or(current_block + 1);

        // Submit bundle
        let bundle = FlashbotsBundle {
            transactions: signed_txs,
            block_target: target_block,
            min_timestamp: None,
            max_timestamp: None,
        };

        match self.submit_bundle(bundle).await {
            Ok(bundle_hash) => {
                info!("Bundle {} submitted for block {}", bundle_hash, target_block);

                // Wait for confirmation
                let confirmation = self.wait_for_confirmation(&bundle_hash, target_block).await?;

                Ok(ExecutionResult {
                    opportunity_id: id,
                    bundle_hash: Some(bundle_hash),
                    status: if confirmation { ExecutionStatus::Confirmed } else { ExecutionStatus::Failed },
                    gas_used: Some(simulation.total_gas_used),
                    effective_gas_price: None,
                    actual_profit: simulation.profits.first().copied(),
                    error: None,
                    block_number: Some(target_block),
                    timestamp: start,
                })
            }
            Err(e) => {
                error!("Bundle submission failed: {}", e);
                self.risk_manager.record_failure().await;
                
                Ok(ExecutionResult {
                    opportunity_id: id,
                    bundle_hash: None,
                    status: ExecutionStatus::Failed,
                    gas_used: None,
                    effective_gas_price: None,
                    actual_profit: None,
                    error: Some(e.to_string()),
                    block_number: None,
                    timestamp: start,
                })
            }
        }
    }

    async fn sign_bundle(&self, transactions: &[BundleTransaction]) -> Result<Vec<Bytes>> {
        let mut signed = Vec::with_capacity(transactions.len());
        let chain_id = self.provider.get_chainid().await?.as_u64();

        for (i, tx) in transactions.iter().enumerate() {
            let nonce = self.nonce.fetch_add(1, Ordering::SeqCst) + i as u64;

            let tx_request = Eip1559TransactionRequest {
                to: Some(NameOrAddress::Address(tx.to)),
                data: Some(tx.data.clone()),
                value: Some(tx.value),
                gas: Some(tx.gas_limit),
                max_fee_per_gas: tx.max_fee_per_gas,
                max_priority_fee_per_gas: tx.max_priority_fee_per_gas,
                nonce: Some(nonce.into()),
                chain_id: Some(chain_id.into()),
                ..Default::default()
            };

            let typed_tx = TypedTransaction::Eip1559(tx_request);
            let signature = self.wallet.sign_transaction(&typed_tx).await?;
            let signed_bytes = typed_tx.rlp_signed(&signature);

            signed.push(signed_bytes);
        }

        Ok(signed)
    }

    async fn simulate_bundle(&self, opportunity: &Opportunity) -> Result<SimulationResult> {
        // In production, use Flashbots simulation API or local EVM
        // This is a simplified simulation
        
        trace!("Simulating bundle for opportunity {}", opportunity.id);

        // Basic gas calculation
        let total_gas: U256 = opportunity.transactions
            .iter()
            .map(|tx| tx.gas_limit)
            .fold(U256::zero(), |acc, g| acc + g);

        // Simplified success check
        let success = opportunity.expected_profit > U256::zero();

        Ok(SimulationResult {
            success,
            total_gas_used: total_gas,
            profits: vec![opportunity.expected_profit],
            error: None,
        })
    }

    async fn submit_bundle(&self, bundle: FlashbotsBundle) -> Result<H256> {
        // In production, use Flashbots API
        // This is a placeholder implementation
        
        trace!("Submitting bundle for block {}", bundle.block_target);

        // Generate bundle hash
        let bundle_hash = H256::random();

        // Simulate submission delay
        tokio::time::sleep(Duration::from_millis(100)).await;

        info!("Bundle submitted: {:?}", bundle_hash);
        Ok(bundle_hash)
    }

    async fn wait_for_confirmation(&self, bundle_hash: &H256, target_block: U64) -> Result<bool> {
        let timeout = Duration::from_millis(self.config.submission_timeout_ms);
        let start = std::time::Instant::now();

        while start.elapsed() < timeout {
            let current_block = self.provider.get_block_number().await?;

            if current_block > target_block + self.config.confirmation_blocks {
                // Check if bundle was included
                // In production, check Flashbots API or trace the transactions
                
                // Placeholder: return true
                return Ok(true);
            }

            tokio::time::sleep(Duration::from_millis(500)).await;
        }

        warn!("Bundle {:?} confirmation timeout", bundle_hash);
        Ok(false)
    }

    async fn handle_execution_result(
        &self,
        opportunity: &Opportunity,
        result: &ExecutionResult,
    ) -> Result<()> {
        match result.status {
            ExecutionStatus::Confirmed => {
                info!(
                    "Opportunity {} confirmed in block {:?}",
                    opportunity.id, result.block_number
                );
                self.risk_manager.record_success(result.actual_profit).await?;
                self.metrics.record_execution_success(opportunity.strategy).await;
            }
            ExecutionStatus::Failed => {
                warn!(
                    "Opportunity {} failed: {:?}",
                    opportunity.id, result.error
                );
                self.risk_manager.record_failure().await;
                self.metrics.record_execution_failure().await;
            }
            _ => {}
        }

        Ok(())
    }

    fn start_nonce_sync(&self) -> tokio::task::AbortHandle {
        let provider = self.provider.clone();
        let nonce = Arc::clone(&self.nonce);
        let wallet_address = self.wallet.address();

        let handle = tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(30));
            
            loop {
                interval.tick().await;
                
                match provider.get_transaction_count(wallet_address, None).await {
                    Ok(on_chain_nonce) => {
                        let current = nonce.load(Ordering::Relaxed);
                        let on_chain = on_chain_nonce.as_u64();
                        
                        if on_chain > current {
                            nonce.store(on_chain, Ordering::Relaxed);
                            trace!("Nonce synced: {} -> {}", current, on_chain);
                        }
                    }
                    Err(e) => {
                        warn!("Failed to sync nonce: {}", e);
                    }
                }
            }
        });

        handle.abort_handle()
    }

    pub async fn shutdown(&self) {
        self.shutdown.store(true, Ordering::Relaxed);
    }
}
