use chrono::{DateTime, Duration, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::{AnalyticsError, Fill, MarketTrade, Side};

/// Policy for integrating observed market trade prices into a Market TWAP benchmark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TwapSamplingPolicy {
    /// Hold each observed trade price forward until the next trade or `staleness_threshold`.
    PiecewiseConstant,
    /// Linearly interpolate between consecutive observed trade prices when neither endpoint is stale.
    LinearInterpolation,
}

/// Time-weighted average of the observed canonical market trade-price process.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketTwapBenchmark {
    pub twap: Decimal,
    pub policy: TwapSamplingPolicy,
    pub observation_count: usize,
    pub covered_duration_ms: i64,
    pub total_duration_ms: i64,
    pub coverage_pct: Decimal,
    pub max_staleness_ms: i64,
    pub stale_gap_count: usize,
}

/// Latest eligible market trade strictly preceding the first observed TWAP fill.
///
/// Labeled as a pre-first-fill market price proxy rather than a true parent-order arrival price.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreFirstFillBenchmark {
    pub price: Decimal,
    pub benchmark_timestamp: DateTime<Utc>,
    pub first_fill_timestamp: DateTime<Utc>,
    pub staleness_ms: i64,
    pub is_stale: bool,
    pub side_adjusted_cost_bps: Option<Decimal>,
}

/// Compute Market TWAP over `[window_start, window_end]` using the specified sampling policy
/// and staleness threshold.
///
/// Returns `Ok(None)` when `window_end <= window_start`, no eligible trades cover the window,
/// or all sub-intervals are stale.
pub fn market_twap(
    tape: &[MarketTrade],
    window_start: DateTime<Utc>,
    window_end: DateTime<Utc>,
    policy: TwapSamplingPolicy,
    staleness_threshold: Duration,
) -> Result<Option<MarketTwapBenchmark>, AnalyticsError> {
    if tape
        .iter()
        .any(|t| t.price <= Decimal::ZERO || t.size <= Decimal::ZERO)
    {
        return Err(AnalyticsError::InvalidMarketTrade);
    }
    let total_duration_ms = (window_end - window_start).num_milliseconds();
    let max_stale_ms = staleness_threshold.num_milliseconds();
    if total_duration_ms <= 0 || max_stale_ms <= 0 || tape.is_empty() {
        return Ok(None);
    }

    let mut sorted: Vec<&MarketTrade> = tape.iter().collect();
    sorted.sort_by_key(|t| t.timestamp);

    let pre_start = sorted
        .iter()
        .copied()
        .rfind(|t| t.timestamp <= window_start);

    let in_window: Vec<&MarketTrade> = sorted
        .iter()
        .copied()
        .filter(|t| t.timestamp > window_start && t.timestamp <= window_end)
        .collect();

    if pre_start.is_none() && in_window.is_empty() {
        return Ok(None);
    }

    let mut weighted_sum = Decimal::ZERO;
    let mut covered_ms: i64 = 0;
    let mut max_observed_stale_ms: i64 = 0;
    let mut stale_gap_count: usize = 0;
    let mut observation_count: usize = 0;

    // Track the most recent trade before or at `cursor`.
    let mut active: Option<&MarketTrade> = pre_start;
    if active.is_some() {
        observation_count += 1;
    }
    let mut cursor = window_start;

    for next in &in_window {
        if let Some(prev) = active {
            let age_at_cursor = (cursor - prev.timestamp).num_milliseconds();
            let remaining_fresh = (max_stale_ms - age_at_cursor).max(0);
            let segment_ms = (next.timestamp - cursor).num_milliseconds();
            let active_ms = segment_ms.min(remaining_fresh);

            if active_ms > 0 {
                let effective_price = match policy {
                    TwapSamplingPolicy::PiecewiseConstant => prev.price,
                    TwapSamplingPolicy::LinearInterpolation => {
                        if segment_ms <= remaining_fresh {
                            (prev.price + next.price) / Decimal::TWO
                        } else {
                            // Do not interpolate across a stale gap; hold only up to staleness limit.
                            prev.price
                        }
                    }
                };
                weighted_sum += effective_price * Decimal::from(active_ms);
                covered_ms += active_ms;
            }
            if segment_ms > remaining_fresh {
                stale_gap_count += 1;
            }
            max_observed_stale_ms =
                max_observed_stale_ms.max((next.timestamp - prev.timestamp).num_milliseconds());
        } else {
            // Gap before first in-window observation.
            let gap_ms = (next.timestamp - cursor).num_milliseconds();
            if gap_ms > 0 {
                stale_gap_count += 1;
                max_observed_stale_ms = max_observed_stale_ms.max(gap_ms);
            }
        }
        active = Some(next);
        cursor = next.timestamp;
        observation_count += 1;
    }

    // Tail interval from last observation to `window_end`.
    if cursor < window_end
        && let Some(prev) = active
    {
        let age_at_cursor = (cursor - prev.timestamp).num_milliseconds();
        let remaining_fresh = (max_stale_ms - age_at_cursor).max(0);
        let segment_ms = (window_end - cursor).num_milliseconds();
        let active_ms = segment_ms.min(remaining_fresh);

        if active_ms > 0 {
            weighted_sum += prev.price * Decimal::from(active_ms);
            covered_ms += active_ms;
        }
        if segment_ms > remaining_fresh {
            stale_gap_count += 1;
        }
        max_observed_stale_ms =
            max_observed_stale_ms.max((window_end - prev.timestamp).num_milliseconds());
    }

    if covered_ms <= 0 {
        return Ok(None);
    }

    let twap = weighted_sum / Decimal::from(covered_ms);
    let coverage_pct =
        Decimal::from(covered_ms) / Decimal::from(total_duration_ms) * Decimal::from(100);

    Ok(Some(MarketTwapBenchmark {
        twap,
        policy,
        observation_count,
        covered_duration_ms: covered_ms,
        total_duration_ms,
        coverage_pct,
        max_staleness_ms: max_observed_stale_ms,
        stale_gap_count,
    }))
}

/// Compute the pre-first-fill market price proxy from the latest eligible canonical market
/// trade strictly preceding the first observed TWAP fill.
///
/// If the reference trade is older than `max_staleness`, `is_stale` is `true` and
/// `side_adjusted_cost_bps` is omitted (`None`).
pub fn pre_first_fill_benchmark(
    fills: &[Fill],
    tape: &[MarketTrade],
    max_staleness: Duration,
) -> Result<Option<PreFirstFillBenchmark>, AnalyticsError> {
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

    let first_fill_ts = fills.iter().map(|f| f.timestamp).min().expect("non-empty");
    let Some(reference) = tape
        .iter()
        .filter(|t| t.timestamp < first_fill_ts)
        .max_by_key(|t| t.timestamp)
    else {
        return Ok(None);
    };

    let staleness_ms = (first_fill_ts - reference.timestamp).num_milliseconds();
    let is_stale = staleness_ms > max_staleness.num_milliseconds();

    let side = fills[0].side;
    let same_side = fills.iter().all(|f| f.side == side);
    let side_adjusted_cost_bps = if is_stale || !same_side {
        None
    } else {
        let total_size: Decimal = fills.iter().map(|f| f.size).sum();
        let notional: Decimal = fills.iter().map(|f| f.price * f.size).sum();
        let execution_vwap = notional / total_size;
        Some(
            side.sign() * (execution_vwap - reference.price) / reference.price
                * Decimal::from(10_000),
        )
    };

    Ok(Some(PreFirstFillBenchmark {
        price: reference.price,
        benchmark_timestamp: reference.timestamp,
        first_fill_timestamp: first_fill_ts,
        staleness_ms,
        is_stale,
        side_adjusted_cost_bps,
    }))
}

/// Helper to compute side-adjusted execution cost in bps against an arbitrary benchmark price.
pub fn side_adjusted_cost_bps(
    execution_vwap: Decimal,
    benchmark_price: Decimal,
    side: Side,
) -> Option<Decimal> {
    if benchmark_price <= Decimal::ZERO {
        return None;
    }
    Some(side.sign() * (execution_vwap - benchmark_price) / benchmark_price * Decimal::from(10_000))
}
