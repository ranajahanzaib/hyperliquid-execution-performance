# Data model

## Raw source rows

The Hugging Face copy is a dated Reservoir snapshot. `twap_fills` is monthly and includes `twap_id`; `fills_perp` is daily and organized by venue. Source decimal fields are `decimal128(20,10)` and identifiers are unsigned 64-bit values. TWAP preview timestamps were microseconds UTC; perpetual preview timestamps were milliseconds UTC.

## Parent execution

The current materializer groups TWAP rows by `(dex, address, coin, twap_id, quote_symbol)`. Rows without a TWAP ID are excluded from parent-order output and are not grouped by timestamp. Inconsistent sides within a parent are retained as `mixed`; side-adjusted cost remains unavailable for those records. An execution's observed start and end are the minimum and maximum fill timestamps, not the requested TWAP schedule or planned duration.

## Market tape

Perpetual fills appear for both accounts. The Reservoir card documents `crossed = true` as the canonical one-row-per-trade filter. Normalization retains all rows and sets `is_canonical_trade`; only canonical `buy`/`sell` rows contribute to benchmarks and market volume. Market rows must match both venue and coin.

## Manifest

Each acquired or imported file records source path, revision (or explicitly `unresolved-local`), byte count, SHA-256, and retrieval time. Source-level revision, declared license, and source URLs are recorded in `data/manifests/source-revision.json`. Heavy Parquet files and analytical outputs are ignored by Git.
