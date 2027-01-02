import { expect, test } from "@playwright/test";
import { usageWorld } from "../fixtures/usage-regression.mjs";
import { setUsageDates, usageCommands, usageRow } from "./usage-review.mjs";

test.use({ hasTouch: true });

function graphFor(panel) {
  return panel.getByRole("region", { name: "記録トークンの累積" });
}

for (const width of [1182, 500, 320]) {
  test(
    "recorded usage graph retries a read and shows the same receipt-based totals at " +
      width +
      "px",
    async ({ page, context, baseURL }) => {
      const external = [];
      await context.route("**/*", (route) => {
        const origin = new URL(route.request().url()).origin;
        if (origin === baseURL) return route.continue();
        external.push(origin);
        return route.abort();
      });
      await page.setViewportSize({ width, height: 832 });
      await page.goto(
        "/ui/tests/fixtures/resource-ui.html?scene=usage-history&usageCase=chart",
      );
      await page.getByRole("button", { name: "利用量", exact: true }).click();
      const panel = page.getByRole("region", { name: "利用量を振り返る" });
      const search = panel.getByRole("button", { name: "記録を検索" });
      const graph = graphFor(panel);
      await setUsageDates(panel);
      expect(await usageCommands(page)).toEqual([]);
      await search.click();
      await expect(panel.getByRole("alert")).toContainText(
        "利用量を取得できませんでした",
      );
      await expect(graph).toHaveCount(0);
      await search.click();

      const slider = graph.getByRole("slider", { name: "グラフの時点" });
      await expect(graph).toContainText("照会時点の判明分を受付UTC順に表示");
      await expect(panel.locator(".reported-usage-total")).toHaveText(
        "1,250 トークン",
      );
      await expect(slider).toHaveAttribute(
        "aria-valuetext",
        /判明分 1,250 トークン · 報告・明細確認分 1,000 トークン/,
      );
      await slider.press("Home");
      await expect(slider).toHaveAttribute(
        "aria-valuetext",
        /2026-12-25T00:00:00.000Z · 判明分 0 トークン/,
      );
      await expect(slider).toHaveAttribute("max", "2");
      await slider.press("ArrowRight");
      await expect(slider).toHaveAttribute(
        "aria-valuetext",
        /2026-12-25T00:03:00.000Z · 判明分 1,250 トークン · 報告・明細確認分 1,000 トークン/,
      );
      await slider.press("ArrowRight");
      await expect(slider).toHaveAttribute(
        "aria-valuetext",
        /2026-12-26T00:00:00.000Z · 判明分 1,250 トークン · 報告・明細確認分 1,000 トークン/,
      );

      // With a two-hour query, the same receipts fall into separate buckets.
      await panel.getByLabel("集計終了 UTC").fill("2026-12-25T02:00");
      await search.click();
      await expect(slider).toHaveAttribute("max", "4");
      await slider.press("Home");
      await slider.press("ArrowRight");
      await expect(slider).toHaveAttribute(
        "aria-valuetext",
        /2026-12-25T00:01:00.000Z · 判明分 250 トークン · 報告・明細確認分 250 トークン/,
      );
      await slider.press("ArrowRight");
      await expect(slider).toHaveAttribute(
        "aria-valuetext",
        /2026-12-25T00:02:00.000Z · 判明分 1,000 トークン · 報告・明細確認分 1,000 トークン/,
      );
      await slider.press("ArrowRight");
      await expect(slider).toHaveAttribute(
        "aria-valuetext",
        /2026-12-25T00:03:00.000Z · 判明分 1,250 トークン · 報告・明細確認分 1,000 トークン/,
      );

      await page.emulateMedia({ forcedColors: "active" });
      expect(
        await page.evaluate(
          () => matchMedia("(forced-colors: active)").matches,
        ),
      ).toBe(true);
      await expect(
        graph.getByText(/実線は判明分、破線は接続先報告と明細確認分/),
      ).toBeVisible();
      const drawing = graph.locator("canvas");
      const rect = await drawing.boundingBox();
      expect(rect.x).toBeGreaterThanOrEqual(0);
      expect(rect.x + rect.width).toBeLessThanOrEqual(width + 1);
      await drawing.tap({
        position: { x: rect.width - 5, y: rect.height / 2 },
      });
      await expect(slider).toHaveAttribute(
        "aria-valuetext",
        /2026-12-25T02:00:00.000Z · 判明分 1,250 トークン · 報告・明細確認分 1,000 トークン/,
      );
      const estimate = usageRow(panel, "推定の合成モデル");
      await estimate.locator("summary").click();
      await expect(estimate.getByText("推定", { exact: true })).toBeVisible();
      await expect(
        usageRow(panel, "欠測の合成モデル").locator("summary"),
      ).toContainText("欠測");
      await panel.getByRole("button", { name: "全件をCSVに保存" }).click();
      await expect(
        panel.getByText("CSVの保存を取り消しました。"),
      ).toBeVisible();
      const calls = await usageCommands(page);
      expect(calls.map(({ command }) => command)).toEqual([
        "query_usage_history",
        "query_usage_history",
        "query_usage_history",
        "export_usage_history",
      ]);
      expect(calls[1].args).toMatchObject({
        filter: calls[0].args.filter,
        after: null,
      });
      expect(calls[2].args).toMatchObject({
        filter: {
          ...calls[0].args.filter,
          toMs: String(Date.parse("2026-12-25T02:00:00Z")),
        },
        after: null,
      });
      expect(calls[3].args).toEqual(calls[2].args.filter);
      expect(
        await page.evaluate(() =>
          window.usageRegression.exports[0].map(({ total }) => total),
        ),
      ).toEqual(["250", "750", "250", null]);
      expect(
        await page.evaluate(() => document.documentElement.scrollWidth),
      ).toBeLessThanOrEqual(width + 1);
      expect(external).toEqual([]);
    },
  );
}

test("keyboard graph selection survives detail paging and clears for a different query", async ({
  page,
  context,
  baseURL,
}) => {
  await context.route("**/*", (route) =>
    new URL(route.request().url()).origin === baseURL
      ? route.continue()
      : route.abort(),
  );
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=usage-history&usageCase=chart-paging",
  );
  await page.getByRole("button", { name: "利用量", exact: true }).click();
  const panel = page.getByRole("region", { name: "利用量を振り返る" });
  const search = panel.getByRole("button", { name: "記録を検索" });
  const world = panel.getByLabel("利用記録を探す世界");
  const graph = graphFor(panel);
  const slider = graph.getByRole("slider", { name: "グラフの時点" });
  const pager = panel.getByRole("navigation", { name: "利用記録の明細ページ" });
  const next = pager.getByRole("button", { name: "次の明細" });
  const groups = panel.getByText("用途・接続先・モデル別の利用量", {
    exact: true,
  });
  const ready = () => page.evaluate(() => window.usageRegression.pagePending());
  const hold = () => page.evaluate(() => window.usageRegression.holdPage());
  const release = () =>
    page.evaluate(() => window.usageRegression.releasePage());
  await setUsageDates(panel);
  await search.click();
  await expect(slider).toHaveAttribute(
    "aria-valuetext",
    /判明分 1,250 トークン/,
  );
  await expect(slider).toHaveAttribute("max", "2");

  await hold();
  await next.click();
  await expect.poll(ready).toBe(true);
  await expect(next).toHaveAttribute("aria-disabled", "true");
  await slider.press("Home");
  await expect(slider).toBeFocused();
  await expect(slider).toHaveAttribute("aria-valuetext", /判明分 0 トークン/);
  await slider.press("ArrowRight");
  const selectedTime =
    "2026-12-25T00:03:00.000Z · 判明分 1,250 トークン · 報告・明細確認分 1,000 トークン";
  await expect(slider).toHaveAttribute("aria-valuetext", selectedTime);
  await page.keyboard.press("Tab");
  await expect(groups).toBeFocused();
  await release();
  await expect(pager.getByText("2 ページ", { exact: true })).toBeVisible();
  await expect(slider).toHaveAttribute("aria-valuetext", selectedTime);
  await expect(groups).toBeFocused();
  await slider.press("End");
  await expect(slider).toHaveAttribute(
    "aria-valuetext",
    /2026-12-26T00:00:00.000Z · 判明分 1,250 トークン · 報告・明細確認分 1,000 トークン/,
  );
  await pager.getByRole("button", { name: "前の明細" }).click();
  await expect(pager.getByText("1 ページ", { exact: true })).toBeVisible();

  await hold();
  await next.click();
  await expect.poll(ready).toBe(true);
  await world.selectOption({ index: 1 });
  await expect(graph).toHaveCount(0);
  await search.click();
  await expect(panel.getByText("該当する記録はありません。")).toBeVisible();
  await release();
  await expect.poll(ready).toBe(false);
  await expect(graph).toHaveCount(0);
  await expect(panel.getByText("該当する記録はありません。")).toBeVisible();

  const calls = await usageCommands(page);
  expect(calls[0].args.filter.worldId).toBe(usageWorld);
  expect(calls[1].args.after.filter).toEqual(calls[0].args.filter);
  expect(calls[3].args.after).toEqual(calls[1].args.after);
  expect(calls[4].args.cancelSearchId).toBe(calls[3].args.searchId);
  expect(calls[5].args.filter.worldId).not.toBe(usageWorld);
  expect(calls[5].args.after).toBeNull();
});
