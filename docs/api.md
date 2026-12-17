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

The detail endpoint also includes fee and maker/taker breakdowns, minute market series, and post-execution markouts. Set `include_analysis=false` to omit those additional fields when paging fills.

## `GET /api/v1/markets`

Optional query parameters: `market`, `venue`, `side`, `period`, `q`, notional and duration bounds, participation bounds, cost bounds, `benchmark_type`, and `coverage`. Returns at most 250 market/venue/quote-currency cohorts ordered by executed notional. Cohorts remain separate across venue and quote currency. Cost statistics use executions with complete observed-window tape coverage and exclude market trades matched to TWAP trade IDs. The response includes execution and benchmark sample counts, executed notional, median and notional-weighted cost, favorable execution share, and median observed duration. Volatility and other market-condition cohorts are not included.

## Metadata and data

`GET /api/v1/metadata` reports units, sign conventions, methodology version and coverage. `GET /api/v1/coverage` and `GET /api/v1/data/manifest` return local source manifests. `GET /api/v1/data/quality` and `GET /api/v1/data/ingestion-runs` accept `offset` and `limit` (maximum 250); quality also accepts `dataset` and `severity`.

## Markets and executions

`GET /api/v1/markets/{id}` returns the market and its cohorts. `GET /api/v1/markets/{id}/performance` accepts the execution filters above.

Under `/api/v1/executions/{id}`, use `/fills` for a page of source fills (maximum 1,000), `/trajectory` for the minute series, `/benchmarks` for benchmark values, and `/markouts` for the fixed post-execution horizons. `/replay` accepts `offset`, `limit`, ISO timestamps `from` and `to`, and `include_market`. It returns a `next_offset` for paging; offsets refer to source fills before time filtering. Replay excludes unfinished market minutes and the final cumulative percentage, which would reveal future execution size.

## Analytics

`GET /api/v1/analytics/{costs,distributions,heatmap,participation,markouts}` accepts the execution filters and returns up to 1,000 rows per request with a `truncated` flag. Costs support `group_by=market|venue|side|day`; distributions accept `bucket_width` in basis points (default 5). Rows retain quote currency and sample counts. Positive cost is adverse; positive markout is favorable.

## Comparison, research and export

`POST /api/v1/compare` accepts `{"execution_ids":["…","…"],"benchmark_type":"ex_twap"}` with 2–20 unique IDs. `POST /api/v1/research` accepts a text `query`, optional `filters`, `execution_ids`, and `benchmark_type`; it performs deterministic search over market, venue, address and execution ID, returning at most 250 matches.

`GET /api/v1/export/executions` accepts the execution filters and returns CSV from one published snapshot. Exports above 10,000 rows return HTTP 400 so the caller can narrow the filters. Comparison, research and export responses are not cached. Analytical requests return HTTP 503 when query capacity is exhausted.
