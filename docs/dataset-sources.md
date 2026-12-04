# Dataset sources and attribution

## Primary source

- Dataset: [Hydromancer Reservoir snapshot](https://huggingface.co/datasets/Hydromancer/hyperliquid-reservoir)
- Revision: `6b40203b4363771c26d4b1ecfda7dca92263e3d4`
- Declared license: CC BY 4.0
- Source documentation: [Reservoir documentation](https://docs.hydromancer.xyz/reservoir)
- TWAP fills: 150,527,564 published rows across 458 markets; November 18, 2025 to November 17, 2026.
- Perpetual fills: daily files by venue; the card reports about 199 GB total.

Attribution: “Hyperliquid Reservoir data by Hydromancer,” from the [Hydromancer Reservoir dataset](https://huggingface.co/datasets/Hydromancer/hyperliquid-reservoir), licensed under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), snapshot revision `6b40203b4363771c26d4b1ecfda7dca92263e3d4`. This project filters, normalizes, and aggregates the data. The repository records retrieval times, hashes, and source revision for the two downloaded partitions; Parquet payloads and processed tables are excluded from Git. Preserve attribution and applicable license terms when redistributing source data or derived extracts.

## Discovery evidence

Schema types in [dataset-schema.md](dataset-schema.md) were observed in the Hugging Face datasets-server preview. One local partition from each selected dataset has been processed; the published headline coverage is not substituted for actual local coverage.
