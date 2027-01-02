import { expect, test } from "@playwright/test";

test.use({ hasTouch: true });

const currentWorld = "11111111-1111-4111-8111-111111111111";

test("usage history distinguishes recorded usage from provider billing and limits", async ({
  page,
  context,
  baseURL,
}) => {
  const external = [];
  await context.route("**/*", (route) => {
    const origin = new URL(route.request().url()).origin;
    if (origin === baseURL) return route.continue();
    external.push(origin);
    return route.abort();
  });
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=usage-history");
  await page.getByRole("button", { name: "利用量", exact: true }).click();
  const review = page.getByRole("region", { name: "利用量を振り返る" });
  await expect(review.getByText(/APIの料金と請求明細は接続先/)).toBeVisible();
  await expect(review.getByText(/アプリ内のトークン上限/)).toHaveCount(0);
  await expect(
    review.getByText(/通知だけの設定では利用は停止しません/),
  ).toBeVisible();
  await expect(review.getByText(/推定や欠測も区別します/)).toBeVisible();
  await expect(review.getByText(/集計とCSVは実測の記録を対象/)).toHaveCount(0);
  await review.getByRole("button", { name: "記録を検索" }).click();
  await expect(review.getByText("出所の記録なし").first()).toBeVisible();
  await expect(review.locator('dt:text-is("欠測"):visible + dd')).toHaveText(
    "1 件",
  );
  await expect(
    review.getByRole("region", { name: "記録トークンの累積" }),
  ).toBeVisible();
  const past = page.getByRole("region", { name: "過去の利用量" });
  await past.getByRole("button", { name: "検索", exact: true }).click();
  await expect(past.getByText(/利用合計.*世界予算への計上/)).toBeVisible();
  await expect(past.getByText(/計上対象外は台帳上の内訳/)).toBeVisible();
  const calls = await page.evaluate(
    () => window.usageHistoryFixture.nativeCalls,
  );
  expect(calls.map(({ command }) => command)).toEqual([
    "query_usage_history",
    "query_usage",
  ]);
  expect(external).toEqual([]);
});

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

test("usage keeps local targets during an observation readback and rejects results for a removed world", async ({
  page,
  context,
  baseURL,
}) => {
  await context.route("**/*", (route) =>
    new URL(route.request().url()).origin === baseURL
      ? route.continue()
      : route.abort(),
  );
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=usage-history");
  await page.getByRole("button", { name: "利用量", exact: true }).click();
  const second = "11111111-1111-4111-8111-111111111112";
  const retired = "11111111-1111-4111-8111-111111111113";
  const current = "11111111-1111-4111-8111-111111111111";
  const history = page.getByRole("region", { name: "利用量を振り返る" });
  const world = history.getByLabel("利用記録を探す世界");
  const past = page.getByRole("region", { name: "過去の利用量" });
  await past.getByLabel("検索する世界").selectOption(second);
  await past.getByRole("button", { name: "検索", exact: true }).click();
  await expect(past.getByText(/記録 51 件/)).toBeVisible();

  await world.selectOption(retired);
  await page.evaluate(() => {
    const { snapshot } = window.usageHistoryFixture;
    snapshot.observationWorlds[1].name = "再取得した別世界";
    snapshot.catalog.world = { ...snapshot.observationWorlds[1] };
    snapshot.catalog.place = null;
    snapshot.editingCatalog = { ...snapshot.catalog };
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await expect(
    world.getByRole("option", { name: "再取得した別世界" }),
  ).toHaveAttribute("value", second);
  await expect(world).toHaveValue(retired);
  await expect(past.getByLabel("検索する世界")).toHaveValue(second);
  await expect(past.getByText(/記録 51 件/)).toBeVisible();

  await world.selectOption(current);
  await page.evaluate(() => {
    window.usageHistoryFixture.ignoreCancellation = true;
    window.usageHistoryFixture.hold();
  });
  await history.getByRole("button", { name: "記録を検索" }).click();
  await expect
    .poll(() => page.evaluate(() => window.usageHistoryFixture.ready()))
    .toBe(true);
  await page.evaluate(() =>
    window.usageHistoryFixture.snapshot.observationWorlds.shift(),
  );
  await expect(
    history.getByText("選んだ世界を利用できません。世界を選び直してください。"),
  ).toBeVisible();
  await page.evaluate(() => window.usageHistoryFixture.release());
  await expect(
    history.getByRole("button", { name: "記録を検索" }),
  ).toBeDisabled();
  await expect(history.getByText(/9,007,199/)).toHaveCount(0);
  await world.selectOption(retired);
  await history.getByRole("button", { name: "記録を検索" }).click();
  await expect(history.getByText("該当する記録はありません。")).toBeVisible();
  expect(
    await page.evaluate(() =>
      window.usageHistoryFixture.calls
        .filter(({ args }) => args.filter)
        .map(({ args }) => args.filter.worldId),
    ),
  ).toEqual([current, retired]);
  expect(
    await page.evaluate(() =>
      window.usageHistoryFixture.nativeCalls.map(({ command }) => command),
    ),
  ).toEqual([
    "query_usage",
    "query_usage_history",
    "query_usage_history",
    "query_usage_history",
  ]);
});

test("the first world read after a worldless launch is not replaced after deletion", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=usage-history&holdInitialSnapshot",
  );
  const availableWorlds = await page.evaluate(() => {
    const { snapshot } = window.usageHistoryFixture;
    const available = snapshot.observationWorlds;
    snapshot.observationWorlds = [];
    snapshot.catalog = { ...snapshot.catalog, world: null, place: null };
    snapshot.editingCatalog = snapshot.catalog;
    snapshot.settings.retiredUsageWorldIds = [];
    return available;
  });
  await page.waitForFunction(
    () => typeof window.releaseInitialSnapshot === "function",
  );
  await page.evaluate(() => window.releaseInitialSnapshot());
  await page.getByRole("button", { name: "利用量", exact: true }).click();
  // With no registered world the selector still offers the world-independent
  // connection-check records.
  const emptyHistory = page.getByRole("region", { name: "利用量を振り返る" });
  await expect(
    emptyHistory.getByLabel("利用記録を探す世界").locator("option"),
  ).toHaveText(["世界に所属しない確認（接続確認）"]);
  await expect(
    emptyHistory.getByRole("button", { name: "記録を検索" }),
  ).toBeEnabled();
  await expect(page.getByText("検索できる世界がありません。")).toHaveCount(0);

  await page.evaluate((worlds) => {
    window.usageHistoryFixture.snapshot.observationWorlds = worlds;
    document.dispatchEvent(new Event("visibilitychange"));
  }, availableWorlds);
  const history = page.getByRole("region", { name: "利用量を振り返る" });
  const search = history.getByRole("button", { name: "記録を検索" });
  await search.click();
  await expect(
    history.getByText("9,007,199,254,740,993 トークン").first(),
  ).toBeVisible();
  await page.getByText("未確定・精算待ちの明細", { exact: true }).click();
  const reviewWorld = page.getByLabel("明細を表示する世界");
  await expect(reviewWorld).toHaveValue(currentWorld);
  await expect(
    page.getByText("このページに未確定・精算待ちの明細はありません。"),
  ).toBeVisible();
  await page.evaluate(() => {
    window.usageHistoryFixture.snapshot.observationWorlds.shift();
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await expect(search).toBeDisabled();
  await expect(reviewWorld).toHaveValue("");
  await expect(history.getByText(/9,007,199/)).toHaveCount(0);
});
