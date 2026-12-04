# Current limitations

- The development sample verified on 2026-12-04 had one November 2025 monthly TWAP partition (3,904,975 rows) and one November 18, 2025 Hyperliquid perpetual partition (7,226,240 rows). It reconstructed 31,482 parent executions, of which 3,884 had usable exclusion-based benchmarks; 78 windows were partial and 27,364 were unavailable. Parquet payloads are excluded from Git, so a fresh clone must acquire data to reproduce these results. This bounded sample is not the complete published archive.
- The starter selection is bounded and does not provide a continuous or complete benchmark tape. The materializer checks that a local venue-day partition exists for every UTC date in the observed execution window, marks incomplete windows as partial, and omits their benchmark values. Local file presence does not prove that a source partition itself is complete.
- The API serves paginated execution summaries and source child fills, overview aggregates, and market cohorts. Replay, exports, comparisons, markouts, arrival-price proxies, and statistical conditioning are not implemented.
- Market data acquisition is partitioned by date and venue, but a single daily file still includes all markets for that venue.
- Resume uses retry-and-restart for a failed file; HTTP range continuation is not implemented.
- API and browser performance have not been measured on the full historical archive. Overview responses cap execution rows at 5,000; the execution explorer and child-fill detail use bounded pagination while aggregate metrics run over the materialized table.
- WCAG behavior was addressed in the shell, keyboard controls, semantic table, contrast tokens, chart descriptions, and reduced-motion CSS, but a formal axe audit and the full responsive screenshot matrix remain to be completed.
- Docker/production deployment configuration is provided as a local baseline; no hosted deployment, security review, or production load test has been run.
