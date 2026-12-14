# API

The Axum server listens on `127.0.0.1:8080` unless `EXECUTION_API_BIND` is set. It reads local materialized Parquet tables, source TWAP partitions, and manifests.

## `GET /healthz`

Returns a service health record; it does not imply that historical data is available.

Equivalent versioned health route: `GET /api/v1/health`. `GET /api/v1/ready` returns HTTP 200 when the materialized executions table exists and HTTP 503 otherwise.

## `GET /api/v1/overview`

Optional query parameters: `market`, `venue`, `side`, `period`, `q`, notional and duration bounds, participation bounds, cost bounds, `benchmark_type`, and `coverage`. Bounds filter each execution in its source quote units; duration bounds are milliseconds. The cost range and cost summaries use the selected inclusive or ex-TWAP benchmark (`ex_twap` is the default). Periods are relative to the latest locally materialized execution. Returns local source coverage, reconstructed parent rows (up to 5,000 latest matches), venue counts, total and benchmarked order counts, median cost bps, and daily median/75th percentile benchmark series. Summary metrics are calculated in DuckDB over the filtered materialized table.

The API returns no fabricated fallback rows. Missing benchmark fields are JSON `null`.

## `GET /api/v1/executions`

Optional query parameters: `market`, `venue`, `side`, `period`, `q`, notional and duration bounds, participation bounds, cost bounds, `benchmark_type`, `coverage`, `offset`, and `limit`. Filtering and pagination run server-side over the reconstructed Parquet table. Results are ordered by last observed fill descending and then execution ID ascending. `limit` defaults to 50 and is capped at 250. The response contains `items`, total matching row count, offset, and effective limit.

## `GET /api/v1/executions/{execution_id}`

Returns a single reconstructed execution plus one bounded page of its source child fills. Optional `offset` defaults to 0 and `limit` defaults to 250, capped at 1,000. Fill pages are ordered by source timestamp and trade ID. Large numeric source identifiers and decimal values are serialized as strings. A missing execution returns HTTP 404. Parent identification uses the materialized `(venue, account, market, twap_id)` execution ID; records without a reconstructable TWAP ID are not assigned to a parent.

The detail endpoint serves the parent summary and paginated source-fill facts. It does not include a price trajectory, markouts, export, comparison, or replay analysis.

## `GET /api/v1/markets`

Optional query parameters: `market`, `venue`, `side`, `period`, `q`, notional and duration bounds, participation bounds, cost bounds, `benchmark_type`, and `coverage`. Returns at most 250 market/venue/quote-currency cohorts ordered by executed notional. Cohorts remain separate across venue and quote currency. Cost statistics use executions with complete observed-window tape coverage and exclude market trades matched to TWAP trade IDs. The response includes execution and benchmark sample counts, executed notional, median and notional-weighted cost, favorable execution share, and median observed duration. Volatility and other market-condition cohorts are not included.
