//! Path Finder for Multi-Hop Arbitrage
//! 
//! Finds optimal arbitrage paths through multiple DEX hops using
//! graph-based routing algorithms.

use anyhow::Result;
use ethers::prelude::*;
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::cmp::Ordering;

use crate::types::*;

/// Graph-based path finder for arbitrage routing
pub struct PathFinder {
    /// Graph nodes (tokens)
    nodes: HashMap<Address, TokenNode>,
    /// Graph edges (pools)
    edges: HashMap<(Address, Address), Vec<PoolEdge>>,
    /// Maximum path length
    max_hops: usize,
}

#[derive(Debug, Clone)]
struct TokenNode {
    address: Address,
    symbol: String,
    decimals: u8,
}

#[derive(Debug, Clone)]
struct PoolEdge {
    pool: Address,
    dex: String,
    token_in: Address,
    token_out: Address,
    fee_bps: u32,
    reserve_in: U256,
    reserve_out: U256,
}

/// Complete swap path for arbitrage
#[derive(Debug, Clone)]
pub struct SwapPath {
    pub hops: Vec<PathHop>,
    pub input_token: Address,
    pub output_token: Address,
    pub input_amount: U256,
    pub expected_output: U256,
    pub total_fee_bps: u32,
    pub price_impact: f64,
}

#[derive(Debug, Clone)]
pub struct PathHop {
    pub pool: Address,
    pub dex: String,
    pub token_in: Address,
    pub token_out: Address,
    pub fee_bps: u32,
}

/// Path finding result
#[derive(Debug, Clone)]
pub struct PathResult {
    pub paths: Vec<SwapPath>,
    pub best_profit: U256,
    pub best_path_index: Option<usize>,
}

/// Priority queue entry for Dijkstra's algorithm
#[derive(Debug, Clone)]
struct PathEntry {
    /// Current token
    token: Address,
    /// Cumulative amount out
    amount_out: U256,
    /// Path taken
    path: Vec<PathHop>,
    /// Number of hops
    hops: usize,
}

impl Ord for PathEntry {
    fn cmp(&self, other: &Self) -> Ordering {
        // Higher amount out = higher priority
        other.amount_out.cmp(&self.amount_out)
    }
}

impl PartialOrd for PathEntry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for PathEntry {
    fn eq(&self, other: &Self) -> bool {
        self.amount_out == other.amount_out
    }
}

impl Eq for PathEntry {}

impl PathFinder {
    /// Create new path finder
    pub fn new(max_hops: usize) -> Self {
        Self {
            nodes: HashMap::new(),
            edges: HashMap::new(),
            max_hops,
        }
    }
    
    /// Add a token node to the graph
    pub fn add_token(&mut self, address: Address, symbol: &str, decimals: u8) {
        self.nodes.insert(address, TokenNode {
            address,
            symbol: symbol.to_string(),
            decimals,
        });
    }
    
    /// Add a pool edge to the graph
    pub fn add_pool(
        &mut self,
        pool: Address,
        dex: &str,
        token_a: Address,
        token_b: Address,
        fee_bps: u32,
        reserve_a: U256,
        reserve_b: U256,
    ) {
        // Add edge in both directions
        let edge_a_to_b = PoolEdge {
            pool,
            dex: dex.to_string(),
            token_in: token_a,
            token_out: token_b,
            fee_bps,
            reserve_in: reserve_a,
            reserve_out: reserve_b,
        };
        
        let edge_b_to_a = PoolEdge {
            pool,
            dex: dex.to_string(),
            token_in: token_b,
            token_out: token_a,
            fee_bps,
            reserve_in: reserve_b,
            reserve_out: reserve_a,
        };
        
        self.edges
            .entry((token_a, token_b))
            .or_default()
            .push(edge_a_to_b);
        
        self.edges
            .entry((token_b, token_a))
            .or_default()
            .push(edge_b_to_a);
    }
    
    /// Find best arbitrage paths from start token back to itself
    pub fn find_arbitrage_paths(
        &self,
        start_token: Address,
        amount_in: U256,
        max_results: usize,
    ) -> Result<PathResult> {
        let mut paths = Vec::new();
        let mut visited = HashSet::new();
        
        // Use DFS to find all cycles starting and ending at start_token
        self.dfs_find_cycles(
            start_token,
            start_token,
            amount_in,
            Vec::new(),
            &mut visited,
            &mut paths,
            max_results,
        )?;
        
        // Sort by profit
        paths.sort_by(|a, b| b.expected_output.cmp(&a.expected_output));
        
        let best_profit = paths.first()
            .map(|p| if p.expected_output > p.input_amount {
                p.expected_output - p.input_amount
            } else {
                U256::zero()
            })
            .unwrap_or_default();
        
        let best_path_index = if !paths.is_empty() && best_profit > U256::zero() {
            Some(0)
        } else {
            None
        };
        
        Ok(PathResult {
            paths,
            best_profit,
            best_path_index,
        })
    }
    
    fn dfs_find_cycles(
        &self,
        current: Address,
        target: Address,
        amount: U256,
        path: Vec<PathHop>,
        visited: &mut HashSet<(Address, Address)>,
        results: &mut Vec<SwapPath>,
        max_results: usize,
    ) -> Result<()> {
        if results.len() >= max_results {
            return Ok(());
        }
        
        if path.len() >= self.max_hops {
            return Ok(());
        }
        
        // If we've made at least 2 hops and returned to target, we found a cycle
        if path.len() >= 2 && current == target {
            if let Some(swap_path) = self.build_swap_path(&path, amount)? {
                results.push(swap_path);
            }
            return Ok(());
        }
        
        // Explore all possible next hops
        for ((from, to), edges) in &self.edges {
            if *from != current {
                continue;
            }
            
            // Avoid revisiting edges
            let edge_key = (*from, *to);
            if visited.contains(&edge_key) {
                continue;
            }
            
            for edge in edges {
                // Calculate output amount
                let amount_out = self.simulate_swap(amount, edge)?;
                
                if amount_out == U256::zero() {
                    continue;
                }
                
                let hop = PathHop {
                    pool: edge.pool,
                    dex: edge.dex.clone(),
                    token_in: edge.token_in,
                    token_out: edge.token_out,
                    fee_bps: edge.fee_bps,
                };
                
                let mut new_path = path.clone();
                new_path.push(hop);
                
                visited.insert(edge_key);
                
                self.dfs_find_cycles(
                    *to,
                    target,
                    amount_out,
                    new_path,
                    visited,
                    results,
                    max_results,
                )?;
                
                visited.remove(&edge_key);
            }
        }
        
        Ok(())
    }
    
    /// Find best path between two tokens using Dijkstra's algorithm
    pub fn find_best_path(
        &self,
        token_in: Address,
        token_out: Address,
        amount_in: U256,
    ) -> Result<Option<SwapPath>> {
        let mut best_amounts: HashMap<Address, U256> = HashMap::new();
        let mut best_paths: HashMap<Address, Vec<PathHop>> = HashMap::new();
        let mut visited = HashSet::new();
        
        let mut heap = BinaryHeap::new();
        heap.push(PathEntry {
            token: token_in,
            amount_out: amount_in,
            path: Vec::new(),
            hops: 0,
        });
        
        best_amounts.insert(token_in, amount_in);
        best_paths.insert(token_in, Vec::new());
        
        while let Some(entry) = heap.pop() {
            if visited.contains(&entry.token) {
                continue;
            }
            visited.insert(entry.token);
            
            if entry.token == token_out {
                // Found best path
                return self.build_swap_path(&entry.path, amount_in);
            }
            
            if entry.hops >= self.max_hops {
                continue;
            }
            
            // Explore neighbors
            for ((from, to), edges) in &self.edges {
                if *from != entry.token {
                    continue;
                }
                
                for edge in edges {
                    let new_amount = self.simulate_swap(entry.amount_out, edge)?;
                    
                    if new_amount == U256::zero() {
                        continue;
                    }
                    
                    let current_best = best_amounts.get(to).copied().unwrap_or_default();
                    
                    if new_amount > current_best {
                        best_amounts.insert(*to, new_amount);
                        
                        let hop = PathHop {
                            pool: edge.pool,
                            dex: edge.dex.clone(),
                            token_in: edge.token_in,
                            token_out: edge.token_out,
                            fee_bps: edge.fee_bps,
                        };
                        
                        let mut new_path = entry.path.clone();
                        new_path.push(hop);
                        best_paths.insert(*to, new_path.clone());
                        
                        heap.push(PathEntry {
                            token: *to,
                            amount_out: new_amount,
                            path: new_path,
                            hops: entry.hops + 1,
                        });
                    }
                }
            }
        }
        
        // Check if we found a path
        if let Some(path) = best_paths.get(&token_out) {
            if let Some(amount) = best_amounts.get(&token_out) {
                return self.build_swap_path(path, amount_in);
            }
        }
        
        Ok(None)
    }
    
    /// Simulate a swap through an edge
    fn simulate_swap(&self, amount_in: U256, edge: &PoolEdge) -> Result<U256> {
        // Constant product formula: x * y = k
        // amount_out = (amount_in * fee * reserve_out) / (reserve_in * 10000 + amount_in * fee)
        
        let fee_factor = U256::from(10_000 - edge.fee_bps);
        let amount_in_with_fee = amount_in * fee_factor;
        
        let numerator = amount_in_with_fee * edge.reserve_out;
        let denominator = edge.reserve_in * U256::from(10_000) + amount_in_with_fee;
        
        if denominator.is_zero() {
            return Ok(U256::zero());
        }
        
        Ok(numerator / denominator)
    }
    
    /// Build a complete SwapPath from hops
    fn build_swap_path(&self, hops: &[PathHop], input_amount: U256) -> Result<Option<SwapPath>> {
        if hops.is_empty() {
            return Ok(None);
        }
        
        let input_token = hops[0].token_in;
        let output_token = hops[hops.len() - 1].token_out;
        
        // Calculate total fee
        let total_fee_bps = hops.iter().map(|h| h.fee_bps).sum();
        
        // Calculate expected output by simulating each hop
        let mut current_amount = input_amount;
        for hop in hops {
            if let Some(edges) = self.edges.get(&(hop.token_in, hop.token_out)) {
                if let Some(edge) = edges.iter().find(|e| e.pool == hop.pool) {
                    current_amount = self.simulate_swap(current_amount, edge)?;
                    if current_amount == U256::zero() {
                        return Ok(None);
                    }
                }
            }
        }
        
        let expected_output = current_amount;
        
        // Calculate price impact
        let price_impact = if expected_output > input_amount {
            let profit = expected_output - input_amount;
            (profit.as_u128() as f64 / input_amount.as_u128() as f64) * 100.0
        } else {
            0.0
        };
        
        Ok(Some(SwapPath {
            hops: hops.to_vec(),
            input_token,
            output_token,
            input_amount,
            expected_output,
            total_fee_bps,
            price_impact,
        }))
    }
    
    /// Calculate profit for a path
    pub fn calculate_profit(&self, path: &SwapPath, gas_cost: U256) -> U256 {
        if path.expected_output > path.input_amount {
            let gross_profit = path.expected_output - path.input_amount;
            if gross_profit > gas_cost {
                gross_profit - gas_cost
            } else {
                U256::zero()
            }
        } else {
            U256::zero()
        }
    }
    
    /// Get all direct pools for a token pair
    pub fn get_direct_pools(&self, token_a: Address, token_b: Address) -> Vec<PathHop> {
        self.edges
            .get(&(token_a, token_b))
            .map(|edges| {
                edges.iter().map(|e| PathHop {
                    pool: e.pool,
                    dex: e.dex.clone(),
                    token_in: e.token_in,
                    token_out: e.token_out,
                    fee_bps: e.fee_bps,
                }).collect()
            })
            .unwrap_or_default()
    }
    
    /// Update pool reserves
    pub fn update_reserves(
        &mut self,
        pool: Address,
        reserve0: U256,
        reserve1: U256,
    ) {
        for edges in self.edges.values_mut() {
            for edge in edges.iter_mut() {
                if edge.pool == pool {
                    if edge.reserve_in == edge.reserve_in {
                        edge.reserve_in = reserve0;
                        edge.reserve_out = reserve1;
                    } else {
                        edge.reserve_in = reserve1;
                        edge.reserve_out = reserve0;
                    }
                }
            }
        }
    }
}

/// Path comparison for sorting
pub fn compare_paths(a: &SwapPath, b: &SwapPath) -> Ordering {
    // Compare by expected output
    b.expected_output.cmp(&a.expected_output)
}
