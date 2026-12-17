# Architecture

```text
Hugging Face dataset tree / local Parquet
                 |
       execution-cli discover/ingest/import
                 |
               data/raw
                 |
   execution-cli normalize (Polars lazy scans)
                 |
            data/normalized
                 |
 execution-cli reconstruct (DuckDB SQL + domain formulas)
                 |
         data/processed/analytics/<generation>/
                 |
      execution-api (Axum, read-only)
                 |
 Next.js App Router -> TanStack Query -> ECharts
```

Rust owns ingest, schema validation, normalization, TWAP reconstruction, and financial calculations. Polars scans Parquet lazily, canonicalizes string fields, and writes partition outputs through its sink path while keeping every source row and flagging invalid or noncanonical rows. DuckDB groups TWAP fills and joins selected market tape by market, venue, and the closed observed execution interval. Decimal128 values stay decimal through the Parquet query path. The domain crate exposes reusable Decimal-based calculations with unit tests.

Raw and normalized partitions are immutable inputs to materialization. Reconstruction writes an execution snapshot and the following tables into a new generation:

- Markets, market trades partitioned by venue and date, and minute market aggregates
- Execution benchmarks, markouts, and size and duration cohorts
- Daily market performance, cost distributions, and hourly execution statistics
- Data quality issues from rejected rows and incomplete benchmark coverage

The generation is published by atomically replacing `data/processed/analytics-current.json` after every table is written. Readers retain their selected generation for the duration of a request. The legacy `data/processed/executions.parquet` path remains available for existing tools. Previous generations are retained for active readers and can be removed once no readers use them.

The API uses a pool of four DuckDB connections, with a 256 MB memory limit per connection, two query threads per connection, and a 15 second query deadline. The API admits at most four blocking analytical requests at once and returns HTTP 503 when capacity is exhausted. Query filters are bound as parameters. Overview responses contain at most 5,000 recent execution rows plus full-population counts and daily cost distributions. The Next.js route handler proxies to Axum, so browser requests remain same-origin.

Data acquisition is separate from HTTP serving. The CLI resolves a pinned dataset revision, validates download length and SHA-256, and writes a per-file manifest. Runtime processes have no exchange credentials and expose no trading actions.
