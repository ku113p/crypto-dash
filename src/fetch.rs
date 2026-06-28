use crate::{config::Config, models::*, error::AppError};

use std::collections::HashMap;

use async_trait::async_trait;

#[async_trait]
trait BalanceSource: Send + Sync {
    async fn fetch (
        &self,
        client: &reqwest::Client,
        prices: &HashMap<String, Price>,
    ) -> Result<Token, AppError>;
}

struct BitcoinSource { address: String }
struct SolanaSource { address: String }

struct EthereumSource { addresses: Vec<String>, infura_key: String }

#[async_trait]
impl BalanceSource for BitcoinSource {
    async fn fetch(&self, client: &reqwest::Client, prices: &HashMap<String, Price>) -> Result<Token, AppError> {
        let url = format!("https://mempool.space/api/address/{}", self.address);
        let body = client.get(url).send().await?.text().await?;
        let info: MempoolAddress = serde_json::from_str(&body)?;
        let sats = info.chain_stats.funded_txo_sum - info.chain_stats.spent_txo_sum;
        let amount = sats as f64 / 100_000_000.0;
        let price = prices.get("bitcoin").ok_or(AppError::MissingPrice("bitcoin".into()))?.usd;
        Ok(Token { symbol: String::from("BTC"), chain: Chain::Bitcoin, amount: amount, price_usd: Some(price)})
    }
}

#[async_trait]
impl BalanceSource for SolanaSource {
    async fn fetch(&self, client: &reqwest::Client, prices: &HashMap<String, Price>) -> Result<Token, AppError> {
        let url = "https://api.mainnet-beta.solana.com";
        let body = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "getBalance",
            "params": [&self.address]
        });
        let body = client.post(url).json(&body).send().await?.text().await?;
        let info: SolJRPCResponse = serde_json::from_str(&body)?;
        let lamports = info.result.value;
        let sol = lamports as f64 / 1_000_000_000.0;
        let price = prices.get("solana").ok_or(AppError::MissingPrice("solana".into()))?.usd;
        Ok(Token { symbol: String::from("SOL"), chain: Chain::Solana, amount: sol, price_usd: Some(price)})
    }
}

#[async_trait]
impl BalanceSource for EthereumSource {
    async fn fetch(&self, client: &reqwest::Client, prices: &HashMap<String, Price>) -> Result<Token, AppError> {
        let urls = vec![
            ("ETH", format!("https://mainnet.infura.io/v3/{}", self.infura_key)),
            ("ARB", format!("https://arbitrum-mainnet.infura.io/v3/{}", self.infura_key)),
        ];
        let mut total_eth: f64 = 0.0;
        for address in &self.addresses {
            for (_, url) in &urls {
                let body = serde_json::json!({
                    "jsonrpc": "2.0",
                    "id": 1,
                    "method": "eth_getBalance",
                    "params": [address, "latest"]
                });
                let body = client.post(url).json(&body).send().await?.text().await?;
                let info: EthJRPCResponse = serde_json::from_str(&body)?;
                let eth = info.eth()?;
                total_eth += eth;
            }
        }

        let price = prices.get("ethereum").ok_or(AppError::MissingPrice("ethereum".into()))?.usd;

        Ok(Token { symbol: String::from("ETH"), chain: Chain::Ethereum, amount: total_eth, price_usd: Some(price)})
    }
}

pub async fn build_portfolio(client: &reqwest::Client, config: &Config) -> Result<Vec<Token>, AppError> {
    let url = "https://api.coingecko.com/api/v3/simple/price?ids=bitcoin,ethereum,solana&vs_currencies=usd";
    let body = client.get(url).send().await?.text().await?;
    let prices: HashMap<String, Price> = serde_json::from_str(&body)?;

   let sources: Vec<Box<dyn BalanceSource>> = vec![
        Box::new(BitcoinSource { address: config.btc_address.clone() }),
        Box::new(EthereumSource { addresses: config.eth_addresses.clone(), infura_key: config.infura_key.clone() }),
        Box::new(SolanaSource { address: config.sol_address.clone() }),
    ];
    let mut portfolio = Vec::new();
    for src in &sources {
        portfolio.push(src.fetch(client, &prices).await?);
    }

    Ok(portfolio)
}