use crate::{config::Config, models::*, error::AppError};

use std::{collections::HashMap, fs};

use async_trait::async_trait;
use reqwest::Client;
use serde::Deserialize;

#[async_trait]
pub trait BalanceSource: Send + Sync {
    async fn fetch (
        &self,
        client: &reqwest::Client,
        prices: &HashMap<String, Price>,
    ) -> Result<Vec<Token>, AppError>;

    fn price_ids(&self) -> Vec<String> {
        Vec::new()
    }
}

struct BitcoinSource { address: String }
struct SolanaSource { address: String }

struct EthereumSource { addresses: Vec<String>, infura_key: String }

struct Erc20Source {
    rpc_url: String,
    contract: String,
    holder: String,
    decimals: u32,
    symbol: String,
    chain: Chain,
    coingecko_id: String,
    category: Category,
    deployed: bool,
}

struct Erc4626Source {
    rpc_url: String,
    vault: String,
    holder: String,
    decimals: u32,
    symbol: String,
    chain: Chain,
    coingecko_id: String,
}

#[derive(Deserialize)]
struct SolTokensResp {
    result: SolTokensResult,
}

#[derive(Deserialize)]
struct SolTokensResult {
    value: Vec<SolTokensValue>,
}

#[derive(Deserialize)]
struct SolTokensValue {
    account: SolTokensAccount,
}

#[derive(Deserialize)]
struct SolTokensAccount {
    data: SolTokensAccountData,
}

#[derive(Deserialize)]
struct SolTokensAccountData {
    parsed: SolTokensAccountDataParsed,
}

#[derive(Deserialize)]
struct SolTokensAccountDataParsed {
    info: SolTokensAccountInfo,
}

#[derive(Deserialize)]
struct SolTokensAccountInfo {
    mint: String,
    #[serde[rename="tokenAmount"]]
    token_amount: SolTokensAmount,
}

#[derive(Deserialize)]
struct SolTokensAmount {
    #[serde[rename="uiAmount"]]
    ui_amount: f64
}

struct SolanaTokenSource {
    owner: String,
    chain: Chain,
    mints: HashMap<String, MintInfo>
}

struct MintInfo {
    symbol: String,
    coingecko_id: String,
}

struct ManualSource {
    holdings: Vec<Holding>,
}

#[derive(Deserialize)]
struct HoldingsFile {
    holdings: Vec<Holding>,
}

impl ManualSource {
    fn from_path(path: String) -> Result<Self, AppError> {
        let raw = fs::read_to_string(&path)?;
        Ok(ManualSource { holdings: toml::from_str::<HoldingsFile>(&raw)?.holdings })
    }
}

#[derive(Deserialize)]
struct Holding {
    label: String,
    category: Option<Category>,
    deployed: Option<bool>,
    amount: f64,
    coingecko_id: Option<String>,
    price_usd: Option<f64>,
}

#[async_trait]
impl BalanceSource for BitcoinSource {
    async fn fetch(&self, client: &reqwest::Client, prices: &HashMap<String, Price>) -> Result<Vec<Token>, AppError> {
        let url = format!("https://mempool.space/api/address/{}", self.address);
        let body = client.get(url).send().await?.text().await?;
        let info: MempoolAddress = serde_json::from_str(&body)?;
        let sats = info.chain_stats.funded_txo_sum - info.chain_stats.spent_txo_sum;
        let amount = sats as f64 / 100_000_000.0;
        let price = prices.get("bitcoin").ok_or(AppError::MissingPrice("bitcoin".into()))?.usd;
        Ok(vec![Token { symbol: String::from("BTC"), category: Category::Crypto, deployed: false, chain: Chain::Bitcoin, amount: amount, price_usd: Some(price)}])
    }

    fn price_ids(&self) -> Vec<String> {
        vec!["bitcoin".to_string()]
    }
}

#[async_trait]
impl BalanceSource for SolanaSource {
    async fn fetch(&self, client: &reqwest::Client, prices: &HashMap<String, Price>) -> Result<Vec<Token>, AppError> {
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
        Ok(vec![Token { symbol: String::from("SOL"), category: Category::Crypto, deployed: false, chain: Chain::Solana, amount: sol, price_usd: Some(price)}])
    }

    fn price_ids(&self) -> Vec<String> {
        vec!["solana".to_string()]
    }
}

#[async_trait]
impl BalanceSource for EthereumSource {
    async fn fetch(&self, client: &reqwest::Client, prices: &HashMap<String, Price>) -> Result<Vec<Token>, AppError> {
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

        Ok(vec![Token { symbol: String::from("ETH"), category: Category::Crypto, deployed: false, chain: Chain::Ethereum, amount: total_eth, price_usd: Some(price)}])
    }

    fn price_ids(&self) -> Vec<String> {
        vec!["ethereum".to_string()]
    }
}

#[async_trait]
impl BalanceSource for Erc20Source {
    async fn fetch(&self, client: &reqwest::Client, prices: &HashMap<String, Price>) -> Result<Vec<Token>, AppError> {
        let holder = self.holder.trim_start_matches("0x");
        let arg = format!("{holder:0>64}");
        let data = format!("0x70a08231{arg}");
        let body = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "eth_call",
            "params": [{"to": self.contract, "data": data}, "latest"]
        });
        let body = client.post(&self.rpc_url).json(&body).send().await?.text().await?;
        let info: EthJRPCResponse = serde_json::from_str(&body)?;
        let amount = info.raw_u128()? as f64 / 10u128.pow(self.decimals) as f64;
        let price_usd = prices.get(&self.coingecko_id).map(|p| p.usd);
        Ok(vec![Token { symbol: self.symbol.clone(), category: self.category.clone(), deployed: self.deployed, chain: self.chain.clone(), amount, price_usd}])
    }

    fn price_ids(&self) -> Vec<String> {
        vec![self.coingecko_id.clone()]
    }
}

#[async_trait]
impl BalanceSource for Erc4626Source {
    async fn fetch(&self, client: &reqwest::Client, prices: &HashMap<String, Price>) -> Result<Vec<Token>, AppError> {
        let body_builder = |d: String| serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "eth_call",
            "params": [{"to": self.vault, "data": d}, "latest"]
        });
        
        let holder = self.holder.trim_start_matches("0x");
        let arg = format!("{holder:0>64}");
        let data = format!("0x70a08231{arg}");
        let body = body_builder(data);
        let body = client.post(&self.rpc_url).json(&body).send().await?.text().await?;
        let info: EthJRPCResponse = serde_json::from_str(&body)?;

        let data = format!("0x07a2d13a{}", info.result.trim_start_matches("0x"));
        let body = body_builder(data);
        let body = client.post(&self.rpc_url).json(&body).send().await?.text().await?;
        let info: EthJRPCResponse = serde_json::from_str(&body)?;
        let amount = info.raw_u128()? as f64 / 10u128.pow(self.decimals) as f64;
        let price_usd = prices.get(&self.coingecko_id).map(|p| p.usd);

        Ok(vec![Token { symbol: self.symbol.clone(), category: Category::Stablecoin, deployed: true, chain: self.chain.clone(), amount, price_usd }])
    }

    fn price_ids(&self) -> Vec<String> {
        vec![self.coingecko_id.clone()]
    }
}

#[async_trait]
impl BalanceSource for SolanaTokenSource {
    async fn fetch(&self, client: &reqwest::Client, prices: &HashMap<String, Price>) -> Result<Vec<Token>, AppError> {
        let url = "https://api.mainnet-beta.solana.com";
        let body = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "getTokenAccountsByOwner",
            "params": [
                self.owner,
                {"programId":"TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA"},
                {"encoding":"jsonParsed"}
            ]
        });
        let body = client.post(url).json(&body).send().await?.text().await?;
        let info: SolTokensResp = serde_json::from_str(&body)?;
        let tokens = info.result.value
            .iter()
            .map(|v| {
                let info = &v.account.data.parsed.info;
                self.mints.get(&info.mint)
                .map(|m| {
                    let price_usd = prices.get(&m.coingecko_id).map(|p| p.usd);
                    Token {
                        symbol: m.symbol.clone(),
                        category: Category::Crypto,
                        deployed: true,
                        chain: self.chain.clone(),
                        amount: info.token_amount.ui_amount,
                        price_usd
                    }
                })
            })
            .flatten()
            .collect();

        Ok(tokens)
    }

    fn price_ids(&self) -> Vec<String> {
        self.mints.iter().map(|(_, m)| m.coingecko_id.clone()).collect()
    }
}

#[async_trait]
impl BalanceSource for ManualSource {
    async fn fetch(&self, _: &reqwest::Client, prices: &HashMap<String, Price>) -> Result<Vec<Token>, AppError> {
        Ok(self.holdings
            .iter()
            .map(|h| {
                let price_usd = h.coingecko_id.clone()
                    .map_or(h.price_usd, |c| prices
                            .get(&c)
                            .map(|p| p.usd));
                Token { 
                    symbol: h.label.clone(),
                    chain: Chain::OffChain,
                    category: h.category.clone().unwrap_or(Category::Fiat),
                    deployed: h.deployed.unwrap_or(false),
                    amount: h.amount,
                    price_usd,
                }
            })
            .collect()
        )
    }

    fn price_ids(&self) -> Vec<String> {
        self.holdings
            .iter()
            .map(|h| h.coingecko_id.clone())
            .flatten()
            .collect()
    }
}

pub async fn build_portfolio(client: &reqwest::Client, sources: &[Box<dyn BalanceSource>], prices: &HashMap<String, Price>) -> Result<Vec<Token>, AppError> {
    let mut portfolio = Vec::new();
    for src in sources {
        portfolio.extend(src.fetch(client, &prices).await?);
    }

    Ok(portfolio)
}

pub fn make_sources(config: &Config) -> Result<Vec<Box<dyn BalanceSource>>, AppError> {
    let arb_rpc = format!("https://arbitrum-mainnet.infura.io/v3/{}", config.infura_key);
    let main_rpc = format!("https://mainnet.infura.io/v3/{}", config.infura_key);
    
    let mut sources: Vec<Box<dyn BalanceSource>> = vec![
        Box::new(ManualSource::from_path("holdings.toml".to_string())?),
        Box::new(BitcoinSource { address: config.btc_address.clone() }),
        Box::new(EthereumSource { addresses: config.eth_addresses.clone(), infura_key: config.infura_key.clone() }),
        Box::new(SolanaSource { address: config.sol_address.clone() }),
        Box::new(SolanaTokenSource { 
            owner: config.sol_address.clone(),
            chain: Chain::Solana,
            mints: HashMap::from_iter(
                vec![(
                    "J1toso1uCk3RLmjorhTtrVwY9HJ7X8V9yYac6Y7kGCPn".to_string(),
                    MintInfo {
                        symbol: "jitoSOL".to_string(),
                        coingecko_id: "jito-staked-sol".to_string()
                    }
                )]
            )
        }),
    ];
    for address in &config.eth_addresses {
        let to_extend: Vec<Box<dyn BalanceSource>> = vec![
            Box::new(Erc20Source {
                category: Category::Stablecoin,
                deployed: false,
                rpc_url: arb_rpc.clone(),
                contract: config.usdc_address.clone(),
                holder: address.clone(),
                decimals: 6, 
                symbol: "USDC".to_string(), 
                chain: Chain::Ethereum, 
                coingecko_id: "usd-coin".to_string(),
            }),
            Box::new(Erc20Source {
                category: Category::Stablecoin,
                deployed: false,
                rpc_url: arb_rpc.clone(),
                contract: config.usdt_address.clone(),
                holder: address.clone(),
                decimals: 6, 
                symbol: "USDT".to_string(), 
                chain: Chain::Ethereum, 
                coingecko_id: "usdt0".to_string(),
            }),
            Box::new(Erc20Source {
                category: Category::Stablecoin,
                deployed: true,
                rpc_url: arb_rpc.clone(),
                contract: config.ausdc_address.clone(),
                holder: address.clone(),
                decimals: 6, 
                symbol: "aUSDC".to_string(), 
                chain: Chain::Ethereum, 
                coingecko_id: "usd-coin".to_string(),
            }),
            Box::new(Erc20Source {
                category: Category::Stablecoin,
                deployed: true,
                rpc_url: arb_rpc.clone(),
                contract: config.ausdt_address.clone(),
                holder: address.clone(),
                decimals: 6, 
                symbol: "aUSDT".to_string(), 
                chain: Chain::Ethereum, 
                coingecko_id: "usdt0".to_string(),
            }),
            Box::new(Erc4626Source {
                rpc_url: main_rpc.clone(),
                vault: config.susds_address.clone(),
                holder: address.clone(),
                decimals: 18,
                symbol: "sUSDS".to_string(),
                chain: Chain::Ethereum,
                coingecko_id: "usds".to_string(),
            }),
        ];
        
        sources.extend(to_extend);
    }

    Ok(sources)
}

pub async fn fetch_prices(client: &Client, ids: &[String]) -> Result<HashMap<String, Price>, AppError> {
    let url = format!("https://api.coingecko.com/api/v3/simple/price?ids={}&vs_currencies=usd", ids.join(","));
    let body = client.get(url).send().await?.text().await?;
    
    Ok(serde_json::from_str(&body)?)
}