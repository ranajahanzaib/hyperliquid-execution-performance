use chrono::{DateTime, Duration, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use thiserror::Error;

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
}
