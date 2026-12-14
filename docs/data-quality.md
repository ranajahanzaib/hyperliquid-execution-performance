# Data quality

Polars checks each local Parquet partition against required fields before normalization. It standardizes venue and side casing, adds a stable `fill_id`, a precision-preserving `executed_notional`, `timestamp_utc`, and source file/revision provenance. `maker_taker` is copied from an explicit source field when present; it remains null for the current Reservoir schema, which does not publish that fact. The original rows remain in `data/raw`.

Normalization writes accepted rows to `data/normalized` and rejected rows to the matching partition under `data/rejected`. `is_valid_trade` rejects missing/non-positive price or size, missing identity fields, and sides other than buy/sell. `is_canonical_trade` marks the single crossed trade row in the perpetual tape; the non-canonical account row is retained as source data, not treated as malformed. Repeated `fill_id` records are flagged; an identical repeated copy is rejected while one copy remains normalized. If one `fill_id` has conflicting payloads, all conflicting rows are rejected with `identifier_conflict`.

The current materializer requires non-null `twap_id` and uses accepted normalized rows plus canonical market rows. It does not infer a missing identifier or fee token. No fee conversion is attempted. Source files are length and SHA-256 checked before being moved into the raw area.

The development sample verified on 2026-12-04 contained one monthly TWAP partition and one venue-day market partition. Row null rates and schema drift across the full published snapshot have not been measured. The sample does not represent complete historical coverage; the API reports missing or partial tape windows separately.
