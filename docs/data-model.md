# Data model

## Raw source rows

The Hugging Face copy is a dated Reservoir snapshot. `twap_fills` is monthly and includes `twap_id`; `fills_perp` is daily and organized by venue. Source decimal fields are `decimal128(20,10)` and identifiers are unsigned 64-bit values. TWAP preview timestamps were microseconds UTC; perpetual preview timestamps were milliseconds UTC.

## Normalized fill rows

Each row retains source fields and adds a deterministic `fill_id` from venue, market, account address, and trade ID; `executed_notional` is the source price multiplied by source size without conversion through floating point. `timestamp_utc` uses UTC while the original timestamp and precision remain available. `source_file` and `source_revision` come from the matching ingestion manifest, or `unresolved-local` when no manifest exists. `maker_taker` is null unless an explicit maker/taker field is present in the input; `crossed` is not treated as a maker/taker signal.

Rows accepted for analysis are in `data/normalized`. Invalid rows, exact duplicate copies, and rows with conflicting payloads for the same fill ID are written to the parallel `data/rejected` partition with a `rejection_reason`. Raw Parquet files remain unchanged in `data/raw`.

## Parent execution

The current materializer groups TWAP rows by `(dex, address, coin, twap_id, quote_symbol)`. Rows without a TWAP ID are excluded from parent-order output and are not grouped by timestamp. Inconsistent sides within a parent are retained as `mixed`; side-adjusted cost remains unavailable for those records. An execution's observed start and end are the minimum and maximum fill timestamps, not the requested TWAP schedule or planned duration.

## Market tape

Perpetual fills appear for both accounts. The Reservoir card documents `crossed = true` as the canonical one-row-per-trade filter. Normalization sets `is_canonical_trade`; only canonical `buy`/`sell` rows contribute to benchmarks and market volume. Market rows must match both venue and coin.

## Manifest

Each acquired or imported file records source path, revision (or explicitly `unresolved-local`), byte count, SHA-256, and retrieval time. Source-level revision, declared license, and source URLs are recorded in `data/manifests/source-revision.json`. Heavy Parquet files and analytical outputs are ignored by Git.
