# Performance

## Starter profile measurements

Measurements collected on 2026-12-14 from the pinned Reservoir revision `6b40203b4363771c26d4b1ecfda7dca92263e3d4`, using its November 2025 starter partitions. The host was a 10-core Apple M1 Max with 64 GB memory and macOS 27.2.1. Rust was 1.99.1, Next.js was 16.5.0, Node.js was 22.22.2, and the headless browser was Chromium 159.0.8154.6. Rust commands used optimized release binaries. Times below are wall-clock measurements.

| Area | Sample and method | Result |
| --- | --- | --- |
| Ingestion | Downloaded the 111,995,396-byte TWAP monthly Parquet partition with the CLI starter profile; one run | 14.20 s, 7.9 MB/s |
| Ingestion | Downloaded the 453,888,130-byte Hyperliquid perpetual daily Parquet partition; one run | 82.66 s, 5.5 MB/s |
| Reconstruction | Reconstructed from 3,904,975 TWAP rows and 7,226,240 market rows | 3.26 s, about 3.41 million input rows/s; 31,482 parent executions |
| Processing memory | Normalized the 7,226,240-row market partition, including duplicate/conflict classification; process RSS sampled every 200 ms | Peak sample: 11.2 GiB |
| API latency | 21 serial HTTP requests after service startup; median `GET /api/v1/overview?period=all` | 119.8 ms |
| API latency | Same method; median `GET /api/v1/executions?limit=50` | 33.6 ms |
| API latency | Same method; median `GET /api/v1/markets` | 35.4 ms |
| DuckDB query latency | 21 warm repeats in one in-memory connection of the overview aggregate query over the materialized table | 1.367 ms median |
| Browser rendering and memory | Seven fresh headless Chromium contexts at 1440×1000 on a populated execution report with 989 fills; medians and a 250 ms process-tree RSS sample | First contentful paint 36 ms; DOM content loaded 29 ms; load 60 ms; JS heap 12.7 MiB; peak browser-tree RSS sample 381 MiB; 1,382 DOM nodes |

Ingestion throughput is transferred file bytes divided by the single download duration and includes the network path, checksum verification, and local write. Reconstruction throughput divides the two source row counts by the single reconstruction duration. API figures include local HTTP request overhead and DuckDB work. The separate DuckDB result is the median from `cargo run --release -p execution-storage --example benchmark_overview_query -- /tmp/bench/data`; it measures one aggregate query, not the full API request. Browser timings use the Navigation Timing and Paint Timing APIs after report data and the first 100-fill page were present. JavaScript heap is `performance.memory.usedJSHeapSize`; browser-tree RSS is the sampled sum of Chromium process RSS and may count shared pages more than once. The browser run used the production build and a local API.

These are single-machine starter-profile observations, not service-level objectives. The first request and build are not represented in the API medians; API samples ran serially against a warm local service. Browser contexts were fresh while the browser process and local caches were reused. Both memory figures are sampled peaks, not hard upper bounds; the 11.2 GiB result is for normalizing the 7.2-million-row market partition. Full archive ingestion, reconstruction, query latency, and memory have not been measured. The complete perpetual archive is about 199 GB; use bounded dates and venues for local work.

## Reproducing the measurements

Acquire the pinned starter files into an isolated data directory, then normalize and reconstruct them:

```bash
cargo build --release --bin execution-cli --bin execution-api
cargo run --release -p execution-cli -- ingest --dataset twap-fills --profile starter --output /tmp/bench/data/raw
cargo run --release -p execution-cli -- ingest --dataset fills-perp --profile starter --output /tmp/bench/data/raw
cargo run --release -p execution-cli -- normalize --dataset twap-fills --data-dir /tmp/bench/data
cargo run --release -p execution-cli -- normalize --dataset fills-perp --data-dir /tmp/bench/data
cargo run --release -p execution-cli -- reconstruct --data-dir /tmp/bench/data
cargo run --release -p execution-storage --example benchmark_overview_query -- /tmp/bench/data
```

Time each ingestion command and the reconstruction command with the platform's wall-clock timer. Divide the downloaded file byte count by the ingestion duration, and divide total source row count by the reconstruction duration. Sample the normalization process RSS during the market-partition normalization. The DuckDB example performs a warmup followed by 21 measurements of the overview aggregate query. For API measurements, start the release API with `EXECUTION_DATA_DIR=/tmp/bench/data`, issue 21 serial requests to each endpoint listed above, and report the median. For browser measurements, use the production Next.js build and local API, then run:

```bash
node scripts/benchmark-browser.cjs http://127.0.0.1:3000 989 'hyperliquid:0x0ce048fe42c170e41740ee392e187f19515f339d:ETH:1417558'
```

The browser script reports median Navigation Timing, first contentful paint, post-hydration JavaScript heap, and DOM node count, along with the peak summed RSS of the Chromium process tree sampled every 250 ms.
