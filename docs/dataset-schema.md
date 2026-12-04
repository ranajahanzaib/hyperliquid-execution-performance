# Dataset schema discovery

## Source snapshot

- Repository: `Hydromancer/hyperliquid-reservoir`
- Resolved revision: `6b40203b4363771c26d4b1ecfda7dca92263e3d4`
- Snapshot card last modified: 2026-11-19 UTC
- License declared by Hugging Face: CC BY 4.0
- TWAP files: monthly Parquet, November 2025 through November 2026 (13 files)
- Observed TWAP file sizes: 111,995,396 to 532,041,098 bytes; repository total is calculated by `execution-cli discover`.
- Schema discovery initially used Hugging Face's datasets-server `rows` endpoint. During the 2026-12-04 sample run, one November 2025 TWAP partition and one November 18, 2025 perpetual partition were downloaded, normalized, and processed; the preview remains the documented source for the column/type observations below. Parquet payloads are not included in Git.

## Observed `twap_fills` columns

| Field                                                                                          | Observed type                      | Notes                                                                                    |
| ---------------------------------------------------------------------------------------------- | ---------------------------------- | ---------------------------------------------------------------------------------------- |
| `coin`, `dex`, `asset_class`, `base_symbol`, `quote_symbol`                                    | string                             | Market, venue, asset class and symbols                                                   |
| `price`, `size`, `realized_pnl`, `fee`, `builder_fee`, `start_position`, `liquidation_mark_px` | decimal128(20,10)                  | Preview JSON serializes decimals as strings; preserve decimal precision                  |
| `side`, `direction`                                                                            | string                             | Preview used `buy` and `Open Long`                                                       |
| `timestamp`                                                                                    | timestamp[us, tz=UTC]              | TWAP preview schema precision is microseconds                                            |
| `tx_hash`, `fee_token`, `address`, `client_order_id`, `builder`, `liquidation_method`          | string, nullable where appropriate | No undocumented coercion                                                                 |
| `order_id`, `trade_id`, `twap_id`                                                              | uint64, with nullable `twap_id`    | Preview contained values above 2^53; never round-trip identifiers through floating point |
| `crossed`, `is_liquidation`                                                                    | bool                               | Preserve explicit source values                                                          |

## Observed `fills_perp` columns

The sampled `fills_perp` preview had the same named columns and decimal types as the TWAP preview, but `timestamp` was `timestamp[ms, tz=UTC]`. Every trade appeared in two account rows in the preview. The dataset card documents filtering to `crossed = true` to count a trade once. A market benchmark must also constrain to perpetual trade sides (`buy`/`sell`) and the requested venue, coin and interval.

## Important limitations

- The sampled files covered one TWAP month and one venue-day. Row-group metadata, null rates, and schema changes across the full published snapshot have not been profiled.
- The TWAP preview row had `twap_id`, address, order ID, trade ID, fee and quote symbol populated, while optional builder and liquidation-only fields were null. This does not establish completeness for all rows.
- Parent executions are grouped by `(dex, address, coin, twap_id)`. Records without `twap_id` remain unassigned and are never joined into a parent based on timestamp alone.
- Fee totals are quote-denominated only when every included fee token matches the execution's `quote_symbol`; no FX conversion is implied.
- The dataset is a dated snapshot and coverage should be read from local manifests after ingestion, not inferred from its published headline dates.

## References

- [Hugging Face dataset card](https://huggingface.co/datasets/Hydromancer/hyperliquid-reservoir)
- [Hugging Face tree API at the resolved revision](https://huggingface.co/api/datasets/Hydromancer/hyperliquid-reservoir/tree/6b40203b4363771c26d4b1ecfda7dca92263e3d4/twap_fills?recursive=true&expand=true)
- [Hugging Face datasets-server row preview](https://datasets-server.huggingface.co/rows?dataset=Hydromancer%2Fhyperliquid-reservoir&config=twap_fills&split=train&offset=0&length=5)
