use anyhow::Result;
use metrics::{counter, gauge, histogram};
use metrics_exporter_prometheus::PrometheusBuilder;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::RwLock;
use tokio::time::{interval, Duration, Instant};
use tracing::{debug, info, trace, warn};

use crate::config::MonitoringConfig;
use crate::types::{BlockInfo, StrategyType};

/// Metrics collection and monitoring
pub struct MetricsCollector {
    config: MonitoringConfig,
    start_time: Instant,
    
    // Counters
    mempool_tx_count: AtomicU64,
    dropped_tx_count: AtomicU64,
    dropped_opportunity_count: AtomicU64,
    opportunity_found_count: AtomicU64,
    execution_success_count: AtomicU64,
    execution_failure_count: AtomicU64,
    rpc_error_count: AtomicU64,
    
    // Gauges
    current_block: AtomicU64,
    opportunity_queue_size: AtomicU64,
    parse_time_micros: AtomicU64,
    strategy_time_micros: AtomicU64,
    
    // Per-source stats
    source_stats: Arc<RwLock<HashMap<String, SourceStats>>>,
}

#[derive(Debug, Clone)]
struct SourceStats {
    tx_count: u64,
    last_seen: Instant,
}

impl Default for SourceStats {
    fn default() -> Self {
        Self {
            tx_count: 0,
            last_seen: Instant::now(),
        }
    }
}

impl MetricsCollector {
    pub async fn new(config: &MonitoringConfig) -> Result<Self> {
        // Start Prometheus exporter
        let addr: SocketAddr = format!("0.0.0.0:{}", config.metrics_port).parse()?;
        
        PrometheusBuilder::new()
            .with_http_listener(addr)
            .install_recorder()?;

        info!("Prometheus metrics exporter started on port {}", config.metrics_port);

        Ok(Self {
            config: config.clone(),
            start_time: Instant::now(),
            mempool_tx_count: AtomicU64::new(0),
            dropped_tx_count: AtomicU64::new(0),
            dropped_opportunity_count: AtomicU64::new(0),
            opportunity_found_count: AtomicU64::new(0),
            execution_success_count: AtomicU64::new(0),
            execution_failure_count: AtomicU64::new(0),
            rpc_error_count: AtomicU64::new(0),
            current_block: AtomicU64::new(0),
            opportunity_queue_size: AtomicU64::new(0),
            parse_time_micros: AtomicU64::new(0),
            strategy_time_micros: AtomicU64::new(0),
            source_stats: Arc::new(RwLock::new(HashMap::new())),
        })
    }

    /// Record a mempool transaction
    pub async fn record_mempool_tx(&self, source: &str) {
        let count = self.mempool_tx_count.fetch_add(1, Ordering::Relaxed) + 1;
        counter!("mempool_transactions_total", "source" => source.to_string()).increment(1);

        // Update source stats
        let mut stats = self.source_stats.write().await;
        let tx_count = stats.get(source).map(|s| s.tx_count).unwrap_or(0) + 1;
        stats.insert(
            source.to_string(),
            SourceStats {
                tx_count,
                last_seen: Instant::now(),
            },
        );

        trace!("Recorded mempool tx from {} (total: {})", source, count);
    }

    /// Record a dropped transaction
    pub async fn record_dropped_tx(&self, reason: &str) {
        let count = self.dropped_tx_count.fetch_add(1, Ordering::Relaxed) + 1;
        counter!("dropped_transactions_total", "reason" => reason.to_string()).increment(1);
        trace!("Recorded dropped tx (reason: {}, total: {})", reason, count);
    }

    /// Record a dropped opportunity
    pub async fn record_dropped_opportunity(&self, reason: &str) {
        let count = self.dropped_opportunity_count.fetch_add(1, Ordering::Relaxed) + 1;
        counter!("dropped_opportunities_total", "reason" => reason.to_string()).increment(1);
        trace!("Recorded dropped opportunity (reason: {}, total: {})", reason, count);
    }

    /// Record an opportunity found
    pub async fn record_opportunity_found(&self, strategy: &str) {
        let count = self.opportunity_found_count.fetch_add(1, Ordering::Relaxed) + 1;
        counter!("opportunities_found_total", "strategy" => strategy.to_string()).increment(1);
        debug!("Recorded opportunity found (strategy: {}, total: {})", strategy, count);
    }

    /// Record successful execution
    pub async fn record_execution_success(&self, strategy: StrategyType) {
        let count = self.execution_success_count.fetch_add(1, Ordering::Relaxed) + 1;
        counter!("execution_success_total", "strategy" => format!("{:?}", strategy)).increment(1);
        debug!("Recorded execution success (total: {})", count);
    }

    /// Record failed execution
    pub async fn record_execution_failure(&self) {
        let count = self.execution_failure_count.fetch_add(1, Ordering::Relaxed) + 1;
        counter!("execution_failure_total").increment(1);
        debug!("Recorded execution failure (total: {})", count);
    }

    /// Record RPC error
    pub async fn record_rpc_error(&self, endpoint: &str) {
        let count = self.rpc_error_count.fetch_add(1, Ordering::Relaxed) + 1;
        counter!("rpc_errors_total", "endpoint" => endpoint.to_string()).increment(1);
        warn!("Recorded RPC error (endpoint: {}, total: {})", endpoint, count);
    }

    /// Record block info
    pub async fn record_block(&self, block: &BlockInfo) {
        let number = block.number.as_u64();
        self.current_block.store(number, Ordering::Relaxed);
        
        gauge!("current_block_number").set(number as f64);
        gauge!("block_gas_used").set(block.gas_used.as_u64() as f64);
        gauge!("block_gas_limit").set(block.gas_limit.as_u64() as f64);
        gauge!("block_transaction_count").set(block.transactions.len() as f64);

        if let Some(base_fee) = block.base_fee_per_gas {
            gauge!("base_fee_per_gas").set(base_fee.as_u64() as f64);
        }
    }

    /// Record parse time
    pub async fn record_parse_time(&self, micros: u64) {
        self.parse_time_micros.store(micros, Ordering::Relaxed);
        histogram!("parse_time_microseconds").record(micros as f64);
    }

    /// Record strategy analysis time
    pub async fn record_strategy_time(&self, micros: u64) {
        self.strategy_time_micros.store(micros, Ordering::Relaxed);
        histogram!("strategy_time_microseconds").record(micros as f64);
    }

    /// Update opportunity queue size
    pub async fn update_queue_size(&self, size: usize) {
        self.opportunity_queue_size.store(size as u64, Ordering::Relaxed);
        gauge!("opportunity_queue_size").set(size as f64);
    }

    /// Record execution error
    pub async fn record_execution_error(&self, error: &str) {
        counter!("execution_errors_total", "error" => error.to_string()).increment(1);
    }

    /// Get current statistics summary
    pub async fn get_stats(&self) -> StatsSummary {
        let uptime_secs = self.start_time.elapsed().as_secs();
        let source_stats = self.source_stats.read().await;

        StatsSummary {
            uptime_secs,
            mempool_tx_count: self.mempool_tx_count.load(Ordering::Relaxed),
            dropped_tx_count: self.dropped_tx_count.load(Ordering::Relaxed),
            dropped_opportunity_count: self.dropped_opportunity_count.load(Ordering::Relaxed),
            opportunity_found_count: self.opportunity_found_count.load(Ordering::Relaxed),
            execution_success_count: self.execution_success_count.load(Ordering::Relaxed),
            execution_failure_count: self.execution_failure_count.load(Ordering::Relaxed),
            rpc_error_count: self.rpc_error_count.load(Ordering::Relaxed),
            current_block: self.current_block.load(Ordering::Relaxed),
            opportunity_queue_size: self.opportunity_queue_size.load(Ordering::Relaxed),
            active_sources: source_stats.len(),
        }
    }

    /// Start periodic stats logging
    pub async fn start_stats_logging(&self) {
        let mut log_interval = interval(Duration::from_secs(self.config.stats_interval_secs));

        loop {
            log_interval.tick().await;
            
            let stats = self.get_stats().await;
            
            info!(
                "Stats | Uptime: {}m | Block: {} | Mempool TX: {} | Opportunities: {} | Executions: {}/{}",
                stats.uptime_secs / 60,
                stats.current_block,
                stats.mempool_tx_count,
                stats.opportunity_found_count,
                stats.execution_success_count,
                stats.execution_failure_count
            );
        }
    }

    /// Graceful shutdown
    pub async fn shutdown(&self) -> Result<()> {
        info!("Metrics collector shutting down...");
        
        // Log final stats
        let stats = self.get_stats().await;
        info!("Final stats: {:?}", stats);
        
        Ok(())
    }
}

/// Statistics summary for logging
#[derive(Debug, Clone)]
pub struct StatsSummary {
    pub uptime_secs: u64,
    pub mempool_tx_count: u64,
    pub dropped_tx_count: u64,
    pub dropped_opportunity_count: u64,
    pub opportunity_found_count: u64,
    pub execution_success_count: u64,
    pub execution_failure_count: u64,
    pub rpc_error_count: u64,
    pub current_block: u64,
    pub opportunity_queue_size: u64,
    pub active_sources: usize,
}
