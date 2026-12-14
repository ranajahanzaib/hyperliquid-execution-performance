# Deployment

`docker compose up --build` runs a multi-stage Rust/Axum API and a standalone Next.js app as non-root users, with health checks and a persistent bind mount of `./data`. The API and web ports are bound to localhost. Set `EXECUTION_DATA_DIR` and `EXECUTION_API_URL` when running outside Compose. `EXECUTION_API_CORS_ORIGINS` is a comma-separated allowlist of browser origins; it defaults to the two local port-3000 origins and can be set to an empty value to deny cross-origin browser access.

The API serves the checked-in OpenAPI document at `/openapi.yaml`, directly embedding `docs/openapi.yaml` at compile time so the served contract always matches that file. Responses include `X-Request-Id`; callers may supply the header and the server propagates it, or the server generates a UUID. Health and readiness responses are not cached. Analytical responses are private-cacheable for 30 seconds. Gzip compression is negotiated with `Accept-Encoding`. Requests are rejected with `400` when the query exceeds 2 KiB or 32 parameters; execution pages are capped at 250 rows, fill pages at 1,000 rows, offsets at 1,000,000, and filter values at 256 bytes.

## Production host

The opt-in `production` Compose profile adds Caddy as the public TLS reverse proxy. Configure DNS for `APP_DOMAIN` to point to the host, allow inbound TCP 80/443 and UDP 443, then create the production environment file and start the stack:

```sh
cp .env.production.example .env
# Edit .env and set APP_DOMAIN to the public DNS name.
docker compose --profile production up -d --build
```

Caddy obtains and renews certificates automatically and proxies the domain to the Next.js service. The frontend's same-origin `/api/v1` handlers forward requests to the private API service. Only Caddy publishes public ports; the web and API ports remain bound to loopback for host debugging. Set `EXECUTION_API_CORS_ORIGINS` only if another browser origin must call the API directly.

Compose applies per-container CPU and memory ceilings to the API, web app, and proxy. Adjust them for the host's capacity before deployment. `./data` contains the analytical Parquet data and must be included in an external backup plan. Caddy's certificate and account state lives in named volumes `caddy_data` and `caddy_config`; preserve those volumes when recreating containers. This configuration provides transport TLS and resource ceilings, not user authentication or authorization. Keep the application behind an access-controlled network if the historical execution data must remain private.

Ingest and materialize data before or during local development using the Rust CLI on the host. The API and web services do not download the historical dataset. The production stack has not been load-tested; size its resource limits and backup process for the deployment environment.
