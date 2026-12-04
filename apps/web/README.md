# Web application

The Next.js App Router frontend for Execution Intelligence. It calls the same-origin `/api/v1` route handlers, which proxy requests to the Rust API.

## Development

From the repository root, install workspace dependencies with `pnpm install --frozen-lockfile`. Start the API in one terminal and the web application in another:

```bash
cargo run -p execution-api
pnpm dev
```

The web application is available at [http://localhost:3000](http://localhost:3000). Set `EXECUTION_API_URL` when the API runs at a non-default address.

Use `pnpm typecheck`, `pnpm lint`, `pnpm test`, and `pnpm build` from the repository root to check the frontend. See the root [README](../../README.md) for data setup and the full development workflow.
