use std::fs;

use serde::{Deserialize, Serialize};

use crate::error::AppError;

#[derive(Clone, Debug, Serialize)]
pub enum Chain {
    Solana,
    Ethereum,
    Bitcoin,
    OffChain,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub enum Category {
    Crypto,
    Stablecoin,
    Fiat,
}

#[derive(Clone, Debug, Serialize)]
pub struct Token {
    pub symbol: String,
    pub chain: Chain,
    pub category: Category,
    pub deployed: bool,
    pub amount: f64,
    pub price_usd: Option<f64>,
}

impl Token {
    pub fn value_usd(&self) -> f64 {
        match self.price_usd {
            Some(price) => self.amount * price,
            None => 0.0,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Price {
    pub usd: f64
}

#[derive(Debug, Deserialize)]
pub struct ChainStats {
    pub funded_txo_sum: u64,
    pub spent_txo_sum: u64,
}

#[derive(Debug, Deserialize)]
pub struct MempoolAddress {
    pub chain_stats: ChainStats,
}

#[derive(Debug, Deserialize)]
pub struct SolJRPCResponseResult {
    pub value: u64,
}

#[derive(Debug, Deserialize)]
pub struct SolJRPCResponse {
    pub result: SolJRPCResponseResult,
}

#[derive(Debug, Deserialize)]
pub struct EthJRPCResponse {
    pub result: String,
}

impl EthJRPCResponse {
    pub fn raw_u128(&self) -> Result<u128, std::num::ParseIntError> {
        u128::from_str_radix(&self.result[2..], 16)
    }

    pub fn eth(&self) -> Result<f64, std::num::ParseIntError> {
        Ok(self.raw_u128()? as f64 / 1e18)
    }
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Snapshot {
    id: i64,
    ts: String,
    total_usd: f64,
}

#[derive(Serialize)]
pub struct AllocationResponse {
    pub by_chain: Vec<AllocationGroup>,
    pub by_category: Vec<AllocationGroup>,
    pub by_deployment: Vec<AllocationGroup>,
}

#[derive(Serialize)]
pub struct AllocationGroup {
    pub name: String,
    pub value_usd: f64,
    pub pct: f64,
}

#[derive(Deserialize)]
pub struct PortfolioQuery {
    pub min_usd: Option<f64>,
}

#[derive(Clone, Deserialize)]
pub struct ProjectionEntry { 
    pub symbol: String, 
    pub annual_apy: f64, 
    pub monthly_contribution: f64,
}

#[derive(Clone, Deserialize)]
pub struct ProjectionConfig { pub positions: Vec<ProjectionEntry> }

impl ProjectionConfig {
    pub fn from_path(path: &str) -> Result<Self, AppError> {
        let text = fs::read_to_string(path)?;
        Ok(toml::from_str(&text)?)
    }
}

#[derive(Serialize)]
pub struct MonthlyPoint {
    pub month: u32,
    pub total_usd: f64,
}

#[derive(Deserialize)]
pub struct ProjectionQuery {
    pub years: Option<u32>
}

pub fn total_usd(tokens: &[Token]) -> f64 {
    tokens.iter().map(|t| t.value_usd()).sum()
}

#[cfg(test)]
mod tests {
use super::*;

    #[test]
    fn value_usd_multiplies_amount_by_price() {
        let t = Token { symbol: "BTC".into(), category: Category::Crypto, deployed: false, chain: Chain::Bitcoin, amount: 2.0, price_usd: Some(100.0) };
        assert_eq!(t.value_usd(), 200.0)
    }

    #[test]
    fn value_usd_is_zero_when_price_missing() {
        let t = Token { symbol: "BTC".into(), category: Category::Crypto, deployed: false, chain: Chain::Bitcoin, amount: 2.0, price_usd: None };
        assert_eq!(t.value_usd(), 0.0);
    }

    #[test]
    fn total_sums_values_and_ignores_missing_price() {
        let tokens = vec![
            Token { symbol: "A".into(), category: Category::Crypto, deployed: false, chain: Chain::Bitcoin, amount: 2.0, price_usd: Some(100.0) },
            Token { symbol: "B".into(), category: Category::Crypto, deployed: false, chain: Chain::Solana, amount: 5.0, price_usd: None},
            Token { symbol: "C".into(), category: Category::Crypto, deployed: false, chain: Chain::Ethereum, amount: 1.0, price_usd: Some(50.0) },
        ];
        assert_eq!(total_usd(&tokens), 250.0);
    }

    #[test]
    fn test_parse_hex_balance() {
        let resp = EthJRPCResponse { result: "0x0de0b6b3a7640000".to_string() };
        assert_eq!(resp.raw_u128(), Ok(1_000_000_000_000_000_000u128));
    }

    #[test]
    fn test_convert() -> Result<(), Box<dyn std::error::Error>> {
         let resp = EthJRPCResponse { result: "0x0de0b6b3a7640000".to_string() };
         assert!((resp.eth()? - 1.0).abs() < 1e-10);

         Ok(())
    }
}