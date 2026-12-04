# Benchmark methodology

For each reconstructed parent, the benchmark interval is closed at both observed fill boundaries: `market.timestamp BETWEEN first_fill AND last_fill`. Matching rows must have the same venue and coin. The API only publishes benchmark prices when a local daily tape partition exists for every UTC date touched by the execution window. Incomplete windows are marked `partial`, and their benchmark values are omitted from the cost distribution. Canonical market trades are the `crossed=true` side of the source tape and are counted once. The API calculates both an inclusive VWAP and an exclusion-based VWAP. The inclusive value uses all canonical market trades in the interval. The exclusion-based value removes canonical trades whose exact `trade_id` occurs among the reconstructed TWAP's source fills; remaining trades are then weighted by size. If no market volume remains, the exclusion-based reference is unavailable rather than zero.

The side-adjusted gross benchmark-relative cost is calculated separately against each available market VWAP:

```text
Buy:  (execution_vwap - market_vwap) × executed_size
Sell: (market_vwap - execution_vwap) × executed_size
Cost bps = gross_cost_quote / (market_vwap × executed_size) × 10,000
```

Positive values mean worse execution than the interval VWAP. Negative values mean price improvement. Fees are summed only when every fill has a recorded fee in the execution's quote token. Rebates remain negative. All-in cost is gross cost plus those quote-denominated fees; it remains unavailable if either component is missing.

Participation is executed base size divided by canonical market base volume in the same interval. It is not a quote-notional participation rate. No conversion is performed across fee tokens or quote currencies. The arrival price, market TWAP, markouts, volatility conditioning, and confidence intervals are not implemented in the current API and are not approximated by the available metrics.

The overview median and time series use the exclusion-based benchmark, so an execution is not compared against canonical prints with matching source trade IDs. `trade_id_match_coverage_pct` reports the share of canonical market trades in the execution window excluded by this rule. It is an exact-identifier matching measure, not a claim that every TWAP print was matched; null or inconsistent identifiers can leave associated prints in the benchmark. The inclusive benchmark remains available on each execution for comparison. Neither benchmark is a causal market-impact estimate or a full implementation-shortfall measure because parent arrival price and target quantity are not present.
