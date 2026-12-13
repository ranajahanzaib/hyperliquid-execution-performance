use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::{AnalyticsError, Fill, MarketTrade};

/// Descriptive summary statistics for a non-empty numeric sample.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DistributionStats {
    pub count: usize,
    pub min: Decimal,
    pub p25: Decimal,
    pub median: Decimal,
    pub p75: Decimal,
    pub max: Decimal,
    pub mean: Decimal,
}

/// Execution microstructure, dispersion, volatility, and participation metrics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionDistributions {
    pub executed_notional: Decimal,
    pub fill_frequency_per_min: Option<Decimal>,
    pub median_inter_fill_ms: Option<i64>,
    pub fill_size_stats: DistributionStats,
    pub execution_price_range_bps: Option<Decimal>,
    pub execution_vwap_deviation_bps: Option<Decimal>,
    pub market_price_movement_bps: Option<Decimal>,
    pub realized_market_volatility_bps: Option<Decimal>,
    pub market_volume: Decimal,
    pub participation_rate_pct: Option<Decimal>,
    pub participation_exceeds_100_pct: bool,
}

/// Compute summary statistics (`min`, `p25`, `median`, `p75`, `max`, `mean`) for a slice of
/// `Decimal` values using linear interpolation on sorted order statistics.
pub fn summarize_distribution(values: &[Decimal]) -> Option<DistributionStats> {
    if values.is_empty() {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort();
    let count = sorted.len();
    let sum: Decimal = sorted.iter().copied().sum();
    let mean = sum / Decimal::from(count);

    Some(DistributionStats {
        count,
        min: sorted[0],
        p25: percentile_sorted(&sorted, 25),
        median: percentile_sorted(&sorted, 50),
        p75: percentile_sorted(&sorted, 75),
        max: sorted[count - 1],
        mean,
    })
}

fn percentile_sorted(sorted: &[Decimal], pct: u32) -> Decimal {
    if sorted.len() == 1 {
        return sorted[0];
    }
    let n = sorted.len() - 1;
    let scaled = Decimal::from(n) * Decimal::from(pct) / Decimal::from(100);
    let lower = scaled.floor().to_string().parse::<usize>().unwrap_or(0);
    let upper = (lower + 1).min(n);
    let frac = scaled - Decimal::from(lower);
    sorted[lower] + (sorted[upper] - sorted[lower]) * frac
}

/// Compute fill-level execution distributions, market movement, realized volatility, and
/// participation rate for a reconstructed execution and its window market trades.
pub fn execution_distributions(
    fills: &[Fill],
    market: &[MarketTrade],
) -> Result<ExecutionDistributions, AnalyticsError> {
    if fills.is_empty() {
        return Err(AnalyticsError::EmptyExecution);
    }
    if fills
        .iter()
        .any(|f| f.price <= Decimal::ZERO || f.size <= Decimal::ZERO)
    {
        return Err(AnalyticsError::InvalidFill);
    }
    if market
        .iter()
        .any(|t| t.price <= Decimal::ZERO || t.size <= Decimal::ZERO)
    {
        return Err(AnalyticsError::InvalidMarketTrade);
    }

    let mut sorted_fills: Vec<&Fill> = fills.iter().collect();
    sorted_fills.sort_by_key(|f| f.timestamp);

    let total_size: Decimal = sorted_fills.iter().map(|f| f.size).sum();
    let executed_notional: Decimal = sorted_fills.iter().map(|f| f.price * f.size).sum();
    let execution_vwap = executed_notional / total_size;

    let start = sorted_fills.first().expect("non-empty").timestamp;
    let end = sorted_fills.last().expect("non-empty").timestamp;
    let duration_ms = (end - start).num_milliseconds();

    let fill_frequency_per_min = (duration_ms > 0)
        .then(|| Decimal::from(fills.len()) * Decimal::from(60_000) / Decimal::from(duration_ms));

    let median_inter_fill_ms = if sorted_fills.len() >= 2 {
        let mut gaps: Vec<i64> = sorted_fills
            .windows(2)
            .map(|w| (w[1].timestamp - w[0].timestamp).num_milliseconds())
            .collect();
        gaps.sort_unstable();
        let mid = gaps.len() / 2;
        if gaps.len() % 2 == 1 {
            Some(gaps[mid])
        } else {
            Some((gaps[mid - 1] + gaps[mid]) / 2)
        }
    } else {
        None
    };

    let sizes: Vec<Decimal> = sorted_fills.iter().map(|f| f.size).collect();
    let fill_size_stats = summarize_distribution(&sizes).expect("non-empty");

    let min_price = sorted_fills
        .iter()
        .map(|f| f.price)
        .min()
        .expect("non-empty");
    let max_price = sorted_fills
        .iter()
        .map(|f| f.price)
        .max()
        .expect("non-empty");
    let bps_scale = Decimal::from(10_000);

    let execution_price_range_bps = (execution_vwap > Decimal::ZERO)
        .then(|| (max_price - min_price) / execution_vwap * bps_scale);

    let weighted_abs_dev: Decimal = sorted_fills
        .iter()
        .map(|f| (f.price - execution_vwap).abs() * f.size)
        .sum();
    let execution_vwap_deviation_bps = (execution_vwap > Decimal::ZERO)
        .then(|| weighted_abs_dev / (total_size * execution_vwap) * bps_scale);

    let mut sorted_market: Vec<&MarketTrade> = market.iter().collect();
    sorted_market.sort_by_key(|t| t.timestamp);

    let market_volume: Decimal = sorted_market.iter().map(|t| t.size).sum();
    let participation_rate_pct =
        (market_volume > Decimal::ZERO).then(|| total_size / market_volume * Decimal::from(100));
    let participation_exceeds_100_pct =
        participation_rate_pct.is_some_and(|pct| pct > Decimal::from(100));

    let market_price_movement_bps = if sorted_market.len() >= 2 {
        let first_px = sorted_market.first().expect("len>=2").price;
        let last_px = sorted_market.last().expect("len>=2").price;
        Some((last_px - first_px) / first_px * bps_scale)
    } else {
        None
    };

    let realized_market_volatility_bps = realized_volatility_bps(&sorted_market);

    Ok(ExecutionDistributions {
        executed_notional,
        fill_frequency_per_min,
        median_inter_fill_ms,
        fill_size_stats,
        execution_price_range_bps,
        execution_vwap_deviation_bps,
        market_price_movement_bps,
        realized_market_volatility_bps,
        market_volume,
        participation_rate_pct,
        participation_exceeds_100_pct,
    })
}

fn realized_volatility_bps(sorted_market: &[&MarketTrade]) -> Option<Decimal> {
    if sorted_market.len() < 3 {
        return None;
    }
    let returns_bps: Vec<f64> = sorted_market
        .windows(2)
        .filter_map(|w| {
            let p0: f64 = w[0].price.to_string().parse().ok()?;
            let p1: f64 = w[1].price.to_string().parse().ok()?;
            if p0 > 0.0 && p1 > 0.0 {
                Some(((p1 / p0).ln()) * 10_000.0)
            } else {
                None
            }
        })
        .collect();
    if returns_bps.len() < 2 {
        return None;
    }
    let n = returns_bps.len() as f64;
    let mean = returns_bps.iter().sum::<f64>() / n;
    let variance = returns_bps.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / (n - 1.0);
    let std_dev = variance.sqrt();
    Decimal::try_from(std_dev).ok().map(|d| d.round_dp(6))
}
