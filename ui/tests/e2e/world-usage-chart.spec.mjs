import { expect, test } from "@playwright/test";

test.use({ hasTouch: true });

for (const width of [1182, 500, 320]) {
  test(
    "world account history at " + width + "px",
    async ({ page, context, baseURL }) => {
      const external = [];
      await context.route("**/*", (route) => {
        const url = new URL(route.request().url());
        if (url.origin === baseURL) return route.continue();
        external.push(url.origin);
        return route.abort();
      });
      await page.setViewportSize({ width, height: 832 });
      await page.goto("/ui/tests/fixtures/resource-ui.html?scene=usage-chart");
      await expect(page.locator("#resource-ui-result")).not.toBeEmpty();
      const calls = () => page.evaluate(() => window.worldChartFixture.calls);
      expect(await calls()).toEqual([]);
      await page.getByRole("button", { name: "利用量", exact: true }).click();
      await expect(
        page.getByText("グラフを取得できませんでした。"),
      ).toBeVisible();
      await expect(
        page.getByText("過去の利用量", { exact: true }),
      ).toBeVisible();
      await page.getByRole("button", { name: "グラフを再取得" }).click();
      const graph = page.getByRole("region", { name: "現在期間の累積消費量" });
      const point = graph.locator(".world-usage-point");
      const slider = graph.getByRole("slider", { name: "グラフの時点" });
      await expect(graph.getByText("破線　現在の上限（100%）")).toBeVisible();
      await expect(
        graph.getByText("未確定・計上待ちの利用は含まれません。"),
      ).toBeVisible();
      await expect(point).toContainText("950 トークン · 95.00%");
      await slider.press("Home");
      await expect(point).toContainText("0 トークン · 0.00%");
      await slider.press("ArrowRight");
      await expect(point).toContainText("250 トークン · 25.00%");
      await slider.press("ArrowRight");
      await expect(point).toContainText("1,000 トークン · 100.00%");
      await slider.press("ArrowRight");
      await expect(point).toContainText(
        "1,250 トークン · 125.00% · 超過 250 トークン",
      );
      await page.emulateMedia({ forcedColors: "active" });
      await expect(graph.getByText("実線　確定消費量")).toBeVisible();
      await expect(graph.getByText("破線　現在の上限（100%）")).toBeVisible();
      const drawing = graph.locator("canvas");
      const rect = await drawing.boundingBox();
      expect(rect.x).toBeGreaterThanOrEqual(0);
      expect(rect.x + rect.width).toBeLessThanOrEqual(width + 1);
      await drawing.tap({
        position: { x: rect.width - 5, y: rect.height / 2 },
      });
      await expect(point).toContainText("950 トークン · 95.00%");
      await slider.press("End");
      expect((await calls())[1]).toEqual((await calls())[0]);

      await page.evaluate(() =>
        window.worldChartFixture.set({
          revision: 2,
          limit: "500",
          consumptionBasisPoints: "19000",
        }),
      );
      await expect(
        graph.getByText(/現在の上限 500 トークンを 100%/),
      ).toBeVisible();
      await expect(point).toContainText("950 トークン · 190.00%");
      await page.evaluate(() => {
        window.worldChartFixture.hold();
        window.worldChartFixture.set({
          revision: 3,
          limit: null,
          consumed: "950",
          consumptionBasisPoints: null,
        });
      });
      await expect
        .poll(() =>
          page.evaluate(() => window.worldChartFixture.readyToRelease()),
        )
        .toBe(true);
      await page.evaluate(() => {
        window.worldChartFixture.set({
          periodId: "next-period",
          consumed: "0",
        });
      });
      await expect(
        page.locator(".budget-summary").getByText("0", { exact: true }),
      ).toBeVisible();
      await expect(point).toHaveCount(0);
      expect((await calls()).at(-1).periodId).not.toBe("next-period");
      await page.evaluate(() => window.worldChartFixture.release());
      await expect(point).toContainText("0 トークン");
      expect((await calls()).at(-1).periodId).toBe("next-period");
      await expect(graph.getByText("破線　現在の上限（100%）")).toHaveCount(0);
      await expect(
        graph.getByText(/上限なし。確定したトークン量/),
      ).toBeVisible();

      await page.evaluate(() =>
        window.worldChartFixture.set({ revision: 4, consumed: "950" }),
      );
      await expect(point).toContainText("950 トークン");
      await slider.press("Home");
      for (let i = 0; i < 3; i++) await slider.press("ArrowRight");
      await expect(point).toContainText("1,250 トークン");
      await expect(point).not.toContainText("%");
      await slider.press("End");
      await expect(point).toContainText("950 トークン");
      await page.evaluate(() =>
        window.worldChartFixture.set({ revision: 5, limit: "0" }),
      );
      await expect(
        graph.getByText(/上限が 0 のため消費率を表示できません/),
      ).toBeVisible();
      await expect(point).toContainText("950 トークン");
      expect(external).toEqual([]);
    },
  );
}

test("keyboard selection survives ordinary same-period settlement", async ({
  page,
  context,
  baseURL,
}) => {
  await context.route("**/*", (route) =>
    new URL(route.request().url()).origin === baseURL
      ? route.continue()
      : route.abort(),
  );
  await page.clock.install();
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=usage-chart");
  await expect(page.locator("#resource-ui-result")).not.toBeEmpty();
  await page.getByRole("button", { name: "利用量", exact: true }).click();
  await page.getByRole("button", { name: "グラフを再取得" }).click();
  const graph = page.getByRole("region", { name: "現在期間の累積消費量" });
  const slider = graph.getByRole("slider", { name: "グラフの時点" });
  const point = graph.locator(".world-usage-point");
  await expect(point).toContainText("950 トークン · 95.00%");
  await slider.focus();
  await page.keyboard.press("Home");
  await expect(slider).toBeFocused();
  await expect(point).toContainText("0 トークン · 0.00%");
  const selectedTime = await point.locator("time").getAttribute("datetime");

  async function holdSettlement(consumed) {
    await page.evaluate((consumed) => {
      window.worldChartFixture.hold();
      window.worldChartFixture.set({
        consumed,
        consumptionBasisPoints: consumed + "0",
      });
    }, consumed);
    await expect(
      page.locator(".budget-summary").getByText(consumed, { exact: true }),
    ).toBeVisible();
    await expect(graph.getByText("グラフを読み込み中です。")).toBeVisible();
    await expect(point).toHaveCount(0);
    await expect(graph.locator("canvas")).toHaveCount(0);
    await page.clock.fastForward(10_200);
    await expect
      .poll(() =>
        page.evaluate(() => window.worldChartFixture.readyToRelease()),
      )
      .toBe(true);
  }

  await holdSettlement("960");
  await expect.soft(slider).toBeFocused({ timeout: 1000 });
  await expect
    .soft(slider)
    .toHaveAttribute("aria-disabled", "true", { timeout: 1000 });
  await expect
    .soft(slider)
    .toHaveAttribute("aria-valuetext", "グラフを更新中です。", {
      timeout: 1000,
    });
  await page.keyboard.press("End");
  await page.evaluate(() => window.worldChartFixture.release());
  await expect(point).toContainText("0 トークン · 0.00%");
  await expect(point.locator("time")).toHaveAttribute("datetime", selectedTime);
  await expect(slider).toBeFocused({ timeout: 1000 });
  await expect(slider).toBeEnabled();
  await page.keyboard.press("ArrowRight");
  await expect(point).toContainText("250 トークン · 25.00%");
  const secondTime = await point.locator("time").getAttribute("datetime");

  await holdSettlement("970");
  await expect(slider).toBeFocused();
  await page.keyboard.press("Tab");
  const budgetButton = page.getByRole("button", {
    name: "世界の上限設定",
    exact: true,
  });
  await expect(budgetButton).toBeFocused();
  await page.evaluate(() => window.worldChartFixture.release());
  await expect(point.locator("time")).toHaveAttribute("datetime", secondTime);
  await expect(budgetButton).toBeFocused();
  await slider.focus();
  await page.keyboard.press("End");
  await expect(point).toContainText("970 トークン · 97.00%");

  await page.keyboard.press("Home");
  await expect(point).toContainText("0 トークン");
  await page.evaluate(() => {
    window.worldChartFixture.hold();
    window.worldChartFixture.set({
      worldId: "another-world",
      consumed: "980",
      consumptionBasisPoints: "9800",
    });
  });
  await expect
    .poll(() => page.evaluate(() => window.worldChartFixture.readyToRelease()))
    .toBe(true);
  await expect(point).toHaveCount(0);
  await expect(slider).toHaveCount(0);
  const recent = await page.evaluate(() =>
    window.worldChartFixture.calls.slice(-2),
  );
  expect(recent[1].worldId).toBe("another-world");
  expect(recent[1].periodId).toBe(recent[0].periodId);
  await page.evaluate(() => window.worldChartFixture.release());
  await expect(point).toContainText("980 トークン · 98.00%");
});
