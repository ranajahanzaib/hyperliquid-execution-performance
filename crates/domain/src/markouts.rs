use chrono::Duration;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::{AnalyticsError, Fill, MarketTrade};

/// Standard post-trade markout horizons in seconds (10s, 30s, 1m, 5m, 15m, 30m).
pub const DEFAULT_MARKOUT_HORIZONS_SECS: [i64; 6] = [10, 30, 60, 300, 900, 1800];

/// Quantity-weighted directional markout summary for a single horizon.
///
/// Sign convention (distinct from execution cost): positive markout indicates favorable
/// post-fill price movement in the direction of the trade (`side * (ref_price - fill_price)`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HorizonMarkout {
    pub horizon_secs: i64,
    pub weighted_markout_bps: Option<Decimal>,
    pub observed_fill_count: usize,
    pub total_fill_count: usize,
    pub covered_quantity: Decimal,
    pub total_quantity: Decimal,
    pub coverage_pct: Decimal,
    pub mean_staleness_ms: Option<i64>,
}

/// Calculate quantity-weighted fill-level markouts across the requested horizons (in seconds).
///
/// For each fill at timestamp `t` and horizon `h`, the reference price is the latest eligible
/// canonical market trade at or before `t + h` whose age does not exceed `max_staleness`.
/// Fills without a valid, non-stale reference price are excluded from that horizon's weighted
/// average and reflected in `coverage_pct`.
pub fn fill_markouts(
    fills: &[Fill],
    tape: &[MarketTrade],
    horizons_secs: &[i64],
    max_staleness: Duration,
) -> Result<Vec<HorizonMarkout>, AnalyticsError> {
    if fills.is_empty() {
        return Err(AnalyticsError::EmptyExecution);
    }
    if fills
        .iter()
        .any(|f| f.price <= Decimal::ZERO || f.size <= Decimal::ZERO)
    {
        return Err(AnalyticsError::InvalidFill);
    }
    if tape
        .iter()
        .any(|t| t.price <= Decimal::ZERO || t.size <= Decimal::ZERO)
    {
        return Err(AnalyticsError::InvalidMarketTrade);
    }

    let mut sorted_tape: Vec<&MarketTrade> = tape.iter().collect();
    sorted_tape.sort_by_key(|t| t.timestamp);

    let total_fill_count = fills.len();
    let total_quantity: Decimal = fills.iter().map(|f| f.size).sum();
    let max_stale_ms = max_staleness.num_milliseconds();
    let bps_scale = Decimal::from(10_000);

    let mut results = Vec::with_capacity(horizons_secs.len());

    for &horizon_secs in horizons_secs {
        let horizon = Duration::seconds(horizon_secs);
        let mut weighted_return_sum = Decimal::ZERO;
        let mut covered_quantity = Decimal::ZERO;
        let mut observed_fill_count = 0usize;
        let mut total_staleness_ms = 0i64;

        for fill in fills {
            let target_ts = fill.timestamp + horizon;
            // Binary search for the latest trade with `timestamp <= target_ts`.
            let idx = sorted_tape.partition_point(|t| t.timestamp <= target_ts);
            if idx == 0 {
                continue;
            }
            let reference = sorted_tape[idx - 1];
            let staleness_ms = (target_ts - reference.timestamp).num_milliseconds();
            if staleness_ms > max_stale_ms {
                continue;
            }

            let markout_bps =
                fill.side.sign() * (reference.price - fill.price) / fill.price * bps_scale;
            weighted_return_sum += markout_bps * fill.size;
            covered_quantity += fill.size;
            observed_fill_count += 1;
            total_staleness_ms += staleness_ms;
        }

        let weighted_markout_bps =
            (covered_quantity > Decimal::ZERO).then(|| weighted_return_sum / covered_quantity);
        let coverage_pct = if total_quantity > Decimal::ZERO {
            covered_quantity / total_quantity * Decimal::from(100)
        } else {
            Decimal::ZERO
        };
        let mean_staleness_ms =
            (observed_fill_count > 0).then(|| total_staleness_ms / observed_fill_count as i64);

        results.push(HorizonMarkout {
            horizon_secs,
            weighted_markout_bps,
            observed_fill_count,
            total_fill_count,
            covered_quantity,
            total_quantity,
            coverage_pct,
            mean_staleness_ms,
        });
    }

    Ok(results)
}
