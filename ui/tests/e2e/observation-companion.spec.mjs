import { expect, test } from "@playwright/test";

test("companion persists an explicitly saved model and shares it across both reviews", async ({
  page,
  context,
  baseURL,
}) => {
  const externalRequests = [];
  await context.route("**/*", (route) => {
    if (new URL(route.request().url()).origin === baseURL)
      return route.continue();
    externalRequests.push(route.request().url());
    return route.abort();
  });
  const open = () =>
    page
      .getByRole("navigation", { name: "画面の切り替え" })
      .getByRole("button", { name: "観察仲間", exact: true })
      .click();
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=companion&persistCompanion",
  );
  await open();
  const companion = page.getByRole("region", { name: "観察仲間", exact: true });
  const chatReview = companion.getByRole("button", {
    name: "返答の送信内容を確認",
  });
  await expect(chatReview).toBeDisabled();
  await companion.getByLabel("観察仲間に話す").fill("最近どう？");
  await companion.getByRole("button", { name: "観察仲間の設定" }).click();
  const model = page
    .locator("#settings-companion")
    .getByLabel("観察仲間が使う登録済みモデル");
  const westProfile = "88888888-8888-4888-8888-888888888888";
  await expect(model.getByRole("option")).toHaveText([
    "未選択",
    "東 / selected-fixture-model",
    "西 / selected-fixture-model",
  ]);
  await model.selectOption(westProfile);
  const contents = page.getByRole("navigation", { name: "設定の目次" });
  await contents.getByRole("button", { name: "接続とモデル" }).click();
  await contents.getByRole("button", { name: "観察仲間", exact: true }).click();
  await expect(model).toHaveValue(westProfile);
  const calls = () => page.evaluate(() => window.companionFixture.calls);
  expect((await calls()).some(({ action }) => action === "saveProfile")).toBe(
    false,
  );
  await page.getByRole("button", { name: "プロフィールを保存" }).click();
  await expect(page.getByText("プロフィールを保存しました。")).toBeVisible();
  await open();
  await expect(companion.getByLabel("観察仲間に話す")).toHaveValue(
    "最近どう？",
  );
  await chatReview.click();
  const review = companion.getByRole("region", { name: "観察仲間の送信確認" });
  await expect(review).toContainText("西");
  await review.getByRole("button", { name: "送信確認を取り消す" }).click();
  await expect(review).toHaveCount(0);
  await companion
    .getByRole("button", { name: "観察日誌", exact: true })
    .click();
  await companion.getByRole("button", { name: "経過を報告してもらう" }).click();
  await expect(review).toContainText("西");
  expect(
    (await calls()).filter(({ action }) => action === "approve"),
  ).toHaveLength(0);
  await page.evaluate(() => window.companionFixture.expireReview());
  await review.getByRole("button", { name: "承認して送信" }).click();
  await expect(review).toHaveCount(0);
  await expect(companion.getByRole("alert")).toContainText(
    "処理を進められませんでした",
  );
  expect(await page.evaluate(() => window.companionFixture.ready())).toBe(
    false,
  );
  expect(
    (await calls()).filter(({ action }) => action === "review"),
  ).toMatchObject([
    {
      modelProfileId: westProfile,
      request: { mode: "chat", question: "最近どう？" },
    },
    {
      modelProfileId: westProfile,
      request: { mode: "diary", from: null, through: null },
    },
  ]);
  await page.reload();
  await open();
  await expect(chatReview).toBeEnabled();
  expect(
    (await calls()).filter(({ action }) =>
      ["review", "approve", "saveProfile"].includes(action),
    ),
  ).toEqual([]);
  await companion.getByRole("button", { name: "観察仲間の設定" }).click();
  await expect(model).toHaveValue(westProfile);
  await page.evaluate(
    (id) => window.companionFixture.retireModel(id),
    westProfile,
  );
  await expect(model).toHaveValue(westProfile);
  await expect(
    page.getByText(
      "選んだモデルは登録一覧にありません。モデルを選び直してください。",
    ),
  ).toBeVisible();
  await open();
  await expect(chatReview).toBeDisabled();
  expect(externalRequests).toEqual([]);
});

for (const replacement of ["east", "unset"]) {
  test(
    "an open companion form can reload the retired model revision and explicitly save " +
      replacement,
    async ({ page, context, baseURL }) => {
      const external = [];
      await context.route("**/*", (route) => {
        if (new URL(route.request().url()).origin === baseURL)
          return route.continue();
        external.push(route.request().url());
        return route.abort();
      });
      await page.goto("/ui/tests/fixtures/resource-ui.html?scene=companion");
      await page.getByRole("button", { name: "設定", exact: true }).click();
      await page
        .getByRole("navigation", { name: "設定の目次" })
        .getByRole("button", { name: "観察仲間", exact: true })
        .click();
      const form = page.locator("#settings-companion");
      const model = form.getByLabel("観察仲間が使う登録済みモデル");
      const name = form.getByLabel("名前", { exact: true });
      const soul = form.getByLabel("SOUL.txt");
      const memory = form.getByLabel("MEMORY 容量（バイト）");
      const save = form.getByRole("button", { name: "プロフィールを保存" });
      const reload = form.getByRole("button", { name: "最新版を読み込む" });
      const west = "88888888-8888-4888-8888-888888888888";
      const east = "66666666-6666-4666-8666-666666666666";
      const saved = () =>
        page.evaluate(() => window.companionFixture.savedProfile());
      const actions = () =>
        page.evaluate(() =>
          window.companionFixture.calls.map(({ action }) => action),
        );
      await model.selectOption(west);
      await save.click();
      await expect(
        page.locator(".success-toast").getByRole("status"),
      ).toContainText("プロフィールを保存しました。");
      await name.fill("編集中の名前");
      if (replacement === "east") await soul.fill("編集中の SOUL");
      await memory.fill("4096");
      const expectedSoul =
        replacement === "east" ? "編集中の SOUL" : "別の編集で保存した SOUL";
      const retired = await page.evaluate(
        ({ id, publish }) => {
          window.companionFixture.retireModel(id, publish);
          if (!publish)
            window.companionFixture.editSavedSoul("別の編集で保存した SOUL");
          return window.companionFixture.savedProfile();
        },
        { id: west, publish: replacement === "east" },
      );
      expect(retired.modelProfileId).toBeNull();
      if (replacement === "unset") {
        await model.selectOption("");
        await save.click();
        await expect(form.getByRole("alert")).toContainText(
          "最新版を読み込んでください",
        );
        await page.evaluate(
          (id) => window.companionFixture.retireModel(id),
          west,
        );
      } else {
        await expect(save).toBeDisabled();
      }
      expect(await saved()).toEqual(retired);
      const saves = (await actions()).filter(
        (action) => action === "saveProfile",
      ).length;
      await expect(reload).toBeVisible({ timeout: 2500 });
      await reload.click();
      await expect(
        form.getByText("モデルまたは未選択を選び直してください。"),
      ).toBeVisible();
      await expect(name).toHaveValue("編集中の名前");
      await expect(soul).toHaveValue(expectedSoul);
      await expect(memory).toHaveValue("4096");
      await expect(save).toBeDisabled();
      expect(await saved()).toEqual(retired);
      expect(
        (await actions()).filter((action) => action === "saveProfile"),
      ).toHaveLength(saves);

      await model.selectOption(replacement === "east" ? east : "");
      await expect(save).toBeEnabled();
      expect(await saved()).toEqual(retired);
      await save.click();
      await expect(
        page.locator(".success-toast").getByRole("status"),
      ).toContainText("プロフィールを保存しました。");
      expect(await saved()).toMatchObject({
        modelProfileId: replacement === "east" ? east : null,
        revision: retired.revision + 1,
        name: "編集中の名前",
        soul: expectedSoul,
        memoryBytes: 4096,
      });
      expect(
        (await actions()).every((action) =>
          ["profile", "saveProfile", "approval"].includes(action),
        ),
      ).toBe(true);
      expect(external).toEqual([]);
    },
  );
}

test("companion recovery opens the budget of the failed request's world", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=companion&usagePrecision=1&sameWorldNames=1",
  );
  const nav = page.getByRole("navigation", { name: "画面の切り替え" });
  const open = () =>
    nav.getByRole("button", { name: "観察仲間", exact: true }).click();
  await open();
  const companion = page.getByRole("region", { name: "観察仲間", exact: true });
  await companion.getByRole("button", { name: "観察仲間の設定" }).click();
  await page
    .locator("#settings-companion")
    .getByLabel("観察仲間が使う登録済みモデル")
    .selectOption({ index: 1 });
  await page.getByRole("button", { name: "プロフィールを保存" }).click();
  await expect(page.getByText("プロフィールを保存しました。")).toBeVisible();
  await open();
  const far = companion.getByRole("button", {
    name: "窓辺の箱庭（2）、未確認 1 ターン",
  });
  await far.click();
  await page.evaluate(() =>
    window.companionFixture.setReviewError("BudgetInsufficient"),
  );
  await companion
    .getByRole("button", { name: "観察日誌", exact: true })
    .click();
  await companion.getByRole("button", { name: "経過を報告してもらう" }).click();
  await expect(companion.getByRole("alert")).toContainText("予算");
  await companion
    .getByRole("button", { name: "窓辺の箱庭（1）、未確認 1 ターン" })
    .click();
  await companion.getByRole("button", { name: "観察仲間の利用量" }).click();
  await expect(
    nav.getByRole("button", { name: "利用量", exact: true }),
  ).toHaveAttribute("aria-current", "page");
  const usage = page.getByRole("region", { name: "観察仲間の利用量" });
  const recorded = page.getByRole("region", { name: "利用量を振り返る" });
  await expect(recorded.getByRole("heading")).toBeFocused();
  await expect(recorded.getByLabel("用途", { exact: true })).toHaveValue(
    "Companion",
  );
  await expect(
    recorded.getByLabel("利用記録を探す世界").locator("option:checked"),
  ).toHaveText("窓辺の箱庭（2）");
  await expect(
    usage.getByRole("heading", { name: "窓辺の箱庭（2）の観察仲間予算" }),
  ).toBeVisible();
  await expect(usage.getByText("24,000 トークン").first()).toBeVisible();
  await expect(usage.getByText("精算保留")).toHaveCount(0);
  await usage
    .getByLabel("観察仲間の予算・利用実績を表示する世界")
    .selectOption({ label: "窓辺の箱庭（1）" });
  await expect(
    usage.getByRole("heading", { name: "窓辺の箱庭（1）の観察仲間予算" }),
  ).toBeVisible();
  await expect(usage.getByText("精算保留")).toBeVisible();
  await expect(
    page.getByRole("heading", { name: "世界のトークン" }),
  ).toBeVisible();
  await open();
  await page.evaluate(() =>
    window.companionFixture.setReviewError("ConnectionResponseCheckRequired"),
  );
  await companion.getByRole("button", { name: "経過を報告してもらう" }).click();
  await expect(companion.getByRole("alert")).toContainText("応答確認が必要");
  await companion.getByRole("button", { name: "接続とモデルの設定へ" }).click();
  await expect(
    page.locator("#settings-connections").getByRole("heading", {
      name: "接続とモデル",
      exact: true,
    }),
  ).toBeFocused();
  const { actions, commands } = await page.evaluate(() => ({
    actions: window.companionFixture.calls.map(({ action }) => action),
    commands: window.companionFixture.resourceCalls.map(
      ({ command }) => command,
    ),
  }));
  expect(
    actions.every((action) =>
      [
        "tree",
        "profile",
        "history",
        "budget",
        "usagePage",
        "review",
        "saveProfile",
        "diaryCandidate",
        "approval",
      ].includes(action),
    ),
  ).toBe(true);
  expect(commands).not.toContain("select_observation_scope");
});

test("companion settings and usage open in their top-level pages without writes", async ({
  page,
}) => {
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=companion");
  const nav = page.getByRole("navigation", { name: "画面の切り替え" });
  await nav.getByRole("button", { name: "観察仲間", exact: true }).click();
  const companion = page.getByRole("region", { name: "観察仲間", exact: true });
  await companion.getByRole("button", { name: "観察仲間の設定" }).click();
  const settings = page.locator("#settings-companion");
  await expect(settings.getByRole("heading", { name: "観察仲間" })).toBeFocused(
    { timeout: 2500 },
  );
  await settings.getByLabel("名前").fill("編集中");
  const contents = page.getByRole("navigation", { name: "設定の目次" });
  await contents.getByRole("button", { name: "接続とモデル" }).click();
  await contents.getByRole("button", { name: "観察仲間", exact: true }).click();
  await expect(settings.getByLabel("名前")).toHaveValue("編集中");
  await nav.getByRole("button", { name: "利用量", exact: true }).click();
  await page.getByRole("link", { name: "観察仲間の利用量" }).click();
  await expect(
    page.getByRole("heading", { name: "窓辺の箱庭の観察仲間予算" }),
  ).toBeVisible();
  await expect(companion).toBeHidden();
  const actions = await page.evaluate(() =>
    window.companionFixture.calls.map(({ action }) => action),
  );
  expect(
    actions.every((action) =>
      [
        "tree",
        "profile",
        "history",
        "budget",
        "usagePage",
        "approval",
      ].includes(action),
    ),
  ).toBe(true);
});

test("companion has two keyboard-accessible panels at narrow width", async ({
  page,
}) => {
  await page.setViewportSize({ width: 320, height: 835 });
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=companion");
  await page
    .getByRole("navigation", { name: "画面の切り替え" })
    .getByRole("button", { name: "観察仲間", exact: true })
    .press("Enter");
  const companion = page.getByRole("region", { name: "観察仲間", exact: true });
  const tabs = companion.getByRole("navigation", { name: "観察仲間の表示" });
  await expect(tabs.getByRole("button")).toHaveText(["チャット", "観察日誌"]);
  await expect(
    companion.getByText("この対象のチャットはまだありません。"),
  ).toBeVisible();
  await expect(
    companion.getByLabel("観察仲間が使う登録済みモデル"),
  ).toHaveCount(0);
  await expect(companion.getByLabel("公開記録の検索語")).toBeHidden();
  await companion.getByRole("button", { name: "観察仲間の設定" }).focus();
  await page.keyboard.press("Tab");
  await expect(tabs.getByRole("button", { name: "チャット" })).toBeFocused();
  await page.keyboard.press("Tab");
  const diary = tabs.getByRole("button", { name: "観察日誌" });
  await expect(diary).toBeFocused();
  await page.keyboard.press("Space");
  await expect(diary).toHaveAttribute("aria-pressed", "true");
  await expect(
    companion.getByText("保存された日誌はありません。"),
  ).toBeVisible();
  await expect(
    companion.getByRole("spinbutton", { name: "開始" }),
  ).toBeHidden();
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(320);
});

test("diary progress is place-specific and viewing it is read-only", async ({
  page,
  context,
  baseURL,
}) => {
  const externalRequests = [];
  await context.route("**/*", (route) => {
    if (new URL(route.request().url()).origin === baseURL)
      return route.continue();
    externalRequests.push(route.request().url());
    return route.abort();
  });
  await page.setViewportSize({ width: 320, height: 835 });
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=companion");
  await page.evaluate(() => {
    const fixture = window.companionFixture;
    const places = [
      { id: "diary-a", name: "庭", unread: 4, publicTurns: 14 },
      { id: "diary-b", name: "庭", unread: 0, publicTurns: 13 },
      { id: "diary-empty", name: "空の場", unread: 0, publicTurns: 0 },
    ];
    fixture.setTree(() => [
      {
        id: "diary-world",
        name: "日誌の世界",
        unread: 4,
        publicTurns: 27,
        places,
      },
      {
        id: "empty-world",
        name: "場のない世界",
        unread: 0,
        publicTurns: 0,
        places: [],
      },
    ]);
    fixture.setDiaryPositions(({ worldId, placeId }) =>
      worldId === "diary-world"
        ? places
            .filter((place) => !placeId || place.id === placeId)
            .map((place) => ({
              placeId: place.id,
              through: { "diary-a": 12, "diary-b": 13, "diary-empty": 0 }[
                place.id
              ],
              waitingForPublicTurn: place.id === "diary-a",
            }))
        : [],
    );
  });
  await page
    .getByRole("navigation", { name: "画面の切り替え" })
    .getByRole("button", { name: "観察仲間", exact: true })
    .press("Enter");
  const companion = page.getByRole("region", { name: "観察仲間", exact: true });
  const tree = companion.getByRole("navigation", {
    name: "観察仲間の世界と場",
  });
  const progress = companion.getByRole("region", {
    name: "日誌の連続確認位置",
  });
  await expect(progress).toBeHidden();
  await companion
    .getByRole("button", { name: "観察日誌", exact: true })
    .press("Space");
  const rows = progress.getByRole("listitem");
  const a = "庭（1） · ターン 1〜12 まで · 続きの確認が保留";
  const b = "庭（2） · ターン 1〜13 まで";
  await expect(rows).toHaveText([a, b, "空の場 · 連続確認済みなし"]);
  await expect(
    companion.getByRole("region", { name: "未確認区間の候補" }),
  ).toBeVisible();
  await expect(
    companion.getByText("保存された日誌はありません。"),
  ).toBeVisible();
  await tree
    .getByRole("button", { name: "庭（2）、未確認 0 ターン" })
    .press("Enter");
  await expect(rows).toHaveText([b]);
  await tree
    .getByRole("button", { name: "庭（1）、未確認 4 ターン" })
    .press("Enter");
  await expect(rows).toHaveText([a]);
  await tree
    .getByRole("button", { name: "場のない世界、未確認 0 ターン" })
    .press("Enter");
  await expect(
    progress.getByText("この世界に対象の場はありません。"),
  ).toBeVisible();
  await tree
    .getByRole("button", { name: "日誌の世界、未確認 4 ターン" })
    .press("Enter");
  await expect(rows).toHaveText([a, b, "空の場 · 連続確認済みなし"]);
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(320);

  const { actions, targets, commands } = await page.evaluate(() => {
    const { calls, resourceCalls } = window.companionFixture;
    return {
      actions: [...new Set(calls.map(({ action }) => action))].sort(),
      targets: calls
        .filter(({ action }) => action === "diaryCandidate")
        .map(({ target }) => target),
      commands: resourceCalls.map(({ command }) => command),
    };
  });
  expect(actions).toEqual([
    "approval",
    "diaryCandidate",
    "history",
    "profile",
    "tree",
  ]);
  expect(targets).toEqual([
    { worldId: "diary-world", placeId: null },
    { worldId: "diary-world", placeId: "diary-b" },
    { worldId: "diary-world", placeId: "diary-a" },
    { worldId: "empty-world", placeId: null },
    { worldId: "diary-world", placeId: null },
  ]);
  expect(commands).not.toContain("select_observation_scope");
  expect(externalRequests).toEqual([]);
});

test("companion and usage keep an explicit empty-world state", async ({
  page,
}) => {
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=companion");
  await page.evaluate(() => window.companionFixture.setTree(() => []));
  const nav = page.getByRole("navigation", { name: "画面の切り替え" });
  await nav.getByRole("button", { name: "観察仲間", exact: true }).click();
  const companion = page.getByRole("region", { name: "観察仲間", exact: true });
  const empty = "まだ世界がありません。箱庭画面で世界を登録できます。";
  await expect(companion.getByText(empty)).toBeVisible();
  await nav.getByRole("button", { name: "利用量", exact: true }).click();
  const usage = page.getByRole("region", { name: "観察仲間の利用量" });
  await expect(usage.getByText(empty)).toBeVisible();
  await expect(
    usage.getByLabel("観察仲間の予算・利用実績を表示する世界"),
  ).toHaveCount(0);
  const actions = await page.evaluate(() =>
    window.companionFixture.calls.map(({ action }) => action),
  );
  expect(new Set(actions)).toEqual(new Set(["approval", "profile", "tree"]));
});

for (const width of [410, 1182]) {
  test(
    "companion keeps a confirmed diary in the original target at " +
      width +
      "px",
    async ({ page, context, baseURL }) => {
      const externalRequests = [];
      await context.route("**/*", (route) => {
        if (new URL(route.request().url()).origin === baseURL)
          return route.continue();
        externalRequests.push(route.request().url());
        return route.abort();
      });
      await page.setViewportSize({ width, height: 835 });
      await page.goto("/ui/tests/fixtures/resource-ui.html?scene=companion");
      const calls = () => page.evaluate(() => window.companionFixture.calls);
      const nav = page.getByRole("navigation", { name: "画面の切り替え" });
      await nav.getByRole("button", { name: "観察仲間" }).press("Enter");
      const companion = page.getByRole("region", {
        name: "観察仲間",
        exact: true,
      });
      const tree = companion.getByRole("navigation", {
        name: "観察仲間の世界と場",
      });
      await expect(
        companion.getByRole("heading", { name: "監視文鳥" }),
      ).toBeVisible();
      await expect(
        tree.getByRole("button", { name: "窓辺の箱庭、未確認 1 ターン" }),
      ).toBeVisible();
      await expect(
        tree.getByRole("button", { name: "同名の庭、未確認 1 ターン" }),
      ).toHaveCount(2);
      await tree
        .getByRole("button", { name: "同名の庭、未確認 1 ターン" })
        .first()
        .press("Enter");
      await expect(companion.getByLabel("観察仲間の現在の対象")).toHaveText(
        "窓辺の箱庭 / 同名の庭",
      );
      await companion
        .getByRole("button", { name: "観察日誌", exact: true })
        .click();
      await expect(
        companion.getByText("保存された日誌はありません。"),
      ).toBeVisible();
      await expect(
        companion.getByRole("region", { name: "未確認区間の候補" }),
      ).toContainText("候補 1 ターン");
      expect(
        (await calls()).some((call) =>
          ["review", "approve"].includes(call.action),
        ),
      ).toBe(false);

      await companion.getByRole("button", { name: "観察仲間の設定" }).click();

      const settings = page.locator("#settings-companion");
      await settings.getByRole("textbox", { name: "名前" }).fill("見張り猫");
      await settings
        .getByRole("spinbutton", { name: "MEMORY 容量（バイト）" })
        .fill("0");
      await settings
        .getByLabel("観察仲間が使う登録済みモデル")
        .selectOption({ index: 1 });
      await settings
        .getByRole("button", { name: "プロフィールを保存" })
        .click();
      await expect(
        page.locator(".success-toast").getByRole("status"),
      ).toContainText("プロフィールを保存しました。");
      await nav.getByRole("button", { name: "観察仲間", exact: true }).click();
      await expect(
        companion.getByRole("heading", { name: "見張り猫" }),
      ).toBeVisible();
      await companion
        .getByRole("button", { name: "経過を報告してもらう" })
        .click();
      const review = companion.getByRole("region", {
        name: "観察仲間の送信確認",
      });
      await expect(
        review.getByText("窓辺の箱庭 / 同名の庭 · 観察日誌"),
      ).toBeVisible();
      expect(
        (await calls()).filter((call) => call.action === "approve"),
      ).toHaveLength(0);
      await review.getByRole("button", { name: "承認して送信" }).click();
      await expect
        .poll(() => page.evaluate(() => window.companionFixture.ready()))
        .toBe(true);
      await tree
        .getByRole("button", { name: "遠い箱庭、未確認 1 ターン" })
        .click();
      await expect(companion.getByLabel("観察仲間の現在の対象")).toHaveText(
        "遠い箱庭 / 世界全体",
      );
      await page.evaluate(() => window.companionFixture.release());
      await expect(review).toHaveCount(0);
      await expect(
        companion.getByText("保存された日誌はありません。"),
      ).toBeVisible();

      await tree
        .getByRole("button", { name: "同名の庭、未確認 0 ターン" })
        .click();
      await expect(
        companion.getByText("二角取りの遊びを再開した。"),
      ).toBeVisible();
      await companion
        .getByRole("button", { name: "出典 · 同名の庭 ターン 8" })
        .click();
      await expect(
        companion.getByRole("region", { name: "元の公開記録" }),
      ).toContainText("二角取りの遊びを再開した。");
      await companion
        .getByRole("button", { name: "この出来事について話す" })
        .click();
      await expect(companion.getByLabel("観察仲間に話す")).toHaveValue(
        /元の公開記録/,
      );
      await expect(
        companion.getByText("この対象のチャットはまだありません。"),
      ).toBeVisible();
      await expect(companion.getByLabel("公開記録の検索語")).toHaveCount(0);
      await companion
        .getByRole("button", { name: "返答の送信内容を確認" })
        .click();
      await expect(review).toContainText("チャット");
      expect((await calls()).at(-1)).toMatchObject({
        action: "review",
        request: {
          mode: "chat",
          search: { keyword: "", from: null, through: null },
          source: { position: 8 },
        },
      });
      await review.getByRole("button", { name: "送信確認を取り消す" }).click();
      expect(
        (await calls()).filter((call) => call.action === "approve"),
      ).toHaveLength(1);
      expect(externalRequests).toEqual([]);
      expect(
        await page.evaluate(() => document.documentElement.scrollWidth),
      ).toBeLessThanOrEqual(width + 2);

      await nav.getByRole("button", { name: "利用量", exact: true }).click();
      await page.getByRole("link", { name: "観察仲間の利用量" }).click();
      const usage = page.getByRole("region", { name: "観察仲間の利用量" });
      await expect(
        usage.getByRole("heading", { name: "観察仲間の利用実績" }),
      ).toBeVisible();
      await expect(usage.getByText("43 トークン")).toBeVisible();
      await expect(companion).toBeHidden();
    },
  );
}

test("companion correction preserves the exact previous usage", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=companion&usagePrecision=1",
  );
  const nav = page.getByRole("navigation", { name: "画面の切り替え" });
  await nav.getByRole("button", { name: "利用量", exact: true }).click();
  await page.getByRole("link", { name: "観察仲間の利用量" }).click();
  const usage = page.getByRole("region", { name: "観察仲間の利用実績" });
  const execution = usage.getByRole("article");
  await expect(execution).toContainText("9,007,199,254,740,993");
  await expect(execution).toContainText("精算保留");
  await execution.getByText("確認済みの実績を訂正").click();
  await execution
    .getByRole("spinbutton", { name: "確認できた総使用量（トークン）" })
    .fill("6");
  await execution.getByRole("checkbox", { name: /接続先の明細/ }).check();
  await execution.getByRole("button", { name: "この実績で精算する" }).click();
  await expect(execution).toContainText("精算済み");
  await expect(execution).toContainText("実績 6 · 計上 6");
  const args = await page.evaluate(() =>
    window.companionFixture.calls.filter(
      (call) => call.action === "correctUsage",
    ),
  );
  expect(args).toHaveLength(1);
  expect(args[0].review).toMatchObject({
    operationId: "companion-precision-fixture",
    previouslyKnown: "9007199254740993",
    previousRevision: 1,
    confirmedTotal: 6,
    providerEnded: true,
  });
});

test("companion can page and confirm an unknown execution older than 100 records", async ({
  page,
  context,
  baseURL,
}) => {
  const external = [];
  await context.route("**/*", (route) => {
    if (new URL(route.request().url()).origin === baseURL)
      return route.continue();
    external.push(route.request().url());
    return route.abort();
  });
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=companion&olderUsage=1&sameWorldNames=1",
  );
  await page.getByRole("button", { name: "利用量", exact: true }).click();
  const usage = page.getByRole("region", { name: "観察仲間の利用量" });
  const worlds = await page.evaluate(() => window.companionFixture.worlds);
  const world = usage.getByLabel("観察仲間の予算・利用実績を表示する世界");
  await world.selectOption(worlds[0].id);
  const records = usage.getByRole("region", { name: "観察仲間の利用実績" });
  const rows = records.getByRole("article");
  await expect(rows).toHaveCount(20);
  await expect(
    records.getByText("old-model-fixture", { exact: false }),
  ).toHaveCount(0);
  await records.getByRole("button", { name: "古い利用実績" }).click();
  await expect(records.getByText("2 ページ")).toBeVisible();
  await expect(rows).toHaveCount(20);
  const period = records.getByLabel(
    "観察仲間の利用実績を表示する予算期間（UTC）",
  );
  await period.selectOption("companion-closed-fixture");
  await expect(rows).toHaveCount(1);
  const old = rows.filter({ hasText: "old-model-fixture" });
  await expect(old).toContainText("未確定");
  await expect(old).toContainText("精算保留");
  await old.getByText("期間と送信範囲", { exact: true }).click();
  await expect(old).toContainText("companion-closed-fixture");
  await old.getByText("利用実績を確認", { exact: true }).click();
  await old.getByLabel("確認できた総使用量（トークン）").fill("17");
  const settle = old.getByRole("button", { name: "この実績で精算する" });
  await expect(settle).toBeDisabled();
  await old.getByRole("checkbox").check();
  await settle.click();
  await expect(old).toContainText("精算済み");
  const calls = await page.evaluate(() => window.companionFixture.calls);
  expect(
    calls.filter(({ action }) =>
      ["approve", "review", "repairUsage"].includes(action),
    ),
  ).toEqual([]);
  const [write] = calls.filter(({ action }) => action === "correctUsage");
  expect(write.review).toMatchObject({
    worldId: worlds[0].id,
    operationId: "old-unknown-fixture",
    previouslyKnown: null,
    previousRevision: 0,
    confirmedTotal: 17,
    providerEnded: true,
  });
  expect(
    calls.some(
      ({ action, beforeId }) =>
        action === "usagePage" && beforeId === "newer-companion-fixture-19",
    ),
  ).toBe(true);

  await world.selectOption(worlds[1].id);
  await expect(
    records.getByText("old-model-fixture", { exact: false }),
  ).toHaveCount(0);
  await expect(rows.filter({ hasText: "other-world-model" })).toContainText(
    "未確定",
  );
  expect(external).toEqual([]);
});
