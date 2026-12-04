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
         data/processed/executions.parquet
                 |
      execution-api (Axum, read-only)
                 |
 Next.js App Router -> TanStack Query -> ECharts
```

Rust owns ingest, schema validation, normalization, TWAP reconstruction, and financial calculations. Polars scans Parquet lazily, canonicalizes string fields, and writes partition outputs through its sink path while keeping every source row and flagging invalid or noncanonical rows. DuckDB groups TWAP fills and joins selected market tape by market, venue, and the closed observed execution interval. Decimal128 values stay decimal through the Parquet query path. The domain crate exposes reusable Decimal-based calculations with unit tests.

Raw and normalized partitions are immutable inputs to materialization. Generated summaries are written atomically to `data/processed/executions.parquet`. The API uses DuckDB to filter those summaries and returns at most 5,000 recent execution rows plus full-population counts and daily cost distributions. It never serves raw fill files to the browser. The Next.js route handler proxies to Axum, so browser requests remain same-origin.

Data acquisition is separate from HTTP serving. The CLI resolves a pinned dataset revision, validates download length and SHA-256, and writes a per-file manifest. Runtime processes have no exchange credentials and expose no trading actions.
