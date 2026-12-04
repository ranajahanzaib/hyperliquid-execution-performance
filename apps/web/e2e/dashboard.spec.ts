import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";

test("overview keeps data state explicit and filters remain usable", async ({
  page,
}) => {
  await page.goto("/");
  await expect(
    page.getByRole("heading", { name: "Execution overview" }),
  ).toBeVisible();
  await expect(page.locator(".system-status")).toContainText(
    /SYSTEM READY|DATA INGESTED|AWAITING DATA/,
  );
  await page.getByLabel("MARKET").selectOption("all");
  await page.getByLabel("PERIOD").selectOption("90d");
  await page.getByRole("textbox", { name: "Search executions" }).fill("BTC");
  await page.getByRole("button", { name: "Reset" }).click();
  await expect(
    page.getByRole("textbox", { name: "Search executions" }),
  ).toHaveValue("");
  await expect(page.getByLabel("PERIOD")).toHaveValue("30d");
  const rows = page.getByRole("table").locator("tbody tr");
  if ((await rows.count()) === 0) {
    await expect(
      page.getByText(
        /No reconstructed executions available|No executions match these filters/,
      ),
    ).toBeVisible();
  } else {
    await expect(rows.first()).toBeVisible();
  }
});

test("navigation and data observatory work at a mobile viewport", async ({
  page,
}) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/");
  await page.getByRole("button", { name: "Open navigation" }).click();
  await page.getByRole("link", { name: "Data observatory" }).click();
  await expect(
    page.getByRole("heading", { name: "Data observatory" }),
  ).toBeVisible();
  await expect(
    page.getByText("Imported partitions", { exact: true }),
  ).toBeVisible();
});

test("execution explorer pages server results and opens a source-backed report when data is available", async ({
  page,
}) => {
  await page.goto("/executions");
  await expect(
    page.getByRole("heading", { name: "Execution explorer" }),
  ).toBeVisible();
  const rows = page.getByRole("table").locator("tbody tr");
  if ((await rows.count()) === 0) {
    await expect(
      page.getByText(
        /No reconstructed executions available|Analytical API unavailable/,
      ),
    ).toBeVisible();
    return;
  }
  const nextPage = page.getByRole("button", { name: "Next executions" });
  if (await nextPage.isEnabled()) {
    await nextPage.click();
    await expect(page.getByText(/2 \/ \d+/)).toBeVisible();
  }
  await page
    .getByRole("link", { name: /Open .* execution 1/ })
    .first()
    .click();
  await expect(
    page.getByRole("heading", { name: "Execution report" }),
  ).toBeVisible();
  await expect(page.getByText("Child fill detail")).toBeVisible();
});

test("dashboard shell has no automated WCAG 2.2 AA violations in the empty state", async ({
  page,
}) => {
  await page.goto("/");
  const results = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"])
    .analyze();
  expect(results.violations).toEqual([]);
});
