# Deployment

`docker compose up --build` runs a multi-stage Rust/Axum API and a standalone Next.js app as non-root users, with health checks and a persistent bind mount of `./data`. The API port is bound to localhost; the web app is served on port 3000. Set `EXECUTION_DATA_DIR` and `EXECUTION_API_URL` when running outside Compose.

Ingest and materialize data before or during local development using the Rust CLI on the host. The API and web services do not download the historical dataset. No cloud deployment, reverse proxy/TLS, authentication, production load test, backup policy, or hosted CI run has been verified.
