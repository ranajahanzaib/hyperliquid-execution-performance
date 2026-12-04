# Performance

Polars normalizes each Parquet partition in bounded 262,144-row batches. DuckDB performs partition-selective Parquet scans, parent aggregation, closed-window tape joins, and dashboard summaries. The API returns at most 5,000 recent execution records per request; aggregate metrics are computed over the filtered materialized table. Browser chart points are daily aggregates.

No throughput, peak memory, API latency, full-archive query latency, or browser memory measurements have been collected on this repository yet. Do not interpret the architecture as a measured performance claim. The default full historical perpetual archive is about 199 GB; use bounded dates and a venue before acquiring it.
