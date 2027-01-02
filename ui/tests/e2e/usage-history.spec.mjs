import { expect, test } from "@playwright/test";

test.use({ hasTouch: true });

const currentWorld = "11111111-1111-4111-8111-111111111111";

test("invalid UTC ranges identify the end input and do not request usage", async ({
  page,
}) => {
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=usage-history");
  await page.getByRole("button", { name: "利用量", exact: true }).click();
  const review = page.getByRole("region", { name: "利用量を振り返る" });
  const from = review.getByLabel("集計開始 UTC");
  const to = review.getByLabel("集計終了 UTC");
  const search = review.getByRole("button", { name: "記録を検索" });
  await from.fill("2027-01-02T00:00");
  await to.fill("2027-01-01T00:00");
  await search.click();
  await expect(to).toHaveAttribute("aria-invalid", "true");
  await expect(to).toHaveAccessibleDescription(
    "開始より後の終了日時をUTCで指定してください。",
  );
  await expect(to).toBeFocused();
  expect(await page.evaluate(() => window.usageHistoryFixture.calls)).toEqual(
    [],
  );
  await to.fill("2027-01-03T00:00");
  await expect(to).not.toHaveAttribute("aria-invalid", "true");
  await search.click();
  await expect
    .poll(() =>
      page.evaluate(() =>
        window.usageHistoryFixture.calls.map(({ command }) => command),
      ),
    )
    .toEqual(["query_usage_history"]);
});

for (const width of [1182, 500, 320]) {
  test(
    "recorded usage starts with the current world at " + width + "px",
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
        "/ui/tests/fixtures/resource-ui.html?scene=usage-history",
      );
      await expect(page.locator("#resource-ui-result")).not.toBeEmpty();
      await page.getByRole("button", { name: "利用量", exact: true }).click();
      const review = page.getByRole("region", { name: "利用量を振り返る" });
      await expect(review).toBeVisible();
      await expect(review.getByLabel("利用記録を探す世界")).toHaveValue(
        currentWorld,
      );
      expect(
        await page.evaluate(() => window.usageHistoryFixture.calls),
      ).toEqual([]);
      await expect(review.getByText(/通知だけの設定/)).toBeVisible();
      await review.getByRole("button", { name: "記録を検索" }).click();
      await expect(
        review.getByText("9,007,199,254,740,993 トークン").first(),
      ).toBeVisible();
      await expect(review.getByText("出所の記録なし").first()).toBeVisible();
      await expect(
        review.getByText("欠測", { exact: false }).first(),
      ).toBeVisible();
      await expect(
        review.getByText("PRIVATE_HISTORY", { exact: false }),
      ).toHaveCount(0);
      await page.emulateMedia({ forcedColors: "active" });
      const graph = review.getByRole("region", { name: "記録トークンの累積" });
      const slider = graph.getByRole("slider", { name: "グラフの時点" });
      await slider.press("Home");
      await expect(graph.getByText(/判明分 0 トークン/)).toBeVisible();
      await slider.press("End");
      await expect(
        graph.getByText(/判明分 9,007,199,254,740,993 トークン/),
      ).toBeVisible();
      await graph.locator("canvas").tap({ position: { x: 3, y: 15 } });
      await expect(graph.getByText(/判明分 0 トークン/)).toBeVisible();
      await review.getByRole("button", { name: "次の明細" }).click();
      await expect(
        review.getByText(/T[\d:.]+Z · 観察仲間.*２ページ目のモデル/),
      ).toBeVisible();
      await review.getByRole("button", { name: "全件をCSVに保存" }).click();
      await expect(
        review.getByText("CSVの保存を取り消しました。"),
      ).toBeVisible();
      const calls = await page.evaluate(() => window.usageHistoryFixture.calls);
      expect(calls.map(({ command }) => command)).toEqual([
        "query_usage_history",
        "query_usage_history",
        "export_usage_history",
      ]);
      expect(calls[0].args.filter.worldId).toBe(currentWorld);
      expect(calls[1].args.filter).toEqual(calls[0].args.filter);
      expect(calls[1].args.after).not.toBeNull();
      expect(calls[2].args).toEqual(calls[0].args.filter);
      expect(external).toEqual([]);
      expect(
        await page.evaluate(() => document.documentElement.scrollWidth),
      ).toBeLessThanOrEqual(width + 1);
    },
  );
}

test("filters stay local and late results cannot replace the selected world", async ({
  page,
}) => {
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=usage-history");
  await expect(page.locator("#resource-ui-result")).not.toBeEmpty();
  await page.getByRole("button", { name: "利用量", exact: true }).click();
  const review = page.getByRole("region", { name: "利用量を振り返る" });
  const world = review.getByLabel("利用記録を探す世界");
  const search = review.getByRole("button", { name: "記録を検索" });
  await page.evaluate(() => window.usageHistoryFixture.hold());
  await search.click();
  await expect
    .poll(() => page.evaluate(() => window.usageHistoryFixture.ready()))
    .toBe(true);
  await world.selectOption({ index: 1 });
  await search.click();
  await expect(review.getByText("該当する記録はありません。")).toBeVisible();
  await page.evaluate(() => window.usageHistoryFixture.release());
  await expect(review.getByText("該当する記録はありません。")).toBeVisible();
  await expect(review.getByText(/9,007,199/)).toHaveCount(0);
  await world.selectOption({ index: 2 });
  await expect(
    review.getByRole("option", { name: "観察仲間", exact: true }),
  ).toBeDisabled();
  await expect(review.getByText(/観察仲間の記録は閲覧対象外/)).toBeVisible();
  await world.selectOption({ index: 0 });
  await review.getByText("接続先・モデルで絞り込む").click();
  const model = review.getByLabel("要求時のモデルID");
  await model.fill("read-failed");
  await search.click();
  await expect(review.getByRole("alert")).toContainText(
    "利用量を取得できませんでした",
  );
  await expect(review.getByText(/通知だけの設定/)).toBeVisible();
  await model.fill("history-changed");
  await search.click();
  await expect(review.getByRole("alert")).toContainText(
    "読取り中に記録が更新されました",
  );
  await model.fill("missing");
  await search.click();
  await expect(review.getByText("合計を確認できません。")).toBeVisible();
  await expect(
    review.getByText("グラフに表示できる値がありません。"),
  ).toBeVisible();
  await expect(world).toHaveValue(currentWorld);
  await expect(review).toContainText(
    "過去の調整値は、実測の利用量とは区別して保存されています",
  );
  const lastSearch = await page.evaluate(() =>
    window.usageHistoryFixture.calls.at(-1),
  );
  expect(lastSearch.command).toBe("query_usage_history");
  expect(lastSearch.args.filter.worldId).toBe(currentWorld);
});

test("live and retired worlds with the same label are separately identifiable", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=usage-history&retiredNameCollision=1",
  );
  await expect(page.locator("#resource-ui-result")).not.toBeEmpty();
  await page.getByRole("button", { name: "利用量", exact: true }).click();
  const review = page.getByRole("region", { name: "利用量を振り返る" });
  const world = review.getByLabel("利用記録を探す世界");
  const names = await world.locator("option").allTextContents();
  expect(new Set(names).size).toBe(names.length);
  await world.selectOption({ index: 1 });
  await expect(
    review.getByRole("option", { name: "観察仲間", exact: true }),
  ).toBeEnabled();
  await world.selectOption({ index: 2 });
  await expect(
    review.getByRole("option", { name: "観察仲間", exact: true }),
  ).toBeDisabled();
  await review.getByRole("button", { name: "記録を検索" }).click();
  await expect(review.getByText("該当する記録はありません。")).toBeVisible();
  expect(
    await page.evaluate(
      () => window.usageHistoryFixture.calls[0].args.filter.worldId,
    ),
  ).toBe("11111111-1111-4111-8111-111111111113");
});

test("usage details distinguish a confirmed unsent attempt from pending headers", async ({
  page,
}) => {
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=usage-history");
  await expect(page.locator("#resource-ui-result")).not.toBeEmpty();
  await page.getByRole("button", { name: "利用量", exact: true }).click();
  const review = page.getByRole("region", { name: "利用量を振り返る" });
  await review.getByText("接続先・モデルで絞り込む").click();
  await review.getByLabel("要求時のモデルID").fill("transmission-fixture");
  await review.getByRole("button", { name: "記録を検索" }).click();
  const unsent = review.locator("details").filter({
    has: page.locator("summary").filter({ hasText: "未送信の合成モデル" }),
  });
  const headers = review.locator("details").filter({
    has: page
      .locator("summary")
      .filter({ hasText: "ヘッダーのみの合成モデル" }),
  });
  await unsent.locator("summary").click();
  await expect(unsent.getByText("未送信確認済み")).toBeVisible();
  await expect(unsent.getByText("対象外", { exact: true })).toBeVisible();
  await expect(unsent.getByText("利用確認待ち")).toHaveCount(0);
  await headers.locator("summary").click();
  await expect(headers.getByText("応答ヘッダーあり")).toBeVisible();
  await expect(headers.getByText("利用確認待ち")).toBeVisible();
  await expect(
    review.getByText("通信結果が未確定・中断").locator("..").getByText("1 件"),
  ).toBeVisible();
});

test("a repeated search is coalesced and changing criteria releases the next read and CSV", async ({
  page,
}) => {
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=usage-history");
  await expect(page.locator("#resource-ui-result")).not.toBeEmpty();
  await page.getByRole("button", { name: "利用量", exact: true }).click();
  const review = page.getByRole("region", { name: "利用量を振り返る" });
  const search = review.getByRole("button", { name: "記録を検索" });
  await page.evaluate(() => window.usageHistoryFixture.hold());
  await search.click();
  await expect
    .poll(() => page.evaluate(() => window.usageHistoryFixture.ready()))
    .toBe(true);
  await review.locator("form").evaluate((form) => {
    form.requestSubmit();
    form.requestSubmit();
  });
  expect(
    await page.evaluate(() => window.usageHistoryFixture.calls.length),
  ).toBe(1);

  await review.getByLabel("用途", { exact: true }).selectOption("Companion");
  await search.click();
  await expect(
    review.getByText("9,007,199,254,740,993 トークン").first(),
  ).toBeVisible();
  await review.getByRole("button", { name: "全件をCSVに保存" }).click();
  await expect(review.getByText("CSVの保存を取り消しました。")).toBeVisible();
  const calls = await page.evaluate(() => window.usageHistoryFixture.calls);
  expect(calls.map(({ command }) => command)).toEqual([
    "query_usage_history",
    "query_usage_history",
    "query_usage_history",
    "export_usage_history",
  ]);
  expect(calls[1].args.cancelSearchId).toBe(calls[0].args.searchId);
  expect(calls[3].args.kind).toBe("Companion");
});
