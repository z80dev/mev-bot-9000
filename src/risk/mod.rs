use anyhow::Result;
use chrono::{Datelike, Local, NaiveDate};
use ethers::types::U256;
use std::sync::atomic::{AtomicU32, AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio::time::{interval, Duration};
use tracing::{error, info, warn};

use crate::config::RiskConfig;
use crate::types::{Opportunity, RiskMetrics};

/// Risk management and circuit breaker system
pub struct RiskManager {
    config: RiskConfig,
    
    // Circuit breaker state
    circuit_open: AtomicBool,
    consecutive_failures: Arc<AtomicU32>,
    
    // Daily tracking
    current_date: Arc<RwLock<NaiveDate>>,
    daily_profit_wei: Arc<AtomicU64>,
    daily_loss_wei: Arc<AtomicU64>,
    
    // Metrics
    total_transactions: AtomicU64,
    successful_transactions: AtomicU64,
    failed_transactions: AtomicU64,
    
    // Emergency shutdown
    shutdown: AtomicBool,
}

impl RiskManager {
    pub async fn new(config: &RiskConfig) -> Result<Self> {
        let manager = Self {
            config: config.clone(),
            circuit_open: AtomicBool::new(false),
            consecutive_failures: Arc::new(AtomicU32::new(0)),
            current_date: Arc::new(RwLock::new(Local::now().date_naive())),
            daily_profit_wei: Arc::new(AtomicU64::new(0)),
            daily_loss_wei: Arc::new(AtomicU64::new(0)),
            total_transactions: AtomicU64::new(0),
            successful_transactions: AtomicU64::new(0),
            failed_transactions: AtomicU64::new(0),
            shutdown: AtomicBool::new(false),
        };

        // Start daily reset task
        manager.start_daily_reset_task();

        Ok(manager)
    }

    /// Check if execution is allowed
    pub async fn can_execute(&self) -> bool {
        // Check emergency shutdown
        if self.shutdown.load(Ordering::Relaxed) {
            return false;
        }

        // Check circuit breaker
        if self.config.circuit_breaker_enabled && self.circuit_open.load(Ordering::Relaxed) {
            return false;
        }

        // Check daily loss limit
        if self.daily_loss_exceeded().await {
            warn!("Daily loss limit exceeded! Halting operations.");
            self.open_circuit().await;
            return false;
        }

        true
    }

    /// Validate an opportunity against risk parameters
    pub async fn validate_opportunity(&self, opp: &Opportunity) -> bool {
        // Check gas price
        let max_gas = U256::from(self.config.max_gas_price_gwei) * U256::from(1_000_000_000u64);
        
        for tx in &opp.transactions {
            if let Some(gas_price) = tx.max_fee_per_gas {
                if gas_price > max_gas {
                    warn!("Opportunity {} gas price too high", opp.id);
                    return false;
                }
            }
        }

        // Check expected profit is positive
        if opp.expected_profit == U256::zero() {
            return false;
        }

        true
    }

    /// Record a successful transaction
    pub async fn record_success(&self, profit: Option<U256>) -> Result<()> {
        self.consecutive_failures.store(0, Ordering::Relaxed);
        self.successful_transactions.fetch_add(1, Ordering::Relaxed);
        self.total_transactions.fetch_add(1, Ordering::Relaxed);

        if let Some(profit) = profit {
            let profit_u64 = std::cmp::min(profit.as_u64(), u64::MAX);
            self.daily_profit_wei.fetch_add(profit_u64, Ordering::Relaxed);
        }

        // Close circuit if it was open (recover from temporary issues)
        if self.circuit_open.load(Ordering::Relaxed) {
            self.close_circuit().await;
        }

        Ok(())
    }

    /// Record a failed transaction
    pub async fn record_failure(&self) {
        let failures = self.consecutive_failures.fetch_add(1, Ordering::Relaxed) + 1;
        self.failed_transactions.fetch_add(1, Ordering::Relaxed);
        self.total_transactions.fetch_add(1, Ordering::Relaxed);

        // Check if we should open circuit breaker
        if failures >= self.config.max_consecutive_failures {
            warn!(
                "Opening circuit breaker after {} consecutive failures",
                failures
            );
            self.open_circuit().await;
        }
    }

    /// Open circuit breaker
    pub async fn open_circuit(&self) {
        self.circuit_open.store(true, Ordering::Relaxed);
        error!("CIRCUIT BREAKER OPENED - Halting all operations");
        
        // Could trigger alerts here
    }

    /// Close circuit breaker
    pub async fn close_circuit(&self) {
        self.circuit_open.store(false, Ordering::Relaxed);
        self.consecutive_failures.store(0, Ordering::Relaxed);
        info!("Circuit breaker closed - Resuming operations");
    }

    /// Check if daily loss limit exceeded
    async fn daily_loss_exceeded(&self) -> bool {
        let daily_loss = self.daily_loss_wei.load(Ordering::Relaxed);
        let loss_eth = daily_loss as f64 / 1e18;
        
        loss_eth >= self.config.max_daily_loss_eth
    }

    /// Get current risk metrics
    pub async fn get_metrics(&self) -> RiskMetrics {
        RiskMetrics {
            consecutive_failures: self.consecutive_failures.load(Ordering::Relaxed),
            daily_profit_eth: self.daily_profit_wei.load(Ordering::Relaxed) as f64 / 1e18,
            daily_loss_eth: self.daily_loss_wei.load(Ordering::Relaxed) as f64 / 1e18,
            total_tx_count: self.total_transactions.load(Ordering::Relaxed),
            successful_tx_count: self.successful_transactions.load(Ordering::Relaxed),
            failed_tx_count: self.failed_transactions.load(Ordering::Relaxed),
        }
    }

    /// Manual emergency shutdown
    pub async fn emergency_shutdown(&self) {
        error!("EMERGENCY SHUTDOWN triggered");
        self.shutdown.store(true, Ordering::Relaxed);
        self.open_circuit().await;
    }

    /// Graceful shutdown
    pub async fn shutdown(&self) -> Result<()> {
        info!("Risk manager shutting down...");
        self.shutdown.store(true, Ordering::Relaxed);
        
        // Log final metrics
        let metrics = self.get_metrics().await;
        info!("Final daily profit: {:.6} ETH", metrics.daily_profit_eth);
        info!("Final daily loss: {:.6} ETH", metrics.daily_loss_eth);
        info!("Total transactions: {}", metrics.total_tx_count);
        
        Ok(())
    }

    /// Reset daily counters at midnight
    fn start_daily_reset_task(&self) {
        let daily_profit = Arc::clone(&self.daily_profit_wei);
        let daily_loss = Arc::clone(&self.daily_loss_wei);
        let current_date = Arc::clone(&self.current_date);
        let consecutive_failures = Arc::clone(&self.consecutive_failures);

        tokio::spawn(async move {
            let mut check_interval = interval(Duration::from_secs(60)); // Check every minute

            loop {
                check_interval.tick().await;

                let now = Local::now().date_naive();
                let mut last_date = current_date.write().await;

                if now != *last_date {
                    info!("Daily reset: New day detected");
                    
                    // Reset counters
                    daily_profit.store(0, Ordering::Relaxed);
                    daily_loss.store(0, Ordering::Relaxed);
                    consecutive_failures.store(0, Ordering::Relaxed);
                    
                    *last_date = now;
                }
            }
        });
    }
}
