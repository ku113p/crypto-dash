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