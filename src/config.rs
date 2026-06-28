use crate::error::AppError;

#[derive(Clone)]
pub struct Config {
    pub infura_key: String,
    pub btc_address: String,
    pub sol_address: String,
    pub eth_addresses: Vec<String>,
}

impl Config {
    pub fn from_env() -> Result<Self, AppError> {
        Ok(Config {
            infura_key: std::env::var("INFURA_KEY")?,
            btc_address: std::env::var("BTC_ADDRESS")?,
            sol_address: std::env::var("SOL_ADDRESS")?,
            eth_addresses: std::env::var("ETH_ADDRESSES")?
                .split(',')
                .map(|s| s.to_string())
                .collect(),
        })
    }
}