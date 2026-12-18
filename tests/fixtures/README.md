# Pipeline fixtures

The Parquet files in `data/fixtures/` contain small, synthetic TWAP and market
trade datasets. They include matching trade IDs, a duplicate, an invalid fill,
a noncanonical trade and later prices for markouts. No network data is needed.

Regenerate them from the repository root:

```sh
cargo run -p execution-storage --example generate_fixtures
```

Run the integration test:

```sh
cargo test -p execution-cli --test pipeline
```

The test imports and normalizes both files, reconstructs the analytical tables,
and exercises the API using a temporary data directory.
