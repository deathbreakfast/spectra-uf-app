import {
  test,
  expect,
  seedAuth,
  waitForHydrated,
  openEventExplore,
  selectEventView,
  pickWindow,
  expectPermissionDenied,
  expectGridHasRows,
  expectEventChartHasData,
  expectEventChartEmpty,
  expectNoOverlappingLabels,
  fillGroupBy,
  ORDERS_TABLE,
} from "./fixtures";
import type { Page } from "@playwright/test";

/** Parses the total from a DataTable footer such as "51–100 of 1,234". */
function paginationTotal(text: string): number {
  const match = text.match(/of\s+([\d,]+)/);
  return match ? Number(match[1].replace(/,/g, "")) : 0;
}

function exploreLink(table: string, query = ""): string {
  return `/spectra/schema/${encodeURIComponent(table)}/explore${query ? `?${query}` : ""}`;
}

async function openLink(page: Page, href: string) {
  await page.goto(href, { waitUntil: "domcontentloaded" });
  await waitForHydrated(page);
  await expect(page.getByTestId("spectra-event-explore-panel")).toBeVisible({
    timeout: 60_000,
  });
}

/** Opens Add filter and picks a field. */
async function startFilter(page: Page, field: string) {
  await page.getByTestId("spectra-event-add-filter").getByRole("button").click();
  const select = page.getByTestId("spectra-add-filter-field").locator("select");
  await expect(select).toBeVisible({ timeout: 60_000 });
  await select.selectOption(field);
}

test.describe("pw-spectra-event-explore", () => {
  test("pw-spectra-event-explore-toolbar-across-the-top-happy", async ({ page }) => {
    const seeded = await seedAuth(page, "admin");
    await page.setViewportSize({ width: 1280, height: 800 });
    await openEventExplore(page, seeded.fixtures.event_table);
    const toolbar = page.getByTestId("spectra-event-toolbar");
    const results = page.getByTestId("spectra-event-explore-results");
    await expect(toolbar).toBeVisible({ timeout: 60_000 });
    await expectGridHasRows(page, 1);
    const t = await toolbar.boundingBox();
    const r = await results.boundingBox();
    expect(t).toBeTruthy();
    expect(r).toBeTruthy();
    // One toolbar across the top, results at full width below it.
    expect(r!.y).toBeGreaterThanOrEqual(t!.y + t!.height - 1);
    expect(Math.abs(r!.width - t!.width)).toBeLessThan(24);
    // No apply buttons: every change applies at once.
    await expect(page.getByRole("button", { name: /^(See|Show rows)$/ })).toHaveCount(0);
    await expect(page.getByTestId("spectra-event-explore-title")).toContainText(
      seeded.fixtures.event_table,
    );
    await expect(
      page.getByTestId("spectra-event-build-query").getByRole("link", {
        name: "Build a query from this table",
      }),
    ).toHaveAttribute(
      "href",
      `/spectra/query/new?table=${seeded.fixtures.event_table}`,
    );
  });

  test("pw-spectra-event-explore-narrow-wraps-happy", async ({ page }) => {
    const seeded = await seedAuth(page, "admin");
    await page.setViewportSize({ width: 480, height: 900 });
    await openEventExplore(page, seeded.fixtures.event_table);
    const toolbar = page.getByTestId("spectra-event-toolbar");
    await expect(toolbar).toBeVisible({ timeout: 60_000 });
    const box = await toolbar.boundingBox();
    expect(box!.x + box!.width).toBeLessThanOrEqual(480 + 1);
  });

  test("pw-spectra-event-chart-has-no-table-chrome-happy", async ({ page }) => {
    const seeded = await seedAuth(page, "admin");
    await openEventExplore(page, seeded.fixtures.event_table);
    await selectEventView(page, "Time series");
    await expectEventChartHasData(page, "time_series", { minTotal: 3 });
    // Charts render alone: no grid, no grid toolbar, no column headers.
    await expect(page.getByTestId("spectra-event-data-grid")).toHaveCount(0);
    await expect(page.getByTestId("data-table-toolbar")).toHaveCount(0);
    await expect(page.getByRole("columnheader")).toHaveCount(0);
  });

  test("pw-spectra-event-grid-keeps-columns-and-export-happy", async ({ page }) => {
    const seeded = await seedAuth(page, "admin");
    await openEventExplore(page, seeded.fixtures.event_table);
    await expectGridHasRows(page, 1);
    const grid = page.getByTestId("spectra-event-data-grid");
    await expect(grid.getByTestId("data-table-column-picker-trigger")).toBeVisible();
    await expect(grid.getByTestId("data-table-export-menu")).toBeVisible();
    // Filters live in the explorer toolbar, not in the grid.
    await expect(grid.getByTestId("data-table-quick-search")).toHaveCount(0);
    await expect(grid.getByTestId("data-table-filter-panel-trigger")).toHaveCount(0);
  });

  test("pw-spectra-event-log-empty-table-happy", async ({ page }) => {
    const seeded = await seedAuth(page, "admin", { skipData: true });
    await openLink(page, exploreLink(seeded.fixtures.event_table));
    const grid = page.getByTestId("spectra-event-data-grid");
    await expect(grid).toBeVisible({ timeout: 60_000 });
    await expect(grid.getByRole("columnheader", { name: /message/i })).toBeVisible();
  });

  test("pw-spectra-event-log-seeded-row-happy", async ({ page }) => {
    const seeded = await seedAuth(page, "admin");
    await openLink(page, exploreLink(seeded.fixtures.event_table));
    await expectGridHasRows(page, seeded.fixtures.seeded_event_count);
  });

  test("pw-spectra-event-log-server-paging-happy", async ({ page }) => {
    const seeded = await seedAuth(page, "admin", { bulkEvents: 60 });
    await openLink(page, exploreLink(seeded.fixtures.event_table));
    await expectGridHasRows(page, 50);
    const grid = page.getByTestId("spectra-event-data-grid");
    const range = grid.getByTestId("data-table-pagination-range");
    // The footer total is the server count, so it exceeds the 50-row page.
    await expect
      .poll(async () => paginationTotal(await range.innerText()), { timeout: 60_000 })
      .toBeGreaterThanOrEqual(seeded.fixtures.seeded_event_count + 60);
    await expect(grid.locator("tbody")).toContainText(seeded.fixtures.seed_message);
    const firstRowPage1 = await grid.locator("tbody tr").first().innerText();

    await grid.getByRole("button", { name: "Next page" }).click();
    await expect(range).toContainText(/^\s*51\D/, { timeout: 60_000 });
    await expectGridHasRows(page, 1);
    await expect(grid.locator("tbody tr").first()).not.toHaveText(firstRowPage1);
  });

  test("pw-spectra-event-filter-applies-at-once-happy", async ({ page }) => {
    const seeded = await seedAuth(page, "admin", { bulkEvents: 60 });
    await openEventExplore(page, seeded.fixtures.event_table);
    await expectGridHasRows(page, 50);
    const grid = page.getByTestId("spectra-event-data-grid");
    const range = grid.getByTestId("data-table-pagination-range");
    await expect
      .poll(async () => paginationTotal(await range.innerText()), { timeout: 60_000 })
      .toBeGreaterThan(50);
    const unfiltered = paginationTotal(await range.innerText());

    await startFilter(page, "message");
    await expect(page.getByTestId("spectra-add-filter-op").locator("select")).toHaveValue("eq");
    await page.getByTestId("spectra-add-filter-value").locator("input").fill("Warn severity row");
    await page.getByTestId("spectra-add-filter-submit").getByRole("button").click();

    const filters = page.getByTestId("spectra-event-filters");
    await expect(filters).toContainText("message = Warn severity row");
    await expect(page).toHaveURL(/[?&]f=message(:|%3A)eq(:|%3A)Warn/);
    // The rows re-query on the server with no apply step: every bulk row drops out.
    await expect
      .poll(async () => paginationTotal(await range.innerText()), { timeout: 60_000 })
      .toBeLessThanOrEqual(unfiltered - 60);
    await expect(grid.locator("tbody")).toContainText("Warn severity row");
    await expect(grid.locator("tbody")).not.toContainText("Bulk paging row");

    // Removing the tag clears the filter from the address and the rows.
    await filters.getByRole("button", { name: /Remove filter message/ }).click();
    await expect(page).not.toHaveURL(/[?&]f=/);
    await expect
      .poll(async () => paginationTotal(await range.innerText()), { timeout: 60_000 })
      .toBeGreaterThanOrEqual(unfiltered);
  });

  test("pw-spectra-event-filter-number-needs-a-number-sad", async ({ page }) => {
    await seedAuth(page, "admin");
    await openEventExplore(page, ORDERS_TABLE);
    await startFilter(page, "amount_cents");
    const op = page.getByTestId("spectra-add-filter-op").locator("select");
    await op.selectOption("gt");
    const value = page.getByTestId("spectra-add-filter-value").locator("input");
    const add = page.getByTestId("spectra-add-filter-submit").getByRole("button");
    await value.fill("lots");
    await expect(add).toBeDisabled();
    await value.fill("2000");
    await expect(add).toBeEnabled();
    await add.click();
    await expect(page.getByTestId("spectra-event-filters")).toContainText("amount_cents > 2000");
    await expect(page).toHaveURL(/[?&]f=amount_cents(:|%3A)gt(:|%3A)2000/);
  });

  test("pw-spectra-event-personal-filter-is-presence-only-sad", async ({ page }) => {
    await seedAuth(page, "admin");
    await openEventExplore(page, ORDERS_TABLE);
    await startFilter(page, "customer_email");
    const options = page.getByTestId("spectra-add-filter-op").locator("option");
    await expect(options).toHaveText(["set", "not set"]);
    await expect(page.getByTestId("spectra-add-filter-personal-note")).toContainText(
      "customer_email is personal, so it can only be filtered on whether it is set.",
    );
    await expect(page.getByTestId("spectra-add-filter-value")).toHaveCount(0);
    await page.getByTestId("spectra-add-filter-submit").getByRole("button").click();
    await expect(page.getByTestId("spectra-event-filters")).toContainText("customer_email is set");
    await expect(page).toHaveURL(/[?&]f=customer_email(:|%3A)notempty/);
    await expectGridHasRows(page, 1);
  });

  test("pw-spectra-event-personal-value-link-refused-sad", async ({ page }) => {
    await seedAuth(page, "admin");
    // A hand-written link can't probe a personal field's values either.
    await openLink(
      page,
      exploreLink(ORDERS_TABLE, `f=customer_email:eq:${encodeURIComponent("ines@example.com")}`),
    );
    await expect(
      page.getByText("customer_email is personal, so it can only be filtered on whether it is set"),
    ).toBeVisible({ timeout: 60_000 });
    await expect(page.getByTestId("spectra-event-data-grid")).toHaveCount(0);
  });

  test("pw-spectra-event-masked-column-and-hint-happy", async ({ page }) => {
    await seedAuth(page, "admin");
    await openEventExplore(page, ORDERS_TABLE);
    await expectGridHasRows(page, 1);
    const grid = page.getByTestId("spectra-event-data-grid");
    await expect(grid.getByRole("columnheader", { name: "customer_email (masked)" })).toBeVisible();
    await expect(grid.locator("tbody")).toContainText("***");
    await expect(grid.locator("tbody")).not.toContainText("@example.com");
    await expect(page.getByTestId("spectra-event-masked-hint")).toContainText(
      "customer_email is personal and shows as ***.",
    );
  });

  test("pw-spectra-event-no-personal-fields-no-hint-sad", async ({ page }) => {
    const seeded = await seedAuth(page, "admin");
    await openEventExplore(page, seeded.fixtures.event_table);
    await expectGridHasRows(page, 1);
    await expect(page.getByTestId("spectra-event-masked-hint")).toHaveCount(0);
  });

  test("pw-spectra-event-personal-group-shows-stand-ins-happy", async ({ page }) => {
    await seedAuth(page, "admin");
    await openEventExplore(page, ORDERS_TABLE);
    await selectEventView(page, "Bar");
    const groupBy = page.getByTestId("spectra-event-group-by").locator("select");
    await expect(groupBy.locator("option", { hasText: "customer_email (shown as stand-ins)" }))
      .toHaveCount(1);
    await fillGroupBy(page, "customer_email");
    await expectEventChartHasData(page, "bar", { minTotal: 1, labels: ["Customer 1"] });
    const viewport = page.getByTestId("spectra-event-explore-viewport");
    await expect(viewport).not.toContainText("@example.com");
    await expect(page.getByTestId("spectra-event-masked-hint")).toContainText(
      "customer_email is personal, so its groups show as stand-ins",
    );
  });

  test("pw-spectra-event-group-by-lists-schema-fields-only-sad", async ({ page }) => {
    await seedAuth(page, "admin");
    await openEventExplore(page, ORDERS_TABLE);
    await selectEventView(page, "Pie");
    const values = await page
      .getByTestId("spectra-event-group-by")
      .locator("option")
      .evaluateAll((opts) => opts.map((o) => (o as HTMLOptionElement).value));
    expect(values).toEqual(["", "order_id", "status", "region", "customer_email", "amount_cents"]);
  });

  test("pw-spectra-event-url-round-trip-happy", async ({ page }) => {
    await seedAuth(page, "admin");
    await openEventExplore(page, ORDERS_TABLE);
    await selectEventView(page, "Bar");
    await fillGroupBy(page, "status");
    await pickWindow(page, "6h");
    await startFilter(page, "status");
    await page.getByTestId("spectra-add-filter-value").locator("input").fill("paid");
    await page.getByTestId("spectra-add-filter-submit").getByRole("button").click();
    await expect(page).toHaveURL(/[?&]view=bar(&|$)/);
    await expect(page).toHaveURL(/[?&]group=status(&|$)/);
    await expect(page).toHaveURL(/[?&]window=6h(&|$)/);
    await expect(page).toHaveURL(/[?&]f=status(:|%3A)eq(:|%3A)paid/);

    // The address alone restores every control.
    await page.reload({ waitUntil: "domcontentloaded" });
    await waitForHydrated(page);
    await expect(
      page.getByTestId("spectra-event-view-tabs").getByRole("tab", { name: "Bar", exact: true }),
    ).toHaveAttribute("aria-selected", "true", { timeout: 60_000 });
    await expect(page.getByTestId("spectra-event-group-by").locator("select")).toHaveValue("status");
    await expect(page.getByTestId("spectra-time-window").locator("select")).toHaveValue("6h");
    await expect(page.getByTestId("spectra-event-filters")).toContainText("status = paid");
    await expectEventChartHasData(page, "bar", { minTotal: 1, labels: ["paid"] });
    await expect(page.getByTestId("spectra-event-explore-viewport")).not.toContainText("failed");
  });

  test("pw-spectra-event-custom-window-round-trip-happy", async ({ page }) => {
    const seeded = await seedAuth(page, "admin");
    await openEventExplore(page, seeded.fixtures.event_table);
    await expectGridHasRows(page, 1);
    await pickWindow(page, "custom");
    await expect(page.getByTestId("spectra-time-window-range")).toBeVisible();
    // Custom range pins the window as from/to in the address.
    await expect(page).toHaveURL(/[?&]from=[^&]+&to=|[?&]to=[^&]+&from=/);
    await expect(page).not.toHaveURL(/[?&]window=/);
    await expectGridHasRows(page, 1);

    await page.reload({ waitUntil: "domcontentloaded" });
    await waitForHydrated(page);
    await expect(page.getByTestId("spectra-time-window").locator("select")).toHaveValue("custom", {
      timeout: 60_000,
    });
    await expect(page.getByTestId("spectra-time-window-range")).toBeVisible();
    await expectGridHasRows(page, 1);
  });

  test("pw-spectra-event-view-timeseries-data-happy", async ({ page }) => {
    const seeded = await seedAuth(page, "admin");
    await openEventExplore(page, seeded.fixtures.event_table);
    await selectEventView(page, "Time series");
    await expectEventChartHasData(page, "time_series", { minTotal: 3 });
    await expect(page).toHaveURL(/[?&]view=series(&|$)/);
  });

  test("pw-spectra-event-view-bar-chart-data-happy", async ({ page }) => {
    await seedAuth(page, "admin");
    await openEventExplore(page, ORDERS_TABLE);
    await selectEventView(page, "Bar");
    await fillGroupBy(page, "status");
    await expectEventChartHasData(page, "bar", {
      minTotal: 1,
      labels: ["paid", "failed"],
    });
  });

  test("pw-spectra-event-view-pie-chart-data-happy", async ({ page }) => {
    await seedAuth(page, "admin");
    await openEventExplore(page, ORDERS_TABLE);
    await selectEventView(page, "Pie");
    await fillGroupBy(page, "region");
    // Pie marks use values, not band tick labels — assert data via headline + SVG marks.
    await expectEventChartHasData(page, "pie", { minTotal: 1 });
  });

  test("pw-spectra-event-aggregate-sum-data-happy", async ({ page }) => {
    await seedAuth(page, "admin");
    await openEventExplore(page, ORDERS_TABLE);
    await selectEventView(page, "Time series");
    const measure = page.getByTestId("spectra-event-measure").locator("select");
    await expect(measure.locator("option")).toHaveText(["Count", "Sum of amount_cents"]);
    await measure.selectOption("sum:amount_cents");
    await expect(page).toHaveURL(/[?&]measure=sum(:|%3A)amount_cents(&|$)/);
    // The seeded orders sum to 8000 cents.
    await expectEventChartHasData(page, "time_series", { minTotal: 8000 });
  });

  test("pw-spectra-event-view-pie-need-groupby-sad", async ({ page }) => {
    const seeded = await seedAuth(page, "admin");
    await openEventExplore(page, seeded.fixtures.event_table);
    await selectEventView(page, "Pie");
    await expectEventChartEmpty(page, "need_group_by");
  });

  test("pw-spectra-event-view-bar-need-groupby-sad", async ({ page }) => {
    const seeded = await seedAuth(page, "admin");
    await openEventExplore(page, seeded.fixtures.event_table);
    await selectEventView(page, "Bar");
    await expectEventChartEmpty(page, "need_group_by");
  });

  test("pw-spectra-event-view-timeseries-empty-table-sad", async ({ page }) => {
    const seeded = await seedAuth(page, "admin", { skipData: true });
    await openLink(page, exploreLink(seeded.fixtures.empty_event_table));
    await selectEventView(page, "Time series");
    await expectEventChartEmpty(page, "no_series");
  });

  test("pw-spectra-event-explore-permission-denied-sad", async ({ page }) => {
    const seeded = await seedAuth(page, "admin_noperms");
    await openLink(page, exploreLink(seeded.fixtures.event_table));
    await expectPermissionDenied(page);
  });

  test("pw-spectra-event-chart-stat-row-gap-happy", async ({ page }) => {
    const seeded = await seedAuth(page, "admin");
    await page.setViewportSize({ width: 1280, height: 800 });
    await openEventExplore(page, seeded.fixtures.event_table);
    await selectEventView(page, "Time series");
    await expectEventChartHasData(page, "time_series", { minTotal: 3 });
    const stats = page.getByTestId("spectra-event-headline-stats");
    const chart = page.getByTestId("spectra-event-time-series-chart");
    const [statsBox, chartBox] = await Promise.all([stats.boundingBox(), chart.boundingBox()]);
    expect(statsBox).toBeTruthy();
    expect(chartBox).toBeTruthy();
    // Chart sits below the stat cards with a real gap, not flush against them.
    const gap = chartBox!.y - (statsBox!.y + statsBox!.height);
    expect(gap).toBeGreaterThan(4);
  });

  test("pw-spectra-event-chart-fills-container-happy", async ({ page }) => {
    const seeded = await seedAuth(page, "admin");
    await openEventExplore(page, seeded.fixtures.event_table);
    await selectEventView(page, "Time series");
    await expectEventChartHasData(page, "time_series", { minTotal: 3 });
    const chartHost = page.getByTestId("spectra-event-time-series-chart").locator("svg.orb-chart-svg");

    await page.setViewportSize({ width: 1400, height: 900 });
    await expect
      .poll(async () => (await chartHost.boundingBox())?.width ?? 0, { timeout: 15_000 })
      .toBeGreaterThan(0);
    const wideBox = await chartHost.boundingBox();

    await page.setViewportSize({ width: 760, height: 900 });
    await expect
      .poll(async () => (await chartHost.boundingBox())?.width ?? 0, { timeout: 15_000 })
      .toBeLessThan(wideBox!.width);
  });

  test("pw-spectra-event-view-timeseries-dense-buckets-no-overlap-happy", async ({ page }) => {
    const seeded = await seedAuth(page, "admin");
    await openEventExplore(page, seeded.fixtures.event_table);
    await selectEventView(page, "Time series");
    // One-minute buckets over the default hour: the dense case that used to draw every
    // tick label horizontal and full width.
    const bucket = page.getByTestId("spectra-event-bucket").locator("select");
    await bucket.selectOption("60");
    await expect(page).toHaveURL(/[?&]bucket=1m(&|$)/);
    await expectEventChartHasData(page, "time_series", { minTotal: 3 });
    const chart = page.getByTestId("spectra-event-time-series-chart");
    await expect
      .poll(async () => chart.locator(".orb-axis-tick-label").count(), { timeout: 15_000 })
      .toBeGreaterThan(4);
    await expectNoOverlappingLabels(chart);
  });

  test("pw-spectra-event-link-bucket-outside-the-list-stays-sad", async ({ page }) => {
    const seeded = await seedAuth(page, "admin");
    // A link may carry a width the Select doesn't offer; it still shows and applies.
    await openLink(page, exploreLink(seeded.fixtures.event_table, "view=series&bucket=150s"));
    const bucket = page.getByTestId("spectra-event-bucket").locator("select");
    await expect(bucket).toHaveValue("150", { timeout: 60_000 });
    await expect(bucket.locator("option:checked")).toHaveText("150 seconds");
    await expectEventChartHasData(page, "time_series", { minTotal: 3 });
  });
});
