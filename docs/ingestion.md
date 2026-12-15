# Ingestion and processing

The source repository is pinned to revision `6b40203b4363771c26d4b1ecfda7dca92263e3d4`. Run `execution-cli discover` before acquiring data; `--dry-run` reports selected file counts and a conservative raw download-size estimate. Custom and research downloads require bounded dates. For `fills-perp`, select a venue to avoid enumerating the multi-venue archive. The full profile selects all dates and venues for the requested dataset and requires `--yes` for a real download; use `--dry-run` first to inspect its estimate. Source files are whole monthly or daily Parquet partitions, so selecting a date or venue does not reduce the rows inside a selected file.

Downloads run concurrently (maximum eight). Network and server failures, rate limits, and integrity mismatches use up to five attempts with exponential backoff; permanent HTTP errors are not retried. Every completed file is checked against source length and LFS SHA-256 and recorded in a manifest. Existing files are skipped only after checksum verification. Started and finished ingestion/import records, including byte counts, duration, throughput, and failures, are appended to `data/manifests/ingestion_runs.jsonl`.

```bash
cargo run -p execution-cli -- discover --dataset twap-fills
cargo run -p execution-cli -- inspect --dataset twap-fills
cargo run -p execution-cli -- ingest --profile starter
cargo run -p execution-cli -- ingest --profile starter --dataset fills-perp --venue hyperliquid
cargo run -p execution-cli -- ingest --profile research --dataset twap-fills --from 2025-11-01 --to 2025-11-30 --dry-run
cargo run -p execution-cli -- ingest --profile full --dataset fills-perp --dry-run
cargo run -p execution-cli -- normalize --dataset twap-fills
cargo run -p execution-cli -- normalize --dataset fills-perp
cargo run -p execution-cli -- reconstruct
cargo run -p execution-cli -- materialize
cargo run -p execution-cli -- benchmark
cargo run -p execution-cli -- validate
cargo run -p execution-cli -- status
```

`materialize` is an alias for reconstruction. `benchmark` times local reconstruction and reports execution and input-byte throughput. `validate` verifies each raw Parquet file's manifest size, checksum, and readable footer metadata. `status` reports raw, normalized, rejected, and processed file inventories plus recent ingestion-run events. The full profile's `--yes` acknowledgement is required only for an actual acquisition, after reviewing the dry-run estimate.

The TWAP starter partition is approximately 112 MB compressed. The matching single-day Hyperliquid perpetual partition is approximately 454 MB in this snapshot. These are bounded development selections, not complete coverage. The monthly TWAP partition covers beyond the one market-tape day, so executions outside the available daily tape correctly have no market benchmark.

Local Parquet files can be imported with `execution-cli import --dataset twap-fills --input /path/to/twap_fills_YYYY-MM.parquet`, or for market data with `--dataset fills-perp --venue hyperliquid`. Local imports are marked `unresolved-local` until their source revision is established and are included in the ingestion-run log.

Normalization reads the source manifest for provenance. Accepted rows are written under `data/normalized/<dataset>/`; invalid rows, exact duplicate copies, and inconsistent identifier groups are written under `data/rejected/<dataset>/` with a rejection reason. If the manifest is absent, the source revision is recorded as `unresolved-local`. The current source schema has no maker/taker indicator, so normalized `maker_taker` values remain null unless a later input version supplies `maker_taker` or `is_maker` explicitly.
