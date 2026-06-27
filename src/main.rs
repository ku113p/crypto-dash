use axum::{Json, Router, routing::get};
use axum::extract::{Path, State, Query};
use std::collections::HashMap;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
enum Chain {
    Solana,
    Ethereum,
    Bitcoin,
}

#[derive(Debug, Serialize)]
struct Token {
    symbol: String,
    chain: Chain,
    amount: f64,
    price_usd: Option<f64>,
}

impl Token {
    fn value_usd(&self) -> f64 {
        match self.price_usd {
            Some(price) => self.amount * price,
            None => 0.0,
        }
    }
    fn chain_label(&self) -> &str {
        match self.chain {
            Chain::Bitcoin => "₿ Bitcoin",
            Chain::Ethereum => "Ξ Ethereum",
            Chain::Solana => "◎ Solana",
        }
    }
}

#[derive(Debug, Deserialize)]
struct Price {
    usd: f64
}

#[derive(Debug, Deserialize)]
struct ChainStats {
    funded_txo_sum: u64,
    spent_txo_sum: u64,
}

#[derive(Debug, Deserialize)]
struct MempoolAddress {
    address: String,
    chain_stats: ChainStats,
}

#[derive(Debug, Deserialize)]
struct SolJRPCResponseResult {
    value: u64,
}

#[derive(Debug, Deserialize)]
struct SolJRPCResponse {
    result: SolJRPCResponseResult,
}

#[derive(Debug, Deserialize)]
struct EthJRPCResponse {
    result: String,
}

impl EthJRPCResponse {
    fn wei(&self) -> u128 {
        u128::from_str_radix(&self.result[2..], 16).unwrap()
    }

    fn eth(&self) -> f64 {
        self.wei() as f64 / 1e18
    }
}

async fn build_portfolio(client: &reqwest::Client) -> Vec<Token> {
    let infura_key = std::env::var("INFURA_KEY").unwrap();
    let btc_address = std::env::var("BTC_ADDRESS").unwrap();
    let sol_address = std::env::var("SOL_ADDRESS").unwrap();
    let eth_addresses_raw = std::env::var("ETH_ADDRESSES").unwrap();
    let eth_addresses: Vec<&str> = eth_addresses_raw.split(",").collect();

    let url = "https://api.coingecko.com/api/v3/simple/price?ids=bitcoin,ethereum,solana&vs_currencies=usd";
    let body = client.get(url).send().await.unwrap().text().await.unwrap();
    let prices: HashMap<String, Price> = serde_json::from_str(&body).unwrap();
    println!("{prices:#?}");
    println!("BTC = ${}", prices["bitcoin"].usd);

    let url = format!("https://mempool.space/api/address/{btc_address}");
    let body = client.get(url).send().await.unwrap().text().await.unwrap();
    let info: MempoolAddress = serde_json::from_str(&body).unwrap();
    let sats = info.chain_stats.funded_txo_sum - info.chain_stats.spent_txo_sum;
    let btc = sats as f64 / 100_000_000.0;
    println!("BTC Address: {}, btc: {}, usd: {}", info.address, btc, btc * prices["bitcoin"].usd);

    let url = "https://api.mainnet-beta.solana.com";
    let body = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "getBalance",
        "params": [sol_address]
    });
    let body = client.post(url).json(&body).send().await.unwrap().text().await.unwrap();
    let info: SolJRPCResponse = serde_json::from_str(&body).unwrap();
    let lamports = info.result.value;
    let sol = lamports as f64 / 1_000_000_000.0;
    println!("SOL Address: {}, sol: {}, usd: {}", sol_address, sol, sol * prices["solana"].usd );

    let urls = vec![
        ("ETH", format!("https://mainnet.infura.io/v3/{infura_key}")),
        ("ARB", format!("https://arbitrum-mainnet.infura.io/v3/{infura_key}")),
    ];
    let mut total_eth: f64 = 0.0;
    for address in &eth_addresses {
        for (chain, url) in &urls {
            let body = serde_json::json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "eth_getBalance",
                "params": [address, "latest"]
            });
            let body = client.post(url).json(&body).send().await.unwrap().text().await.unwrap();
            let info: EthJRPCResponse = serde_json::from_str(&body).unwrap();
            let eth = info.eth();
            total_eth += eth;
            let eth_usd = prices.get("ethereum").map(|p| p.usd).unwrap_or(0.0);
            println!("{chain} Address: {address}, eth: {eth}, usd: {}", eth * eth_usd);
        }
    }

    let portfolio = vec![
        Token { symbol: String::from("BTC"), chain: Chain::Bitcoin, amount: btc, price_usd: Some(prices["bitcoin"].usd)},
        Token { symbol: String::from("SOL"), chain: Chain::Solana, amount: sol, price_usd: Some(prices["solana"].usd)},
        Token { symbol: String::from("ETH"), chain: Chain::Ethereum, amount: total_eth, price_usd: Some(prices["ethereum"].usd)},
    ];
    let mut total: f64 = 0.0;
    for t in &portfolio {
        println!("{} {}: ${:.2}", t.chain_label(), t.symbol, t.value_usd());
        total += t.value_usd();
    }
    println!("Total portfolio: ${:.2}", total);

    portfolio
}

async fn portfolio(
    State(client): State<reqwest::Client>,
    Query(q): Query<PortfolioQuery>,
) -> Json<Vec<Token>> {
    let tokens = build_portfolio(&client).await;
    let min = q.min_usd.unwrap_or(0.0);
    let filtered: Vec<Token> = tokens
        .into_iter()
        .filter(|t| t.value_usd() > min)
        .collect();
    Json(filtered)
}

async fn one_token(
    State(client): State<reqwest::Client>,
    Path(symbol): Path<String>
) -> Json<Option<Token>> {
    let tokens = build_portfolio(&client).await;
    let found = tokens.into_iter().find(|t| t.symbol == symbol);
    Json(found)
}

#[derive(Deserialize)]
struct PortfolioQuery {
    min_usd: Option<f64>,
}

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();

    let client = reqwest::Client::builder()
        .user_agent("crypto-dash")
        .build()
        .unwrap();
    
    let app = Router::new()
        .route("/portfolio", get(portfolio))
        .route("/portfolio/{symbol}", get(one_token))
        .with_state(client)
    ;

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await.unwrap();
    println!("listening on http://127.0.0.1:3000");
    axum::serve(listener, app).await.unwrap();
}
