use anyhow::Result;
use ethers::prelude::*;
use ethers::providers::{Provider, Ws};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

use crate::config::RpcConfig;

/// Manages a pool of RPC connections with failover
pub struct RpcPool {
    endpoints: Vec<RpcConfig>,
    current_index: AtomicUsize,
    providers: RwLock<Vec<Arc<Provider<Ws>>>>,
}

impl RpcPool {
    pub async fn new(endpoints: &[RpcConfig]) -> Result<Self> {
        if endpoints.is_empty() {
            anyhow::bail!("No RPC endpoints configured");
        }

        let mut providers = Vec::with_capacity(endpoints.len());

        for (i, config) in endpoints.iter().enumerate() {
            match Self::connect(config).await {
                Ok(provider) => {
                    info!("Connected to RPC endpoint {}: {}", i, config.url);
                    providers.push(Arc::new(provider));
                }
                Err(e) => {
                    warn!("Failed to connect to RPC endpoint {}: {}", i, e);
                    // Continue with other endpoints
                }
            }
        }

        if providers.is_empty() {
            anyhow::bail!("Failed to connect to any RPC endpoint");
        }

        Ok(Self {
            endpoints: endpoints.to_vec(),
            current_index: AtomicUsize::new(0),
            providers: RwLock::new(providers),
        })
    }

    async fn connect(config: &RpcConfig) -> Result<Provider<Ws>> {
        let ws_url = config
            .ws_url
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("No WebSocket URL configured"))?;

        let provider = Provider::<Ws>::connect(ws_url).await?;
        
        // Verify connection
        let _ = provider.get_block_number().await?;
        
        Ok(provider)
    }

    /// Get a WebSocket provider using round-robin selection
    pub async fn get_ws_provider(&self) -> Result<Arc<Provider<Ws>>> {
        let providers = self.providers.read().await;
        
        if providers.is_empty() {
            anyhow::bail!("No available providers");
        }

        let index = self.current_index.fetch_add(1, Ordering::Relaxed) % providers.len();
        Ok(providers[index].clone())
    }

    /// Get provider by priority (lowest priority number = highest priority)
    pub async fn get_provider_by_priority(&self) -> Result<Arc<Provider<Ws>>> {
        let providers = self.providers.read().await;
        
        if providers.is_empty() {
            anyhow::bail!("No available providers");
        }

        // Return the first provider (assumes endpoints are sorted by priority)
        Ok(providers[0].clone())
    }

    /// Mark a provider as failed and attempt reconnection
    pub async fn report_failure(&self, index: usize) {
        warn!("Reporting failure for RPC endpoint {}", index);
        
        let mut providers = self.providers.write().await;
        
        if index < self.endpoints.len() {
            let config = &self.endpoints[index];
            
            // Attempt reconnection
            match Self::connect(config).await {
                Ok(new_provider) => {
                    info!("Reconnected to RPC endpoint {}", index);
                    if index < providers.len() {
                        providers[index] = Arc::new(new_provider);
                    }
                }
                Err(e) => {
                    warn!("Failed to reconnect to RPC endpoint {}: {}", index, e);
                }
            }
        }
    }

    pub fn endpoint_count(&self) -> usize {
        self.endpoints.len()
    }

    pub fn healthy_provider_count(&self) -> usize {
        // This is a simplified check - in production, track health per provider
        self.endpoints.len()
    }
}
