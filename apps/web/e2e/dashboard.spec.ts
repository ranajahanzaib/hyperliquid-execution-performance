import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";

const firstId = "hyperliquid:0xabc:BTC:7";
const pages = [
  ["/", "Execution overview"],
  ["/executions", "Execution explorer"],
  [`/executions/${firstId}`, "Execution report"],
  ["/markets", "Market intelligence"],
  ["/markets/BTC", "Market details"],
  ["/cost-analysis", "Cost analysis"],
  ["/costs", "Cost analysis"],
  ["/replay", "Execution replay"],
  ["/compare", "Comparison Lab"],
  ["/markouts", "Markout analysis"],
  ["/research", "Research Lab"],
  ["/data", "Data observatory"],
  ["/methodology", "Methodology"],
  ["/settings", "Workspace settings"],
] as const;

const populatedHeadings: Record<string, string> = {
  "/replay": "Observed child fills",
  "/compare": "Benchmark comparison",
  "/markouts": "Markout coverage",
};

async function readyPage(page: import("@playwright/test").Page, path: string, heading: string) {
  await page.goto(path);
  await expect(page.getByRole("heading", { name: heading, exact: true, level: 1 })).toBeVisible();
  await expect(page.locator(".system-status")).toHaveText("SYSTEM READY");
  if (path === "/") await expect(page.locator(".chart-plot canvas").first()).toBeVisible();
  if (path.startsWith("/executions/")) await expect(page.locator(".report-chart-panel canvas").first()).toBeVisible();
  if (populatedHeadings[path]) {
    await expect(page.getByRole("heading", { name: populatedHeadings[path], exact: true })).toBeVisible();
  }
}

test("dashboard to report, fill inspection and export", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("heading", { name: "Execution overview" })).toBeVisible();
  await expect(page.locator(".system-status")).toHaveText("SYSTEM READY");
  await page.getByLabel("MARKET", { exact: true }).selectOption("BTC");
  await page.getByRole("textbox", { name: "Search executions" }).fill("BTC");
  await expect(page.getByRole("link", { name: /Open BTC execution/ }).first()).toBeVisible();
  await page.getByRole("link", { name: /^Executions(?:\s|$)/ }).click();
  await expect(page.getByRole("heading", { name: "Execution explorer" })).toBeVisible();
  await page.getByLabel("MARKET", { exact: true }).selectOption("BTC");
  await page.getByRole("textbox", { name: "Search executions" }).fill("BTC");
  const row = page.getByRole("row", { name: /BTC/ }).first();
  await expect(row).toBeVisible();
  await row.click();
  await page.getByRole("link", { name: "Full report" }).click();
  await expect(page.getByRole("heading", { name: "Execution report" })).toBeVisible();
  const fill = page.locator(".report-fills tbody tr").first();
  await expect(fill).toBeVisible();
  await fill.focus();
  await page.keyboard.press("Enter");
  await expect(fill).toHaveAttribute("aria-selected", "true");
  await page.getByRole("link", { name: "Back to executions" }).click();
  await expect(page.getByRole("heading", { name: "Execution explorer" })).toBeVisible();
  const downloadPromise = page.waitForEvent("download");
  await page.getByRole("button", { name: "Export page" }).click();
  const download = await downloadPromise;
  expect(download.suggestedFilename()).toMatch(/\.csv$/);
  const stream = await download.createReadStream();
  const chunks: Buffer[] = [];
  for await (const chunk of stream) chunks.push(Buffer.from(chunk));
  const csv = Buffer.concat(chunks).toString();
  expect(csv).toContain("BTC");
  expect(csv.split("\n").filter(Boolean).length).toBeGreaterThan(1);
});

test("replay controls reveal fills in event time", async ({ page }) => {
  await page.goto("/replay");
  await expect(page.getByRole("heading", { name: "Execution replay" })).toBeVisible();
  const fills = page.locator(".primary-table tbody tr");
  await expect(fills).toHaveCount(1);
  await page.getByRole("button", { name: "Next event" }).click();
  await page.getByRole("button", { name: "Next event" }).click();
  await expect(fills).toHaveCount(2);
  await page.getByRole("button", { name: "Previous event" }).click();
  await expect(fills).toHaveCount(1);
  await page.getByLabel("Replay timeline").fill("120000");
  await expect(fills).toHaveCount(2);
  await page.getByRole("button", { name: "Restart" }).click();
  await expect(fills).toHaveCount(1);
  await page.getByLabel("Speed").selectOption("10");
  await page.getByRole("button", { name: "Play", exact: true }).click();
  await expect(page.getByRole("button", { name: "Pause" })).toBeVisible();
  await page.getByRole("button", { name: "Pause" }).click();
  await expect(page.getByRole("button", { name: "Play", exact: true })).toBeVisible();
});

test("comparison selects executions and historical cohorts", async ({ page }) => {
  await page.goto("/compare");
  await expect(page.getByRole("heading", { name: "Benchmark comparison" })).toBeVisible();
  await page.getByRole("button", { name: /Remove hyperliquid:0xabc:ETH:8/ }).click();
  await expect(page.getByText("Select at least two executions.")).toBeVisible();
  await page.getByRole("checkbox", { name: /BTC.*sell/ }).check();
  await expect(page.getByRole("heading", { name: "Normalized execution progress" })).toBeVisible();
  await page.getByLabel("Compare by").selectOption("cohorts");
  const cohort = page.getByRole("group", { name: "Cohort A" });
  await cohort.getByLabel("Market").fill("BTC");
  await cohort.getByRole("button", { name: "Apply filters" }).click();
  await expect(page.getByRole("heading", { name: "Benchmark comparison" })).toBeVisible();
  await expect(page.getByText("Cohort A", { exact: true }).first()).toBeVisible();
});

for (const [path, heading] of pages) {
  for (const width of [1920, 390]) {
    test(`WCAG 2.2 AA · ${path} · ${width}px`, async ({ page }) => {
      await page.setViewportSize({ width, height: 900 });
      await readyPage(page, path, heading);
      if (width === 390) {
        await page.getByRole("button", { name: "Open navigation" }).click();
        await expect(page.getByRole("navigation", { name: "Primary navigation" })).toBeVisible();
        await page.getByRole("button", { name: "Close navigation" }).first().click();
      }
      const results = await new AxeBuilder({ page })
        .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"])
        .analyze();
      expect(results.violations).toEqual([]);
    });
  }

  for (const width of [1920, 1440, 1280, 1024, 768, 390]) {
    test(`responsive screenshot · ${path} · ${width}px`, async ({ page }, testInfo) => {
      await page.setViewportSize({ width, height: width === 390 ? 844 : 900 });
      await readyPage(page, path, heading);
      await page.evaluate(() => document.fonts.ready);
      const dimensions = await page.evaluate(() => ({
        viewport: document.documentElement.clientWidth,
        content: document.documentElement.scrollWidth,
        overflowing: [...document.querySelectorAll("body *")].filter(el => {
          const rect = el.getBoundingClientRect();
          if (rect.right <= document.documentElement.clientWidth + 1 || rect.width === 0) return false;
          for (let parent = el.parentElement; parent && parent !== document.body; parent = parent.parentElement) {
            if (["auto", "scroll", "hidden", "clip"].includes(getComputedStyle(parent).overflowX)) return false;
          }
          return true;
        }).slice(0, 12).map(el => `${el.tagName}.${el.className}`),
      }));
      expect(dimensions.content, JSON.stringify(dimensions.overflowing)).toBeLessThanOrEqual(dimensions.viewport + 1);
      const screenshot = testInfo.outputPath("responsive.png");
      await page.screenshot({ path: screenshot, fullPage: true, animations: "disabled" });
      await testInfo.attach("responsive screenshot", { path: screenshot, contentType: "image/png" });
    });
  }
}
