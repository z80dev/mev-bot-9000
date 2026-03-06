use anyhow::Result;
use clap::Parser;
use std::sync::Arc;
use tokio::signal;
use tracing::{info, warn, error};

mod config;
mod contracts;
mod types;
mod ingestion;
mod strategies;
mod simulation;
mod execution;
mod risk;
mod monitoring;
mod utils;

use config::BotConfig;
use ingestion::MempoolIngestion;
use strategies::StrategyEngine;
use execution::ExecutionEngine;
use risk::RiskManager;
use monitoring::MetricsCollector;

#[derive(Parser, Debug)]
#[command(name = "mev-bot")]
#[command(about = "High-performance MEV extraction bot")]
struct Cli {
    /// Configuration file path
    #[arg(short, long, default_value = "config/bot.toml")]
    config: String,

    /// Run in dry-run mode (simulate only, no submission)
    #[arg(long)]
    dry_run: bool,

    /// Enable debug logging
    #[arg(short, long)]
    verbose: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    // Initialize logging
    let subscriber = tracing_subscriber::fmt()
        .with_env_filter(
            if cli.verbose {
                "mev_bot=debug,info"
            } else {
                "mev_bot=info,warn"
            }
        )
        .with_target(false)
        .with_thread_ids(true)
        .with_timer(tracing_subscriber::fmt::time::ChronoLocal::rfc_3339())
        .init();

    info!("Starting MEV Bot v{}", env!("CARGO_PKG_VERSION"));

    // Load configuration
    let config = Arc::new(BotConfig::load(&cli.config).await?);
    info!("Configuration loaded from {}", cli.config);

    // Initialize risk manager (circuit breakers)
    let risk_manager = Arc::new(RiskManager::new(&config.risk).await?);
    info!("Risk manager initialized");

    // Initialize metrics collector
    let metrics = Arc::new(MetricsCollector::new(&config.monitoring).await?);
    info!("Metrics collector started");

    // Initialize strategy engine with parallel workers
    let strategy_engine = Arc::new(
        StrategyEngine::new(&config.strategies, risk_manager.clone(), metrics.clone()).await?
    );
    info!("Strategy engine initialized with {} workers", config.strategies.worker_count);

    // Initialize execution engine
    let execution_engine = Arc::new(
        ExecutionEngine::new(&config.execution, risk_manager.clone(), metrics.clone(), cli.dry_run).await?
    );
    info!("Execution engine initialized (dry_run: {})", cli.dry_run);

    // Initialize mempool ingestion (multiple parallel streams)
    let ingestion = MempoolIngestion::new(
        &config.ingestion,
        strategy_engine.clone(),
        metrics.clone(),
    ).await?;
    info!("Mempool ingestion initialized with {} endpoints", config.ingestion.rpc_endpoints.len());

    // Start all components
    let ingestion_handle = tokio::spawn(async move {
        if let Err(e) = ingestion.run().await {
            error!("Ingestion error: {}", e);
        }
    });

    let strategy_handle = tokio::spawn(async move {
        if let Err(e) = strategy_engine.run().await {
            error!("Strategy engine error: {}", e);
        }
    });

    let execution_handle = tokio::spawn(async move {
        if let Err(e) = execution_engine.run().await {
            error!("Execution engine error: {}", e);
        }
    });

    info!("All components started - bot is running");

    // Wait for shutdown signal
    tokio::select! {
        _ = signal::ctrl_c() => {
            info!("Received shutdown signal, stopping...");
        }
        _ = ingestion_handle => {
            warn!("Ingestion stopped unexpectedly");
        }
        _ = strategy_handle => {
            warn!("Strategy engine stopped unexpectedly");
        }
        _ = execution_handle => {
            warn!("Execution engine stopped unexpectedly");
        }
    }

    // Graceful shutdown
    info!("Shutting down gracefully...");
    risk_manager.shutdown().await?;
    metrics.shutdown().await?;

    info!("Shutdown complete");
    Ok(())
}
