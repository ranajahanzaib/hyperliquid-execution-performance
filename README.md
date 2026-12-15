# Execution Intelligence

Historical transaction cost analysis for Hyperliquid perpetual TWAP executions. Reconstruct parent orders from child fills, inspect observed VWAP and fees, and compare executions with the deduplicated market tape when matching data is available.

> Historical research only. No wallet connection, exchange frontend, or order placement.

![Execution Intelligence overview dashboard](docs/screenshots/overview.png)

## Dashboard

The local dashboard starts in an honest no-data state. It shows real execution and benchmark metrics only after data is ingested and materialized. The API never fills gaps with fixture or sample statistics.

### Interface views

| View                    | Description                                                                                                 | Screenshot                                                    |
| ----------------------- | ----------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------- |
| **Execution overview**  | KPIs, daily ex-TWAP cost series, venue mix, and recent reconstructed parent orders.                         | [overview.png](docs/screenshots/overview.png)                 |
| **Execution explorer**  | Paginated, filterable blotter across reconstructed parent orders.                                           | [executions.png](docs/screenshots/executions.png)             |
| **Execution report**    | Parent-order summary, market VWAP benchmark comparison, observed window, and child fill detail.             | [execution-report.png](docs/screenshots/execution-report.png) |
| **Market intelligence** | Market-by-venue leaderboard with executed notional, median ex-TWAP cost, weighted cost, and favorable rate. | [markets.png](docs/screenshots/markets.png)                   |
| **Data observatory**    | Local Parquet partition inventory, pinned dataset revisions, SHA-256 checksums, and pipeline status.        | [data-observatory.png](docs/screenshots/data-observatory.png) |

<details>
<summary>Additional screenshots</summary>

#### Execution explorer

![Execution explorer blotter](docs/screenshots/executions.png)

#### Execution report

![Execution report detail](docs/screenshots/execution-report.png)

#### Market intelligence

![Market intelligence leaderboard](docs/screenshots/markets.png)

#### Data observatory

![Data observatory partition inventory](docs/screenshots/data-observatory.png)

</details>

## Architecture

```text
Hydromancer Reservoir / local Parquet
        → Rust ingestion CLI
        → raw Parquet
        → Polars validation and normalization
        → DuckDB TWAP reconstruction and market VWAP joins
        → analytical Parquet
        → Rust Axum API
        → Next.js App Router dashboard
```

Financial calculations run in Rust. DuckDB performs selective Parquet scans, joins, and aggregations; Polars handles lazy Parquet normalization and row quality flags. See [architecture](docs/architecture.md), [data schema](docs/dataset-schema.md), [benchmark methodology](docs/benchmark-methodology.md), and [current limitations](docs/limitations.md).

## Data source

The primary source is [Hydromancer Reservoir on Hugging Face](https://huggingface.co/datasets/Hydromancer/hyperliquid-reservoir), which declares [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The project pins dataset revision `6b40203b4363771c26d4b1ecfda7dca92263e3d4`. Published TWAP data is monthly; perpetual fills are daily by venue. The inspected schema includes decimal128(20,10) prices, sizes and fees, uint64 IDs, nullable `twap_id`, microsecond UTC TWAP timestamps, and millisecond UTC market timestamps. No source Parquet payload is included in Git.

The `starter` profile bounds acquisition to the November 2025 TWAP month and, optionally, the Hyperliquid perpetual tape for November 18. The former is about 112 MB and the latter about 454 MB compressed. The monthly TWAP partition extends beyond the one-day tape, so unmatched execution windows remain unbenchmarked.

The `research` profile requires a date range and can limit daily perpetual files to one venue. The `full` profile estimates every partition for the selected dataset and requires `--yes` for downloading; inspect it first with `--dry-run`. Selected Parquet files are transferred whole. Completed downloads and local imports are tracked in `data/manifests/ingestion_runs.jsonl`.

## Requirements

- Rust stable and Cargo
- Node.js and pnpm
- Docker Compose (optional)

Dependency lockfiles are committed for Rust and pnpm.

## Setup and run

```bash
make setup

# Optional bounded source acquisition. First command imports the 112 MB TWAP month.
cargo run -p execution-cli -- ingest --profile starter

# Optional, larger daily benchmark partition (about 454 MB).
cargo run -p execution-cli -- ingest --profile starter --dataset fills-perp --venue hyperliquid

cargo run -p execution-cli -- normalize --dataset twap-fills
cargo run -p execution-cli -- normalize --dataset fills-perp  # only after market fills were acquired
cargo run -p execution-cli -- reconstruct
```

Start the API and web app in separate terminals:

```bash
cargo run -p execution-api
pnpm dev
```

Open [http://localhost:3000](http://localhost:3000). The API listens on `127.0.0.1:8080` by default. For direct local runs, export `EXECUTION_DATA_DIR`, `EXECUTION_API_BIND`, or `EXECUTION_API_URL` in the relevant terminal to override a default. Docker Compose uses its service-network API address and the `./data` bind mount as configured in `docker-compose.yml`.

## Common commands

```bash
cargo run -p execution-cli -- discover --dataset twap-fills
cargo run -p execution-cli -- inspect --dataset twap-fills
cargo run -p execution-cli -- ingest --dataset fills-perp --venue hyperliquid --from 2025-11-18 --to 2025-11-18 --dry-run
cargo run -p execution-cli -- ingest --profile full --dataset fills-perp --dry-run
cargo run -p execution-cli -- import --dataset twap-fills --input /path/to/twap_fills_2025-11.parquet
cargo run -p execution-cli -- normalize --dataset twap-fills
cargo run -p execution-cli -- reconstruct
cargo run -p execution-cli -- benchmark
cargo run -p execution-cli -- validate
cargo run -p execution-cli -- status

make test
make lint
make build
docker compose up --build
```

## Implemented workspaces

- `crates/domain`: Decimal-based side-adjusted cost formulas and unit cases.
- `crates/normalization`: Polars schema validation, UTC/provenance canonical fields, accepted/rejected Parquet partitions, and duplicate/conflict flags.
- `crates/storage`: DuckDB parent-order materialization and exact interval joins.
- `crates/cli`: source discovery, preview schema inspection, starter/research/full acquisition profiles, checksum validation, persistent run history, local import, normalization, materialization, benchmarking, and status commands.
- `crates/api`: read-only health/readiness, overview, paginated execution list and detail, and market cohort endpoints.
- `apps/web`: responsive TCA dashboard with shareable URL filters, saved filter presets, venue/side/notional/duration/participation/cost/benchmark/coverage controls, a command palette (`⌘K` or `Ctrl+K`), light and dark themes, execution explorer, parent report with paginated source fills, market leaderboard, and data observatory.
- `packages/api-client`: API response contracts.

## Analytical conventions

- Parent key: venue, account address, coin, and non-null `twap_id`.
- Observed duration: last fill timestamp minus first fill timestamp.
- Market volume uses Reservoir's canonical `crossed = true` trade row.
- Market VWAP uses same venue and coin in the closed observed execution interval.
- Positive side-adjusted bps means worse execution than benchmark; negative means price improvement.
- Fees are quote-denominated only if each source fee token matches the quote symbol. No currency conversion is inferred.

Arrival-price benchmarks, market TWAP, markouts, replay, comparison, cost distributions, exports, and a formal accessibility audit are not available. See [current limitations](docs/limitations.md) and [API documentation](docs/api.md).

## Attribution

The source dataset is separately licensed CC BY 4.0. Attribution: “Hyperliquid Reservoir data by Hydromancer,” from the [Hydromancer Reservoir dataset](https://huggingface.co/datasets/Hydromancer/hyperliquid-reservoir), snapshot revision `6b40203b4363771c26d4b1ecfda7dca92263e3d4`. This project filters, normalizes, and aggregates the source data. See [dataset sources and attribution](docs/dataset-sources.md) before redistributing data or derived extracts.

## License & Custom Work

[![Hire me](https://img.shields.io/badge/Open%20to%20work-work%40withrana.com-brightgreen)](mailto:work@withrana.com) [![LinkedIn](https://img.shields.io/badge/LinkedIn-workwithrana-0A66C2?style=flat&logo=linkedin&logoColor=white)](https://www.linkedin.com/in/workwithrana)
[![Upwork](https://img.shields.io/badge/Upwork-Hire%20Me-14A800?style=flat&logo=upwork&logoColor=white)](https://www.upwork.com/freelancers/~01bbcf6edb91a8df5f)
[![Contra](https://img.shields.io/badge/Contra-Hire%20Me-000000?style=flat)](https://contra.com/ranajahanzaib/)

**License:** MIT, see [LICENSE](LICENSE). Free for personal, academic, and commercial use.

**Author:** Rana Jahanzaib

**Need this built for your stack?** Email me what you're working on: work@withrana.com
