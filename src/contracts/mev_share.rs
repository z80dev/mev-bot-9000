//! MEV-Share integration for partial block building
//! 
//! MEV-Share allows searchers to backrun user transactions
//! by receiving hints about pending transactions.

use anyhow::{anyhow, Result};
use ethers::prelude::*;
use futures::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;
use tokio::sync::mpsc;
use tracing::{debug, error, info, trace, warn};
use url::Url;

/// MEV-Share client for receiving transaction hints and submitting backruns
pub struct MevShareClient {
    endpoint: Url,
    http_client: Client,
    auth_key: Option<String>,
}

/// Transaction hint from MEV-Share
#[derive(Debug, Clone, Deserialize)]
pub struct TransactionHint {
    /// Transaction hash
    pub hash: H256,
    /// To address (may be redacted)
    pub to: Option<Address>,
    /// Function selector (may be redacted)
    pub function_selector: Option<String>,
    /// Logs emitted (may be partial)
    pub logs: Option<Vec<LogHint>>,
    /// Gas used estimate
    pub gas_used: Option<U256>,
    /// Call data (may be partial)
    pub call_data: Option<Bytes>,
    /// Logs bloom
    pub logs_bloom: Option<Bloom>,
}

/// Log hint from transaction simulation
#[derive(Debug, Clone, Deserialize)]
pub struct LogHint {
    pub address: Option<Address>,
    pub topics: Vec<Option<H256>>,
    pub data: Option<Bytes>,
}

/// Bundle for MEV-Share submission
#[derive(Debug, Clone, Serialize)]
pub struct MevShareBundle {
    /// Transactions in the bundle
    pub txs: Vec<Bytes>,
    /// Target block number
    #[serde(rename = "blockTarget")]
    pub block_target: U64,
    /// Min timestamp
    #[serde(rename = "minTimestamp", skip_serializing_if = "Option::is_none")]
    pub min_timestamp: Option<u64>,
    /// Max timestamp
    #[serde(rename = "maxTimestamp", skip_serializing_if = "Option::is_none")]
    pub max_timestamp: Option<u64>,
    /// Whether bundles with error should be skipped
    #[serde(rename = "skippingRevertPenalties")]
    pub skipping_revert_penalties: bool,
}

/// Inclusion hint for partial block
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InclusionHint {
    /// Block number to target
    #[serde(rename = "blockNumber")]
    pub block_number: U64,
    /// Max block number
    #[serde(rename = "maxBlockNumber", skip_serializing_if = "Option::is_none")]
    pub max_block_number: Option<U64>,
}

/// Backrun response
#[derive(Debug, Clone, Deserialize)]
pub struct BackrunResponse {
    /// Bundle hash
    #[serde(rename = "bundleHash")]
    pub bundle_hash: H256,
}

/// Stream of transaction hints
pub type HintStream = mpsc::Receiver<TransactionHint>;

impl MevShareClient {
    /// Create a new MEV-Share client
    pub fn new(endpoint: &str, auth_key: Option<String>) -> Result<Self> {
        let endpoint = Url::parse(endpoint)?;
        
        let http_client = Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()?;
        
        Ok(Self {
            endpoint,
            http_client,
            auth_key,
        })
    }
    
    /// Create client with default Flashbots MEV-Share endpoint
    pub fn flashbots() -> Result<Self> {
        Self::new("https://mev-share.flashbots.net", None)
    }
    
    /// Stream transaction hints from MEV-Share
    pub async fn stream_hints(&self) -> Result<HintStream> {
        let (tx, rx) = mpsc::channel::<TransactionHint>(1000);
        
        let endpoint = self.endpoint.clone();
        
        tokio::spawn(async move {
            loop {
                match Self::connect_event_stream(&endpoint, tx.clone()).await {
                    Ok(_) => {
                        warn!("MEV-Share stream ended, reconnecting...");
                    }
                    Err(e) => {
                        error!("MEV-Share stream error: {}, reconnecting in 5s...", e);
                        tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
                    }
                }
            }
        });
        
        Ok(rx)
    }
    
    async fn connect_event_stream(
        endpoint: &Url,
        sender: mpsc::Sender<TransactionHint>,
    ) -> Result<()> {
        let events_url = endpoint.join("/api/v1/transactions")?;
        
        let client = reqwest::Client::new();
        let response = client
            .get(events_url)
            .header("Accept", "text/event-stream")
            .send()
            .await?;
        
        let mut stream = response.bytes_stream();
        let mut buffer = String::new();
        
        while let Some(chunk) = stream.next().await {
            match chunk {
                Ok(bytes) => {
                    buffer.push_str(&String::from_utf8_lossy(&bytes));
                    
                    // Process SSE events
                    while let Some(pos) = buffer.find("\n\n") {
                        let event = buffer[..pos].to_string();
                        buffer = buffer[pos + 2..].to_string();
                        
                        if let Some(hint) = Self::parse_sse_event(&event) {
                            if sender.send(hint).await.is_err() {
                                return Ok(());
                            }
                        }
                    }
                }
                Err(e) => {
                    return Err(anyhow!("Stream error: {}", e));
                }
            }
        }
        
        Ok(())
    }
    
    fn parse_sse_event(event: &str) -> Option<TransactionHint> {
        let mut data = None;
        
        for line in event.lines() {
            if line.starts_with("data: ") {
                data = Some(&line[6..]);
            }
        }
        
        if let Some(json_str) = data {
            match serde_json::from_str::<TransactionHint>(json_str) {
                Ok(hint) => {
                    trace!("Received transaction hint: {:?}", hint.hash);
                    Some(hint)
                }
                Err(e) => {
                    trace!("Failed to parse hint: {}", e);
                    None
                }
            }
        } else {
            None
        }
    }
    
    /// Submit backrun bundle to MEV-Share
    pub async fn submit_bundle(&self, bundle: &MevShareBundle) -> Result<BackrunResponse> {
        let endpoint = self.endpoint.join("/api/v1/bundle")?;
        
        let mut request = self.http_client.post(endpoint);
        
        if let Some(auth) = &self.auth_key {
            request = request.header("X-Flashbots-Signature", auth);
        }
        
        let response = request
            .json(bundle)
            .send()
            .await?;
        
        if !response.status().is_success() {
            let error_text = response.text().await?;
            return Err(anyhow!("Bundle submission failed: {}", error_text));
        }
        
        let result: BackrunResponse = response.json().await?;
        
        info!("MEV-Share bundle submitted: {:?}", result.bundle_hash);
        
        Ok(result)
    }
    
    /// Submit bundle with retry
    pub async fn submit_bundle_with_retry(
        &self,
        bundle: &MevShareBundle,
        max_retries: u32,
    ) -> Result<BackrunResponse> {
        let mut last_error = None;
        
        for attempt in 0..max_retries {
            match self.submit_bundle(bundle).await {
                Ok(response) => return Ok(response),
                Err(e) => {
                    warn!("Bundle submission attempt {} failed: {}", attempt + 1, e);
                    last_error = Some(e);
                    
                    if attempt < max_retries - 1 {
                        tokio::time::sleep(tokio::time::Duration::from_millis(100 * (attempt + 1) as u64)).await;
                    }
                }
            }
        }
        
        Err(last_error.unwrap_or_else(|| anyhow!("Max retries exceeded")))
    }
    
    /// Build backrun bundle for a target transaction
    pub fn build_backrun_bundle(
        &self,
        target_tx: &TransactionHint,
        backrun_txs: Vec<Bytes>,
        target_block: U64,
    ) -> MevShareBundle {
        MevShareBundle {
            txs: backrun_txs,
            block_target: target_block,
            min_timestamp: None,
            max_timestamp: None,
            skipping_revert_penalties: false,
        }
    }
    
    /// Query transaction info by hash
    pub async fn get_transaction_info(&self, tx_hash: H256) -> Result<TransactionHint> {
        let endpoint = self.endpoint.join(&format!("/api/v1/transaction/{:?}", tx_hash))?;
        
        let response = self.http_client
            .get(endpoint)
            .send()
            .await?;
        
        if !response.status().is_success() {
            return Err(anyhow!("Failed to get transaction info"));
        }
        
        let hint: TransactionHint = response.json().await?;
        Ok(hint)
    }
}

/// MEV-Share hint preferences
#[derive(Debug, Clone)]
pub struct HintPreferences {
    /// Share calldata
    pub calldata: bool,
    /// Share contract address
    pub contract_address: bool,
    /// Share function selector
    pub function_selector: bool,
    /// Share logs
    pub logs: bool,
    /// Share hash
    pub hash: bool,
}

impl Default for HintPreferences {
    fn default() -> Self {
        Self {
            calldata: false,
            contract_address: true,
            function_selector: true,
            logs: true,
            hash: true,
        }
    }
}

/// Builder for backrun transactions
pub struct BackrunBuilder {
    transactions: Vec<Bytes>,
}

impl BackrunBuilder {
    pub fn new() -> Self {
        Self {
            transactions: Vec::new(),
        }
    }
    
    /// Add a transaction to the backrun
    pub fn add_transaction(mut self, tx: Bytes) -> Self {
        self.transactions.push(tx);
        self
    }
    
    /// Add multiple transactions
    pub fn add_transactions(mut self, txs: Vec<Bytes>) -> Self {
        self.transactions.extend(txs);
        self
    }
    
    /// Build the backrun bundle
    pub fn build(self, target_block: U64) -> MevShareBundle {
        MevShareBundle {
            txs: self.transactions,
            block_target: target_block,
            min_timestamp: None,
            max_timestamp: None,
            skipping_revert_penalties: false,
        }
    }
}

impl Default for BackrunBuilder {
    fn default() -> Self {
        Self::new()
    }
}
