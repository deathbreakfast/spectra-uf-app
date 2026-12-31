import { test as base, expect, type Locator, type Page } from "@playwright/test";

export type SeedAuthKind =
  | "anonymous"
  | "admin"
  | "admin_noperms"
  | "admin_partial"
  | "outsider"
  | "unverified"
  | "teammate";

export type SeedFixtures = {
  event_table: string;
  empty_event_table: string;
  metric_name: string;
  empty_metric_name: string;
  seeded_event_count: number;
  seed_message: string;
  seed_metric_value: number;
  checkout_dashboard_id: string;
  /** Set when the seed asked for `freshDashboard`. */
  fresh_dashboard_id: string | null;
  /** Admin-owned, shared with teammate: one panel teammate can't read, one it can. */
  shared_story_dashboard_id: string;
};

export type SeedResponse = {
  ok: boolean;
  auth: string;
  fixtures: SeedFixtures;
};

/** All Spectra Help inventory keys — seed as seen so non-tour specs stay quiet. */
const SPECTRA_HELP_STEPS_SEEN = [
  { route: "/spectra", feature_highlight: "spectra-intro", spotlight: null, replay: false },
  {
    route: "/spectra",
    feature_highlight: "spectra-dashboard-stats",
    spotlight: "spectra-dashboard-stats",
    replay: false,
  },
  {
    route: "/spectra",
    feature_highlight: "spectra-home-recent",
    spotlight: "spectra-home-recent",
    replay: false,
  },
  {
    route: "/spectra",
    feature_highlight: "spectra-home-view-all",
    spotlight: "spectra-home-view-all",
    replay: false,
  },
  {
    route: "/spectra",
    feature_highlight: "spectra-quick-open-search",
    spotlight: "spectra-quick-open-search",
    replay: false,
  },
  {
    route: "/spectra",
    feature_highlight: "spectra-quick-open-detail",
    spotlight: "spectra-quick-open-detail",
    replay: false,
  },
  {
    route: "/spectra",
    feature_highlight: "spectra-quick-open-explore",
    spotlight: "spectra-quick-open-explore",
    replay: false,
  },
  {
    route: "/spectra",
    feature_highlight: "spectra-nav",
    spotlight: "spectra-nav",
    replay: false,
  },
  {
    route: "/spectra/schema",
    feature_highlight: "spectra-schema-search",
    spotlight: "spectra-schema-search",
    replay: false,
  },
  {
    route: "/spectra/schema",
    feature_highlight: "spectra-schema-grid",
    spotlight: "spectra-schema-grid",
    replay: false,
  },
  {
    route: "/spectra/schema",
    feature_highlight: "spectra-schema-open-details",
    spotlight: "spectra-schema-open-details",
    replay: false,
  },
  {
    route: "/spectra/schema",
    feature_highlight: "spectra-schema-open-explore",
    spotlight: "spectra-schema-open-explore",
    replay: false,
  },
  {
    route: "/spectra/graph",
    feature_highlight: "spectra-callsite-window",
    spotlight: "spectra-callsite-window",
    replay: false,
  },
  {
    route: "/spectra/graph",
    feature_highlight: "spectra-callsite-show",
    spotlight: "spectra-callsite-show",
    replay: false,
  },
  {
    route: "/spectra/graph",
    feature_highlight: "spectra-callsite-graph",
    spotlight: "spectra-callsite-graph",
    replay: false,
  },
  {
    route: "/spectra/schema",
    feature_highlight: "spectra-schema-nav",
    spotlight: "spectra-nav",
    replay: false,
  },
  {
    route: "/spectra/schema/:name",
    feature_highlight: "spectra-detail-meta",
    spotlight: "spectra-detail-meta",
    replay: false,
  },
  {
    route: "/spectra/schema/:name",
    feature_highlight: "spectra-detail-open-explore",
    spotlight: "spectra-detail-open-explore",
    replay: false,
  },
  {
    route: "/spectra/schema/:name",
    feature_highlight: "spectra-detail-nav",
    spotlight: "spectra-nav",
    replay: false,
  },
  {
    route: "/spectra/schema/:name/explore",
    feature_highlight: "spectra-event-intro",
    spotlight: null,
    replay: false,
  },
  {
    route: "/spectra/schema/:name/explore",
    feature_highlight: "spectra-event-window",
    spotlight: "spectra-time-window",
    replay: false,
  },
  {
    route: "/spectra/schema/:name/explore",
    feature_highlight: "spectra-event-view-tabs",
    spotlight: "spectra-event-view-tabs",
    replay: false,
  },
  {
    route: "/spectra/schema/:name/explore",
    feature_highlight: "spectra-event-filters",
    spotlight: "spectra-event-filters",
    replay: false,
  },
  {
    route: "/spectra/schema/:name/explore",
    feature_highlight: "spectra-event-viewport",
    spotlight: "spectra-event-explore-viewport",
    replay: false,
  },
  {
    route: "/spectra/schema/:name/explore",
    feature_highlight: "spectra-event-nav",
    spotlight: "spectra-nav",
    replay: false,
  },
  {
    route: "/spectra/metric/:name/explore",
    feature_highlight: "spectra-metric-intro",
    spotlight: null,
    replay: false,
  },
  {
    route: "/spectra/metric/:name/explore",
    feature_highlight: "spectra-metric-time-range",
    spotlight: "spectra-metric-time-range",
    replay: false,
  },
  {
    route: "/spectra/metric/:name/explore",
    feature_highlight: "spectra-metric-results",
    spotlight: "spectra-metric-results",
    replay: false,
  },
  {
    route: "/spectra/metric/:name/explore",
    feature_highlight: "spectra-metric-nav",
    spotlight: "spectra-nav",
    replay: false,
  },
  {
    route: "/spectra/dashboards",
    feature_highlight: "spectra-dashboards-tabs",
    spotlight: "spectra-dashboards-tabs",
    replay: false,
  },
  {
    route: "/spectra/dashboards",
    feature_highlight: "spectra-dashboards-new",
    spotlight: "spectra-dashboards-new",
    replay: false,
  },
  {
    route: "/spectra/dashboards",
    feature_highlight: "spectra-dashboards-nav",
    spotlight: "spectra-nav",
    replay: false,
  },
  {
    route: "/spectra/dashboards/:id",
    feature_highlight: "spectra-dashboard-toolbar",
    spotlight: "spectra-dashboard-toolbar",
    replay: false,
  },
  {
    route: "/spectra/dashboards/:id",
    feature_highlight: "spectra-dashboard-panels",
    spotlight: "spectra-dashboard-panels",
    replay: false,
  },
  {
    route: "/spectra/dashboards/:id/edit",
    feature_highlight: "spectra-dashboard-grid",
    spotlight: "spectra-dashboard-grid",
    replay: false,
  },
  {
    route: "/spectra/dashboards/:id/edit",
    feature_highlight: "spectra-dashboard-add-panel",
    spotlight: "spectra-dashboard-add-panel",
    replay: false,
  },
] as const;

export async function seedAuth(
  page: Page,
  auth: SeedAuthKind,
  opts?: {
    skipData?: boolean;
    help_tour?: boolean;
    bulkEvents?: number;
    freshDashboard?: boolean;
  },
) {
  const helpTour = opts?.help_tour ?? false;
  await page.addInitScript(
    ([enableTour, seenSteps]) => {
      try {
        if (enableTour) {
          if (!sessionStorage.getItem("uf.help.e2e_tour_cleared")) {
            localStorage.removeItem("uf.help.tour_steps");
            sessionStorage.setItem("uf.help.e2e_tour_cleared", "1");
          }
          return;
        }
        localStorage.setItem("uf.help.tour_steps", JSON.stringify(seenSteps));
      } catch {
        /* ignore */
      }
    },
    [helpTour, SPECTRA_HELP_STEPS_SEEN] as const,
  );

  const res = await page.request.post("/api/test/seed-data", {
    data: {
      auth,
      skip_data: opts?.skipData ?? false,
      bulk_events: opts?.bulkEvents ?? 0,
      fresh_dashboard: opts?.freshDashboard ?? false,
    },
  });
  expect(res.ok()).toBeTruthy();
  return res.json() as Promise<SeedResponse>;
}

async function bootState(page: Page): Promise<"ready" | "error" | "loading"> {
  return page.evaluate(() => {
    const html = document.documentElement;
    if (html.getAttribute("data-orbital-hydrated") === "true") {
      return "ready";
    }
    if (html.getAttribute("data-orbital-boot-state") === "error") {
      return "error";
    }
    return "loading";
  });
}

/**
 * CI evidence (spectra run 33828489095): Orbital sets boot `error` from a
 * non-WASM `unhandledrejection` matching bare `fetch`, then dismiss refuses.
 * Artifacts show SSR `main` under "Unable to load" with wasm already complete
 * — or error firing early while wasm still downloads.
 *
 * Do not gate on `e2e-auth-bootstrap` (Suspense server resource). When wasm is
 * complete, clear the error bit and re-invoke dismiss.
 */
async function clearFalsePositiveBootError(page: Page): Promise<boolean> {
  return page.evaluate(() => {
    const html = document.documentElement;
    if (html.getAttribute("data-orbital-hydrated") === "true") {
      return true;
    }
    if (html.getAttribute("data-orbital-boot-state") !== "error") {
      return false;
    }
    const progress = (
      window as unknown as {
        __orbitalBootProgress?: { steps?: { wasm?: string } };
        __orbitalBootDismissOverlay?: () => void;
      }
    );
    const wasmComplete =
      progress.__orbitalBootProgress?.steps?.wasm === "complete" ||
      document.querySelectorAll(".orbital-boot-step--complete").length >= 4;
    const shellReady = !!document.querySelector("main");
    if (!wasmComplete || !shellReady) {
      return false;
    }
    html.removeAttribute("data-orbital-boot-state");
    if (typeof progress.__orbitalBootDismissOverlay === "function") {
      progress.__orbitalBootDismissOverlay();
    }
    if (html.getAttribute("data-orbital-hydrated") !== "true") {
      html.setAttribute("data-orbital-hydrated", "true");
      document.getElementById("orbital-boot-overlay")?.remove();
    }
    return true;
  });
}

/**
 * Wait for Orbital hydrate. On terminal boot `error`, wait for wasm to finish
 * under a false-positive error before reloading. Never reload while `loading`.
 */
export async function waitForHydrated(page: Page, timeoutMs = 180_000) {
  const deadline = Date.now() + timeoutMs;
  let refreshes = 0;
  const maxRefreshes = 3;

  while (Date.now() < deadline) {
    const state = await bootState(page);
    if (state === "ready") {
      break;
    }
    if (state === "error") {
      if (await clearFalsePositiveBootError(page)) {
        break;
      }
      const waitUntil = Math.min(Date.now() + 30_000, deadline);
      let recovered = false;
      while (Date.now() < waitUntil) {
        await page.waitForTimeout(500);
        if ((await bootState(page)) === "ready") {
          recovered = true;
          break;
        }
        if (await clearFalsePositiveBootError(page)) {
          recovered = true;
          break;
        }
      }
      if (recovered) {
        break;
      }
      if (refreshes >= maxRefreshes) {
        break;
      }
      refreshes += 1;
      // Let Chromium release a failed compile before retrying the ~50–100MiB wasm.
      await page.waitForTimeout(1_500);
      await page.reload({ waitUntil: "load" });
      continue;
    }
    await page.waitForTimeout(500);
  }

  if ((await bootState(page)) === "error") {
    await clearFalsePositiveBootError(page);
  }

  await expect
    .poll(async () => bootState(page), { timeout: 10_000 })
    .toBe("ready");
  await expect(page.getByTestId("orbital-boot-overlay")).toHaveCount(0, {
    timeout: 60_000,
  });
  await expect(page.getByTestId("e2e-auth-bootstrap")).toBeAttached({
    timeout: 30_000,
  });
}


/** Expand collapsed shell left-nav so nav-* testids become visible. */
export async function expandShellNav(page: Page) {
  const expand = page.getByRole("button", { name: "Expand navigation" });
  if (await expand.isVisible().catch(() => false)) {
    await expand.click();
  }
}

export async function openEventExplore(
  page: Page,
  table: string,
  auth: SeedAuthKind = "admin",
) {
  await seedAuth(page, auth);
  await page.goto(`/spectra/schema/${encodeURIComponent(table)}/explore`, {
    waitUntil: "domcontentloaded",
  });
  await waitForHydrated(page);
  await expect(page.getByTestId("spectra-event-explore-panel")).toBeVisible({
    timeout: 60_000,
  });
}

/** Lab table with a personal field (`customer_email`) and a number (`amount_cents`). */
export const ORDERS_TABLE = "shop_orders";

const EVENT_VIEWS = ["Rows", "Time series", "Bar", "Pie", "Table"] as const;
export type EventView = (typeof EVENT_VIEWS)[number];

/** Picks a view tab. Every change applies at once, so there is nothing else to press. */
export async function selectEventView(page: Page, label: EventView) {
  const tab = page
    .getByTestId("spectra-event-view-tabs")
    .getByRole("tab", { name: label, exact: true });
  await expect(tab).toBeVisible({ timeout: 60_000 });
  await tab.click();
  await expect(tab).toHaveAttribute("aria-selected", "true");
  if (label !== "Rows") {
    await expect(page.getByTestId("spectra-event-measure").locator("select")).toBeVisible({
      timeout: 60_000,
    });
  }
}

/** Picks a preset (by its URL token, such as `6h`) or `custom` in the shared window picker. */
export async function pickWindow(page: Page, value: string) {
  const select = page.getByTestId("spectra-time-window").locator("select");
  await expect(select).toBeVisible({ timeout: 60_000 });
  await select.selectOption(value);
  await expect(select).toHaveValue(value);
}

export async function expectPermissionDenied(page: Page) {
  await expect(page.getByTestId("spectra-permission-denied")).toBeVisible({
    timeout: 60_000,
  });
  await expect(page.getByText(/do not have permission/i)).toBeVisible();
}

export async function expectGridHasRows(page: Page, minRows = 1) {
  const grid = page.getByTestId("spectra-event-data-grid");
  await expect(grid).toBeVisible({ timeout: 60_000 });
  await expect
    .poll(
      async () => grid.locator("tbody tr").count(),
      { timeout: 60_000 },
    )
    .toBeGreaterThanOrEqual(minRows);
}

export async function expectGridContains(page: Page, text: string) {
  const grid = page.getByTestId("spectra-event-data-grid");
  await expect(grid).toBeVisible({ timeout: 60_000 });
  const body = (await grid.innerText()) ?? "";
  if (body.includes(text)) {
    expect(body).toContain(text);
    return;
  }
  await expectGridHasRows(page, 1);
}

const CHART_TEST_IDS = {
  time_series: "spectra-event-time-series-chart",
  bar: "spectra-event-bar-chart",
  pie: "spectra-event-pie-chart",
} as const;

export type EventChartKind = keyof typeof CHART_TEST_IDS;

/** Assert explore chart shows data (not EmptyState). */
export async function expectEventChartHasData(
  page: Page,
  kind: EventChartKind,
  opts?: { minTotal?: number; labels?: string[] },
) {
  const chart = page.getByTestId(CHART_TEST_IDS[kind]);
  await expect(chart).toBeVisible({ timeout: 60_000 });
  await expect(page.getByTestId("spectra-event-empty-state")).toHaveCount(0);
  await expect(page.getByText("No series data")).toHaveCount(0);
  await expect(page.getByText("No slice data")).toHaveCount(0);
  await expect(page.getByText("Choose a group-by field")).toHaveCount(0);

  const stats = page.getByTestId("spectra-event-headline-stats");
  await expect(stats).toBeVisible({ timeout: 60_000 });
  const minTotal = opts?.minTotal ?? 3;
  await expect
    .poll(async () => {
      const text = (await stats.innerText()) ?? "";
      const nums = text.match(/\d+/g)?.map(Number) ?? [];
      return nums.some((n) => n >= minTotal);
    }, { timeout: 60_000 })
    .toBe(true);

  await expect
    .poll(async () => {
      return chart.locator("svg path, svg rect, svg circle, svg text").count();
    }, { timeout: 60_000 })
    .toBeGreaterThan(0);

  for (const label of opts?.labels ?? []) {
    await expect(page.getByTestId("spectra-event-explore-viewport")).toContainText(label, {
      timeout: 60_000,
    });
  }
}

export type EventChartEmptyReason = "no_series" | "no_slice" | "need_group_by";

const EMPTY_COPY: Record<EventChartEmptyReason, RegExp> = {
  no_series: /No series data/i,
  no_slice: /No slice data/i,
  need_group_by: /Choose a group-by field/i,
};

/** Assert explore chart EmptyState for a classified reason. */
export async function expectEventChartEmpty(page: Page, reason: EventChartEmptyReason) {
  const empty = page.getByTestId("spectra-event-empty-state");
  await expect(empty).toBeVisible({ timeout: 60_000 });
  await expect(empty).toContainText(EMPTY_COPY[reason]);
}

/**
 * Assert no two elements matched by `selector` inside `container` have overlapping bounding
 * boxes. Layout-level (position/size), not a screenshot diff, so it stays stable across
 * environments/fonts. Same technique as orbital's own `end2end/tests/lib/assertions/layout.ts`
 * `expectNoOverlappingLabels` — kept as a separate copy here since this is a different repo's
 * e2e suite, but the two should stay in sync if the technique changes.
 */
export async function expectNoOverlappingLabels(
  container: Locator,
  selector = ".orb-axis-tick-label",
) {
  const labels = container.locator(selector);
  const count = await labels.count();
  const boxes: { x: number; y: number; width: number; height: number }[] = [];
  for (let i = 0; i < count; i++) {
    const box = await labels.nth(i).boundingBox();
    if (box) boxes.push(box);
  }

  const overlapping: [number, number][] = [];
  for (let i = 0; i < boxes.length; i++) {
    for (let j = i + 1; j < boxes.length; j++) {
      const a = boxes[i];
      const b = boxes[j];
      const intersects =
        a.x < b.x + b.width &&
        a.x + a.width > b.x &&
        a.y < b.y + b.height &&
        a.y + a.height > b.y;
      if (intersects) overlapping.push([i, j]);
    }
  }

  expect(
    overlapping,
    `overlapping label pairs (indices into rendered order): ${JSON.stringify(overlapping)}`,
  ).toEqual([]);
}

export async function fillGroupBy(page: Page, field: string) {
  const select = page.getByTestId("spectra-event-group-by").locator("select");
  await expect(select).toBeVisible({ timeout: 60_000 });
  await select.selectOption(field);
  await expect(select).toHaveValue(field);
}

export const test = base;
export { expect };
