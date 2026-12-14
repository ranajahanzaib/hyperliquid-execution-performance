# Ingestion and processing

The source repository is pinned to revision `6b40203b4363771c26d4b1ecfda7dca92263e3d4`. Run `execution-cli discover` before acquiring data; use `--dry-run` to estimate the selected partitions. Actual downloads require bounded dates. For `fills-perp`, select a venue to prevent accidentally enumerating the whole multi-venue archive. Downloads are concurrent (maximum eight), retried with exponential backoff, checked against source length and LFS SHA-256, and recorded in manifests. Existing same-length files are skipped; re-import uses a hash check.

```bash
cargo run -p execution-cli -- discover --dataset twap-fills
cargo run -p execution-cli -- inspect --dataset twap-fills
cargo run -p execution-cli -- ingest --profile starter
cargo run -p execution-cli -- ingest --profile starter --dataset fills-perp --venue hyperliquid
cargo run -p execution-cli -- normalize --dataset twap-fills
cargo run -p execution-cli -- normalize --dataset fills-perp
cargo run -p execution-cli -- reconstruct
```

The TWAP starter partition is approximately 112 MB compressed. The matching single-day Hyperliquid perpetual partition is approximately 454 MB in this snapshot. These are bounded development selections, not complete coverage. The monthly TWAP partition covers beyond the one market-tape day, so executions outside the available daily tape correctly have no market benchmark.

Local Parquet files can be imported with `execution-cli import --dataset twap-fills --input /path/to/twap_fills_YYYY-MM.parquet`, or for market data with `--dataset fills-perp --venue hyperliquid`. Local imports are marked `unresolved-local` until their source revision is established.

Normalization reads the source manifest for provenance. Accepted rows are written under `data/normalized/<dataset>/`; invalid rows, exact duplicate copies, and inconsistent identifier groups are written under `data/rejected/<dataset>/` with a rejection reason. If the manifest is absent, the source revision is recorded as `unresolved-local`. The current source schema has no maker/taker indicator, so normalized `maker_taker` values remain null unless a later input version supplies `maker_taker` or `is_maker` explicitly.
