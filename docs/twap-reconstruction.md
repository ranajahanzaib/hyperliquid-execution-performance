# TWAP reconstruction

The parent key is `(venue, account address, coin, twap_id)`; quote symbol is also kept as an aggregation dimension so incompatible quote units cannot be mixed. A missing TWAP ID means no parent reconstruction. Execution side is derived only when all included fills agree; inconsistent sides are labeled `mixed` and have no side-adjusted cost.

The interval is the first and last observed child-fill timestamp. Parent completeness is not claimed because the source does not provide the full TWAP request schedule in the inspected preview. Distinct trade IDs are not de-duplicated inside a TWAP partition without evidence that its rows are duplicated; unlike the market tape, this file represents fills from TWAP orders, not both participants of every trade.
