use chrono::{DateTime, Duration, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub mod benchmarks;
pub mod distributions;
pub mod markouts;

pub use benchmarks::{
    MarketTwapBenchmark, PreFirstFillBenchmark, TwapSamplingPolicy, market_twap,
    pre_first_fill_benchmark, side_adjusted_cost_bps,
};
pub use distributions::{
    DistributionStats, ExecutionDistributions, execution_distributions, summarize_distribution,
};
pub use markouts::{DEFAULT_MARKOUT_HORIZONS_SECS, HorizonMarkout, fill_markouts};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Buy,
    Sell,
}

impl Side {
    fn sign(self) -> Decimal {
        if self == Self::Buy {
            Decimal::ONE
        } else {
            -Decimal::ONE
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Fill {
    pub price: Decimal,
    pub size: Decimal,
    pub side: Side,
    pub timestamp: DateTime<Utc>,
    pub fee: Option<Decimal>,
    pub fee_token: Option<String>,
    pub quote_symbol: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketTrade {
    pub price: Decimal,
    pub size: Decimal,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionMetrics {
    pub fill_count: usize,
    pub total_size: Decimal,
    pub execution_vwap: Decimal,
    pub market_vwap: Option<Decimal>,
    pub gross_cost_quote: Option<Decimal>,
    pub gross_cost_bps: Option<Decimal>,
    pub fees_quote: Option<Decimal>,
    pub all_in_cost_quote: Option<Decimal>,
    pub duration_ms: i64,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum AnalyticsError {
    #[error("execution has no fills")]
    EmptyExecution,
    #[error("execution contains a non-positive price or size")]
    InvalidFill,
    #[error("benchmark contains a non-positive price or size")]
    InvalidMarketTrade,
}

/// Calculate side-adjusted implementation shortfall against a market VWAP.
/// Market trades must already be deduplicated (Reservoir fills: crossed=true).
pub fn execution_metrics(
    fills: &[Fill],
    market: &[MarketTrade],
) -> Result<ExecutionMetrics, AnalyticsError> {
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
    let total_size: Decimal = fills.iter().map(|f| f.size).sum();
    let notional: Decimal = fills.iter().map(|f| f.price * f.size).sum();
    let execution_vwap = notional / total_size;
    let quote = fills[0].quote_symbol.as_str();
    let start = fills.iter().map(|f| f.timestamp).min().expect("non-empty");
    let end = fills.iter().map(|f| f.timestamp).max().expect("non-empty");
    let side = fills[0].side;
    let same_side = fills.iter().all(|f| f.side == side);
    let benchmark = if market.is_empty() || !same_side {
        None
    } else {
        let volume: Decimal = market.iter().map(|t| t.size).sum();
        Some(market.iter().map(|t| t.price * t.size).sum::<Decimal>() / volume)
    };
    let gross_cost_quote = benchmark.map(|v| (execution_vwap - v) * total_size * side.sign());
    let gross_cost_bps = gross_cost_quote.zip(benchmark).and_then(|(cost, v)| {
        let base = v * total_size;
        (base > Decimal::ZERO).then(|| cost / base * Decimal::from(10_000))
    });
    let fees_quote = if fills
        .iter()
        .all(|f| f.fee_token.as_deref() == Some(quote) && f.fee.is_some())
    {
        Some(fills.iter().map(|f| f.fee.unwrap_or_default()).sum())
    } else {
        None
    };
    let all_in_cost_quote = gross_cost_quote
        .zip(fees_quote)
        .map(|(gross, fees)| gross + fees);
    Ok(ExecutionMetrics {
        fill_count: fills.len(),
        total_size,
        execution_vwap,
        market_vwap: benchmark,
        gross_cost_quote,
        gross_cost_bps,
        fees_quote,
        all_in_cost_quote,
        duration_ms: (end - start).num_milliseconds(),
        start,
        end,
    })
}

/// Match canonical taker-side market trades inside the closed execution window.
pub fn window_market_trades(fills: &[Fill], tape: &[MarketTrade]) -> Vec<MarketTrade> {
    let Some(start) = fills.iter().map(|f| f.timestamp).min() else {
        return vec![];
    };
    let Some(end) = fills.iter().map(|f| f.timestamp).max() else {
        return vec![];
    };
    let _ = Duration::zero();
    tape.iter()
        .filter(|t| t.timestamp >= start && t.timestamp <= end)
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use std::str::FromStr;

    fn d(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }
    fn ts(ms: i64) -> DateTime<Utc> {
        Utc.timestamp_millis_opt(ms).unwrap()
    }
    fn fill(price: &str, size: &str, side: Side, ms: i64, fee: &str) -> Fill {
        Fill {
            price: d(price),
            size: d(size),
            side,
            timestamp: ts(ms),
            fee: Some(d(fee)),
            fee_token: Some("USDC".into()),
            quote_symbol: "USDC".into(),
        }
    }
    #[test]
    fn golden_buy_execution_cost_and_fees() {
        let fills = vec![
            fill("100", "2", Side::Buy, 0, "0.2"),
            fill("110", "3", Side::Buy, 1000, "0.3"),
        ];
        let market = vec![
            MarketTrade {
                price: d("100"),
                size: d("1"),
                timestamp: ts(0),
            },
            MarketTrade {
                price: d("106.25"),
                size: d("4"),
                timestamp: ts(1000),
            },
        ];
        let m = execution_metrics(&fills, &market).unwrap();
        assert_eq!(m.execution_vwap, d("106"));
        assert_eq!(m.market_vwap, Some(d("105")));
        assert_eq!(m.gross_cost_quote, Some(d("5")));
        assert!(
            (m.gross_cost_bps.unwrap() - d("95.238095238095238095238095")).abs()
                < d("0.000000000000000000000001")
        );
        assert_eq!(m.fees_quote, Some(d("0.5")));
        assert_eq!(m.all_in_cost_quote, Some(d("5.5")));
    }
    #[test]
    fn sell_cost_is_favorable_when_execution_is_above_market() {
        let fills = vec![fill("110", "3", Side::Sell, 0, "0.3")];
        let market = vec![MarketTrade {
            price: d("105"),
            size: d("3"),
            timestamp: ts(0),
        }];
        let m = execution_metrics(&fills, &market).unwrap();
        assert_eq!(m.gross_cost_quote, Some(d("-15")));
        assert!(
            (m.gross_cost_bps.unwrap() - d("-476.190476190476190476190476")).abs()
                < d("0.000000000000000000000001")
        );
    }
    #[test]
    fn fees_are_not_converted_across_tokens() {
        let mut f = fill("100", "1", Side::Buy, 0, "1");
        f.fee_token = Some("HYPE".into());
        let m = execution_metrics(&[f], &[]).unwrap();
        assert_eq!(m.fees_quote, None);
        assert_eq!(m.all_in_cost_quote, None);
    }

    #[test]
    fn market_twap_piecewise_constant_and_linear_interpolation() {
        // Window: [0s, 10s]. Trades at 0s (100), 4s (110).
        // Piecewise constant: 100 for 4s + 110 for 6s => (400 + 660) / 10 = 106.
        // Linear: avg(100,110)=105 for 4s + 110 for 6s => (420 + 660) / 10 = 108.
        let tape = vec![
            MarketTrade {
                price: d("110"),
                size: d("2"),
                timestamp: ts(4_000),
            },
            MarketTrade {
                price: d("100"),
                size: d("1"),
                timestamp: ts(0),
            },
        ];
        let pw = market_twap(
            &tape,
            ts(0),
            ts(10_000),
            TwapSamplingPolicy::PiecewiseConstant,
            Duration::seconds(30),
        )
        .unwrap()
        .unwrap();
        assert_eq!(pw.twap, d("106"));
        assert_eq!(pw.covered_duration_ms, 10_000);
        assert_eq!(pw.coverage_pct, d("100"));
        assert_eq!(pw.stale_gap_count, 0);

        let lin = market_twap(
            &tape,
            ts(0),
            ts(10_000),
            TwapSamplingPolicy::LinearInterpolation,
            Duration::seconds(30),
        )
        .unwrap()
        .unwrap();
        assert_eq!(lin.twap, d("108"));
    }

    #[test]
    fn market_twap_respects_staleness_threshold_and_zero_duration() {
        let tape = vec![
            MarketTrade {
                price: d("100"),
                size: d("1"),
                timestamp: ts(0),
            },
            MarketTrade {
                price: d("200"),
                size: d("1"),
                timestamp: ts(20_000),
            },
        ];
        // Max staleness 5s over [0s, 25s]:
        // [0s, 5s] held at 100 (5s), [5s, 20s] stale gap, [20s, 25s] held at 200 (5s).
        let res = market_twap(
            &tape,
            ts(0),
            ts(25_000),
            TwapSamplingPolicy::PiecewiseConstant,
            Duration::seconds(5),
        )
        .unwrap()
        .unwrap();
        assert_eq!(res.twap, d("150"));
        assert_eq!(res.covered_duration_ms, 10_000);
        assert_eq!(res.coverage_pct, d("40"));
        assert_eq!(res.stale_gap_count, 1);

        let zero_win = market_twap(
            &tape,
            ts(0),
            ts(0),
            TwapSamplingPolicy::PiecewiseConstant,
            Duration::seconds(5),
        )
        .unwrap();
        assert_eq!(zero_win, None);
    }

    #[test]
    fn pre_first_fill_proxy_detects_fresh_stale_and_missing() {
        let fills = vec![fill("102", "2", Side::Buy, 10_000, "0.1")];
        let fresh_tape = vec![
            MarketTrade {
                price: d("100"),
                size: d("1"),
                timestamp: ts(8_000),
            },
            MarketTrade {
                price: d("105"),
                size: d("1"),
                timestamp: ts(10_000),
            },
        ];
        let fresh = pre_first_fill_benchmark(&fills, &fresh_tape, Duration::seconds(5))
            .unwrap()
            .unwrap();
        assert_eq!(fresh.price, d("100"));
        assert_eq!(fresh.staleness_ms, 2_000);
        assert!(!fresh.is_stale);
        assert_eq!(fresh.side_adjusted_cost_bps, Some(d("200")));

        let stale = pre_first_fill_benchmark(&fills, &fresh_tape, Duration::seconds(1))
            .unwrap()
            .unwrap();
        assert!(stale.is_stale);
        assert_eq!(stale.side_adjusted_cost_bps, None);

        let no_prior =
            pre_first_fill_benchmark(&fills, &fresh_tape[1..], Duration::seconds(5)).unwrap();
        assert_eq!(no_prior, None);
    }

    #[test]
    fn fill_markouts_are_quantity_weighted_and_reject_stale_references() {
        let fills = vec![
            fill("100", "1", Side::Buy, 0, "0"),
            fill("100", "3", Side::Buy, 10_000, "0"),
        ];
        let tape = vec![
            // +10s for fill 1 (at 10s): price 102 => +200 bps (weight 1)
            MarketTrade {
                price: d("102"),
                size: d("1"),
                timestamp: ts(10_000),
            },
            // +10s for fill 2 (at 20s): price 104 => +400 bps (weight 3)
            MarketTrade {
                price: d("104"),
                size: d("1"),
                timestamp: ts(20_000),
            },
        ];
        // Weighted 10s markout: (1*200 + 3*400) / 4 = 350 bps.
        // 30s horizon (30s, 40s): staleness vs 20s is 10s and 20s. With max_staleness=15s,
        // only fill 1 (target 30s, ref 20s -> 10s stale) is valid; fill 2 (target 40s, ref 20s -> 20s stale) is rejected.
        let markouts = fill_markouts(&fills, &tape, &[10, 30], Duration::seconds(15)).unwrap();
        assert_eq!(markouts[0].horizon_secs, 10);
        assert_eq!(markouts[0].weighted_markout_bps, Some(d("350")));
        assert_eq!(markouts[0].observed_fill_count, 2);
        assert_eq!(markouts[0].coverage_pct, d("100"));

        assert_eq!(markouts[1].horizon_secs, 30);
        assert_eq!(markouts[1].weighted_markout_bps, Some(d("400")));
        assert_eq!(markouts[1].observed_fill_count, 1);
        assert_eq!(markouts[1].coverage_pct, d("25"));
    }

    #[test]
    fn sell_markout_is_positive_when_price_drops_after_fill() {
        let fills = vec![fill("100", "2", Side::Sell, 0, "0")];
        let tape = vec![MarketTrade {
            price: d("98"),
            size: d("5"),
            timestamp: ts(10_000),
        }];
        let markouts = fill_markouts(&fills, &tape, &[10], Duration::seconds(5)).unwrap();
        assert_eq!(markouts[0].weighted_markout_bps, Some(d("200")));
    }

    #[test]
    fn execution_distributions_and_participation_flag() {
        let fills = vec![
            fill("100", "2", Side::Buy, 0, "0.1"),
            fill("102", "4", Side::Buy, 30_000, "0.2"),
            fill("104", "6", Side::Buy, 60_000, "0.3"),
        ];
        let market = vec![
            MarketTrade {
                price: d("100"),
                size: d("2"),
                timestamp: ts(0),
            },
            MarketTrade {
                price: d("103"),
                size: d("4"),
                timestamp: ts(30_000),
            },
            MarketTrade {
                price: d("101"),
                size: d("4"),
                timestamp: ts(60_000),
            },
        ];
        let dist = execution_distributions(&fills, &market).unwrap();
        assert_eq!(dist.executed_notional, d("1232"));
        assert_eq!(dist.fill_frequency_per_min, Some(d("3")));
        assert_eq!(dist.median_inter_fill_ms, Some(30_000));
        assert_eq!(dist.fill_size_stats.median, d("4"));
        assert_eq!(dist.market_volume, d("10"));
        assert_eq!(dist.participation_rate_pct, Some(d("120")));
        assert!(dist.participation_exceeds_100_pct);
        assert_eq!(dist.market_price_movement_bps, Some(d("100")));
        assert!(dist.realized_market_volatility_bps.is_some());
    }

    #[test]
    fn cross_midnight_and_cross_month_out_of_order_windows() {
        let t_nov30_late = "2025-11-30T23:58:00Z".parse::<DateTime<Utc>>().unwrap();
        let t_dec01_early = "2025-12-01T00:02:00Z".parse::<DateTime<Utc>>().unwrap();
        let fills = vec![
            Fill {
                price: d("110"),
                size: d("3"),
                side: Side::Buy,
                timestamp: t_dec01_early,
                fee: Some(d("0.3")),
                fee_token: Some("USDC".into()),
                quote_symbol: "USDC".into(),
            },
            Fill {
                price: d("100"),
                size: d("2"),
                side: Side::Buy,
                timestamp: t_nov30_late,
                fee: Some(d("0.2")),
                fee_token: Some("USDC".into()),
                quote_symbol: "USDC".into(),
            },
        ];
        let tape = vec![
            MarketTrade {
                price: d("105"),
                size: d("5"),
                timestamp: "2025-11-30T23:59:30Z".parse::<DateTime<Utc>>().unwrap(),
            },
            MarketTrade {
                price: d("100"),
                size: d("2"),
                timestamp: t_nov30_late,
            },
        ];
        let metrics = execution_metrics(&fills, &window_market_trades(&fills, &tape)).unwrap();
        assert_eq!(metrics.duration_ms, 240_000);
        assert_eq!(metrics.execution_vwap, d("106"));

        let twap = market_twap(
            &tape,
            t_nov30_late,
            t_dec01_early,
            TwapSamplingPolicy::PiecewiseConstant,
            Duration::minutes(10),
        )
        .unwrap()
        .unwrap();
        assert_eq!(twap.covered_duration_ms, 240_000);
    }
}
