const { execFileSync } = require("node:child_process");
const { chromium } = require("../apps/web/node_modules/@playwright/test");

const baseUrl = process.argv[2] ?? "http://127.0.0.1:3000";
const expectedFillCount = Number(process.argv[3] ?? 989);
const executionId =
  process.argv[4] ??
  "hyperliquid:0x0ce048fe42c170e41740ee392e187f19515f339d:ETH:1417558";

function processRows() {
  const rows = execFileSync("/bin/ps", ["-axo", "pid=,ppid=,rss="], {
    encoding: "utf8",
  })
    .trim()
    .split("\n")
    .map((row) => row.trim().split(/\s+/).map(Number))
    .filter((row) => row.length === 3 && row.every(Number.isFinite));
  return rows;
}

function findBrowserRootPid() {
  const rows = execFileSync("/bin/ps", ["-axo", "pid=,ppid=,rss=,comm="], {
    encoding: "utf8",
  }).trim().split("\n");
  for (const row of rows) {
    const match = row.trim().match(/^(\d+)\s+(\d+)\s+(\d+)\s+(.+)$/);
    if (
      match &&
      Number(match[2]) === process.pid &&
      match[4].includes("chrome-headless-shell")
    ) {
      return Number(match[1]);
    }
  }
  return null;
}

function browserTreeRssKiB(rootPid) {
  const rows = processRows();
  const children = new Map();
  for (const [pid, parent, rss] of rows) {
    const siblings = children.get(parent) ?? [];
    siblings.push([pid, rss]);
    children.set(parent, siblings);
  }

  let total = rows.find(([pid]) => pid === rootPid)?.[2] ?? 0;
  const pending = [rootPid];
  while (pending.length > 0) {
    const parent = pending.pop();
    for (const [pid, rss] of children.get(parent) ?? []) {
      total += rss;
      pending.push(pid);
    }
  }
  return total;
}

function median(values) {
  return [...values].sort((left, right) => left - right)[
    Math.floor(values.length / 2)
  ];
}

async function main() {
  const browser = await chromium.launch({
    headless: true,
    args: ["--enable-precise-memory-info"],
  });
  let monitor;
  try {
    const rootPid = findBrowserRootPid();
    if (!rootPid) throw new Error("Chromium process ID is unavailable");
    let peakBrowserTreeRssKiB = 0;
    const sampleRss = () => {
      peakBrowserTreeRssKiB = Math.max(
        peakBrowserTreeRssKiB,
        browserTreeRssKiB(rootPid),
      );
    };
    monitor = setInterval(sampleRss, 250);
    const runs = [];
    const response = await fetch(`${baseUrl}/api/v1/executions?limit=1`);
    if (!response.ok) throw new Error("Execution API request failed");
    const { items } = await response.json();
    if (!items?.length) throw new Error("No execution is available to inspect");

    for (let index = 0; index < 7; index += 1) {
      const context = await browser.newContext({
        viewport: { width: 1440, height: 1000 },
      });
      const page = await context.newPage();
      const startedAt = Date.now();
      const pageResponse = await page.goto(
        `${baseUrl}/executions/${encodeURIComponent(executionId)}`,
        { waitUntil: "networkidle", timeout: 30_000 },
      );
      if (!pageResponse?.ok()) throw new Error("Execution report request failed");
      await page.waitForFunction(
        (count) => document.body.innerText.includes(`of ${count} fills`),
        expectedFillCount,
        { timeout: 10_000 },
      );
      await page.waitForTimeout(500);
      const metrics = await page.evaluate(() => {
        const navigation = performance.getEntriesByType("navigation")[0];
        const paint = performance.getEntriesByName("first-contentful-paint")[0];
        return {
          domContentLoadedMs: navigation.domContentLoadedEventEnd,
          loadMs: navigation.loadEventEnd,
          firstContentfulPaintMs: paint?.startTime ?? null,
          javascriptHeapBytes: performance.memory?.usedJSHeapSize ?? null,
          domNodes: document.getElementsByTagName("*").length,
        };
      });
      runs.push({
        elapsedMs: Date.now() - startedAt,
        ...metrics,
      });
      sampleRss();
      await context.close();
    }

    const summaries = Object.fromEntries(
      Object.keys(runs[0])
        .filter((key) => key !== "elapsedMs")
        .map((key) => [key, median(runs.map((run) => run[key]))]),
    );
    console.log(
      JSON.stringify(
        {
          browser: browser.version(),
          viewport: "1440x1000",
          runs: runs.length,
          summaries,
          peakBrowserTreeRssKiB,
          rssSamplingIntervalMs: 250,
        },
        null,
        2,
      ),
    );
  } finally {
    if (monitor) clearInterval(monitor);
    await browser.close();
  }
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
