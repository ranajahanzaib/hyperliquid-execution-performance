import { defineConfig, devices } from "@playwright/test";

const port = process.env.PLAYWRIGHT_PORT ?? "45681";
const apiPort = process.env.PLAYWRIGHT_API_PORT ?? "45682";
const baseURL = process.env.PLAYWRIGHT_BASE_URL ?? `http://127.0.0.1:${port}`;

export default defineConfig({
  testDir: "./e2e",
  fullyParallel: true,
  workers: process.env.CI ? 2 : undefined,
  reporter: "list",
  use: { ...devices["Desktop Chrome"], baseURL, trace: "retain-on-failure" },
  webServer: [
    {
      command: "node e2e/fixtures/server.mjs",
      url: `http://127.0.0.1:${apiPort}/health`,
      env: { PLAYWRIGHT_API_PORT: apiPort },
      reuseExistingServer: false,
      timeout: 30_000,
    },
    {
      command: `pnpm build && pnpm start --hostname 127.0.0.1 --port ${port}`,
      url: baseURL,
      env: { EXECUTION_API_URL: `http://127.0.0.1:${apiPort}` },
      reuseExistingServer: false,
      timeout: 180_000,
    },
  ],
});
