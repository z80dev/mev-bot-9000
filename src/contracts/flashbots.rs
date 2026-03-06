//! Flashbots integration
//! 
//! Simplified implementation that works with ethers-rs directly.

use anyhow::{anyhow, Result};
use ethers::prelude::*;
use ethers::types::transaction::eip2718::TypedTransaction;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tracing::{info, trace, warn};
use url::Url;

use crate::types::BundleTransaction;

/// Flashbots client for bundle submission
pub struct FlashbotsClient {
    relay_url: Url,
    auth_wallet: LocalWallet,
    http_client: Client,
    chain_id: u64,
}

/// Bundle for submission
#[derive(Debug, Clone, Serialize)]
pub struct Bundle {
    #[serde(rename = "txs")]
    pub transactions: Vec<String>,
    #[serde(rename = "blockNumber")]
    pub block_number: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_timestamp: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_timestamp: Option<u64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub reverting_tx_hashes: Vec<String>,
}

/// Simulation result from Flashbots
#[derive(Debug, Clone, Deserialize)]
pub struct SimulationResponse {
    pub success: bool,
    #[serde(rename = "error", default)]
    pub error_message: Option<String>,
    #[serde(rename = "stateBlock")]
    pub state_block: String,
    #[serde(rename = "gasUsed")]
    pub gas_used: String,
    pub results: Vec<SimulationResult>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SimulationResult {
    #[serde(rename = "gasUsed")]
    pub gas_used: String,
    #[serde(rename = "txHash")]
    pub tx_hash: String,
    pub value: String,
    #[serde(default)]
    pub error: Option<String>,
}

/// Bundle stats from Flashbots
#[derive(Debug, Clone, Deserialize)]
pub struct BundleStats {
    #[serde(rename = "isSimulated")]
    pub is_simulated: bool,
    #[serde(rename = "isSentToMiners")]
    pub is_sent_to_miners: bool,
    #[serde(rename = "isHighPriority")]
    pub is_high_priority: bool,
    #[serde(default)]
    pub simulated_at: Option<String>,
    #[serde(default)]
    pub submitted_at: Option<String>,
    #[serde(default)]
    pub landed_at: Option<String>,
    #[serde(rename = "blockNumber", default)]
    pub block_number: Option<String>,
}

/// Send bundle response
#[derive(Debug, Clone, Deserialize)]
pub struct SendBundleResponse {
    #[serde(rename = "bundleHash")]
    pub bundle_hash: String,
}

impl FlashbotsClient {
    /// Create a new Flashbots client
    pub async fn new(
        relay_url: &str,
        auth_key: &str,
        chain_id: u64,
    ) -> Result<Self> {
        let relay_url = Url::parse(relay_url)?;
        let auth_wallet: LocalWallet = auth_key.parse()?;
        
        let http_client = Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()?;
        
        Ok(Self {
            relay_url,
            auth_wallet,
            http_client,
            chain_id,
        })
    }
    
    /// Create a bundle from signed transactions
    pub fn create_bundle(
        &self,
        signed_txs: Vec<Bytes>,
        target_block: U64,
    ) -> Bundle {
        Bundle {
            transactions: signed_txs.iter()
                .map(|tx| format!("0x{}", hex::encode(&tx.0)))
                .collect(),
            block_number: format!("0x{:x}", target_block),
            min_timestamp: None,
            max_timestamp: None,
            reverting_tx_hashes: vec![],
        }
    }
    
    /// Submit bundle to Flashbots
    pub async fn send_bundle(&self, bundle: &Bundle) -> Result<String> {
        let endpoint = self.relay_url.join("/")?;
        
        // Create JSON-RPC request
        let request = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "eth_sendBundle",
            "params": [bundle]
        });
        
        // Sign the request body
        let body_str = serde_json::to_string(&request)?;
        let signature = self.sign_request(&body_str).await?;
        
        let response = self.http_client
            .post(endpoint)
            .header("Content-Type", "application/json")
            .header("X-Flashbots-Signature", signature)
            .body(body_str)
            .send()
            .await?;
        
        if !response.status().is_success() {
            let error_text = response.text().await?;
            return Err(anyhow!("Bundle submission failed: {}", error_text));
        }
        
        let result: serde_json::Value = response.json().await?;
        
        if let Some(error) = result.get("error") {
            return Err(anyhow!("Flashbots error: {}", error));
        }
        
        let bundle_hash = result["result"]["bundleHash"]
            .as_str()
            .unwrap_or("unknown")
            .to_string();
        
        info!("Bundle submitted: {}", bundle_hash);
        
        Ok(bundle_hash)
    }
    
    /// Simulate a bundle
    pub async fn simulate_bundle(&self, bundle: &Bundle) -> Result<SimulationResponse> {
        let endpoint = self.relay_url.join("/")?;
        
        let request = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "eth_callBundle",
            "params": [bundle]
        });
        
        let body_str = serde_json::to_string(&request)?;
        let signature = self.sign_request(&body_str).await?;
        
        let response = self.http_client
            .post(endpoint)
            .header("Content-Type", "application/json")
            .header("X-Flashbots-Signature", signature)
            .body(body_str)
            .send()
            .await?;
        
        if !response.status().is_success() {
            let error_text = response.text().await?;
            return Err(anyhow!("Simulation failed: {}", error_text));
        }
        
        let result: serde_json::Value = response.json().await?;
        
        if let Some(error) = result.get("error") {
            return Err(anyhow!("Simulation error: {}", error));
        }
        
        let sim_result: SimulationResponse = 
            serde_json::from_value(result["result"].clone())?;
        
        Ok(sim_result)
    }
    
    /// Get bundle stats
    pub async fn get_bundle_stats(&self, bundle_hash: &str) -> Result<BundleStats> {
        let endpoint = self.relay_url.join("/")?;
        
        let request = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "flashbots_getBundleStats",
            "params": [{
                "bundleHash": bundle_hash,
                "blockNumber": "latest"
            }]
        });
        
        let body_str = serde_json::to_string(&request)?;
        let signature = self.sign_request(&body_str).await?;
        
        let response = self.http_client
            .post(endpoint)
            .header("Content-Type", "application/json")
            .header("X-Flashbots-Signature", signature)
            .body(body_str)
            .send()
            .await?;
        
        let result: serde_json::Value = response.json().await?;
        let stats: BundleStats = serde_json::from_value(result["result"].clone())?;
        
        Ok(stats)
    }
    
    /// Sign request with auth wallet
    async fn sign_request(&self, body: &str) -> Result<String> {
        let message = format!("{}", body);
        let signature = self.auth_wallet.sign_message(message.as_bytes()).await?;
        let addr = self.auth_wallet.address();
        Ok(format!("{}:{}", addr, signature))
    }
    
    /// Build and sign a transaction
    pub async fn sign_transaction(
        &self,
        tx: &BundleTransaction,
        nonce: U256,
    ) -> Result<Bytes> {
        let tx_request = Eip1559TransactionRequest {
            to: Some(NameOrAddress::Address(tx.to)),
            data: Some(tx.data.clone()),
            value: Some(tx.value),
            gas: Some(tx.gas_limit),
            max_fee_per_gas: tx.max_fee_per_gas,
            max_priority_fee_per_gas: tx.max_priority_fee_per_gas,
            nonce: Some(nonce),
            chain_id: Some(self.chain_id.into()),
            ..Default::default()
        };
        
        let typed_tx = TypedTransaction::Eip1559(tx_request);
        let signature = self.auth_wallet.sign_transaction(&typed_tx).await?;
        let signed_bytes = typed_tx.rlp_signed(&signature);
        
        Ok(Bytes::from(signed_bytes.0))
    }
}

/// Calculate bundle profit after gas costs
pub fn calculate_net_profit(
    gross_profit: U256,
    gas_used: U256,
    gas_price: U256,
) -> U256 {
    let gas_cost = gas_used * gas_price;
    if gross_profit > gas_cost {
        gross_profit - gas_cost
    } else {
        U256::zero()
    }
}

/// Flashbots relay endpoints
pub mod relays {
    pub const MAINNET: &str = "https://relay.flashbots.net";
    pub const SEPOLIA: &str = "https://relay-sepolia.flashbots.net";
    pub const GOERLI: &str = "https://relay-goerli.flashbots.net";
    
    /// Builder endpoints (direct submission)
    pub const BUILDER0X69: &str = "https://builder0x69.io";
    pub const BEAVERBUILD: &str = "https://rpc.beaverbuild.org";
    pub const TITAN: &str = "https://rpc.titanbuilder.xyz";
    pub const RSYNC: &str = "https://rsync-builder.xyz";
    pub const EDEN: &str = "https://api.edennetwork.io/v1/bundle";
}
