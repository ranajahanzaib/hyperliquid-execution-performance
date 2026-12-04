# Execution cost formulas

Execution VWAP is `sum(fill_price × fill_size) / sum(fill_size)`. Market VWAP is calculated from canonical perpetual trades on the same venue and coin in the observed interval. For buys, gross cost is `(execution_vwap − market_vwap) × executed_size`; for sells, gross cost is `(market_vwap − execution_vwap) × executed_size`. Basis points divide that cost by `market_vwap × executed_size` and multiply by 10,000.

Recorded fee totals preserve rebates (negative values) and are available only if all fill fee tokens match the quote symbol. All-in cost is gross cost plus recorded quote fees. Missing fee or benchmark data stays null. Decimal arithmetic and source precision are retained through Rust/DuckDB; frontend decimal formatting uses string and integer arithmetic rather than JS floating point for displayed source prices and sizes.
