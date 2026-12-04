# Data quality

Polars checks each local Parquet partition against required fields before normalization. It standardizes venue and side casing while retaining original records. `is_valid_trade` flags null or non-positive price/size; `is_canonical_trade` flags the single crossed trade row in the perpetual tape. Invalid rows are not silently discarded by normalization.

The current materializer excludes invalid TWAP fill rows, requires non-null `twap_id`, and uses canonical market rows only. It does not infer a missing identifier or fee token. No fee conversion is attempted. Source files are length and SHA-256 checked before being moved into the raw area.

The development sample verified on 2026-12-04 contained one monthly TWAP partition and one venue-day market partition. Row null rates and schema drift across the full published snapshot have not been measured. The sample does not represent complete historical coverage; the API reports missing or partial tape windows separately.
