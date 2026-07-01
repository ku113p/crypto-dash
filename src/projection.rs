use std::collections::HashSet;

use crate::models::{MonthlyPoint, ProjectionConfig, Token};

pub fn project(tokens: &[Token], config: &ProjectionConfig, months: u32) -> Vec<MonthlyPoint> {
    let mut data: Vec<(f64, f64, f64)> = config.positions
        .iter()
        .map(|p| (
            tokens.iter()
                .filter(|&t| t.symbol == p.symbol)
                .map(|t| t.value_usd())
                .sum(),
            (1.0 + p.annual_apy).powf(1.0/12.0) - 1.0,
            p.monthly_contribution,
        ))
        .collect();
    
    let configured: HashSet<&str> = config.positions.iter()
        .map(|p| p.symbol.as_str())
        .collect();
    let flat_base: f64 = tokens.iter()
        .filter(|t| !configured.contains(t.symbol.as_str()))
        .map(|t| t.value_usd())
        .sum();
    let mut points = vec![];
    for m in 0..=months {
        let total_usd = flat_base + data.iter().map(|(b, _, _)| *b).sum::<f64>();
        points.push(MonthlyPoint { month: m, total_usd });
        
        for (balance, rate, contributing) in data.iter_mut() {
            *balance = *balance * (1.0 + *rate) + *contributing;
        }
    }

    points
}

pub fn project_tokens(tokens: &[Token], config: &ProjectionConfig, months: u32) -> Vec<Token> {
    tokens.iter().map(|t| {
        let entry = config.positions
            .iter()
            .find(|p| p.symbol == t.symbol);
        let future_value = match entry {
            None => t.value_usd(),
            Some(p) => {
                let rate = (1.0 + p.annual_apy).powf(1.0/12.0) - 1.0;
                let mut v = t.value_usd();
                for _ in 0..months { v = v*(1.0 + rate) + p.monthly_contribution; }
                v
            },
        };
        Token { amount: 1.0, price_usd: Some(future_value), ..t.clone() }
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::*;

    #[test]
    fn one_project() {
        let t = Token {
            symbol: "TEST".to_string(),
            amount: 1000.0,
            price_usd: Some(1.0),
            chain: Chain::OffChain,
            category: Category::Crypto,
            deployed: false,
        };
        let config = ProjectionConfig { positions: vec![ProjectionEntry {
            symbol: "TEST".to_string(),
            annual_apy: 0.12,
            monthly_contribution: 0.0, }] };
        
        let points = project(&[t], &config, 12);

        assert!((points[0].total_usd - 1000.0).abs() < 1e-10);
        assert!((points[12].total_usd - 1120.0).abs() < 1e-10);
    }
}