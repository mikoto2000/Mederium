import { expect, test } from "@playwright/test";

const loading = "世界と場を読み込んでいます…";
const empty = "まだ世界がありません。箱庭画面で世界を登録できます。";
const failed = "世界と場を読み込めませんでした。";
const world = {
  id: "11111111-1111-4111-8111-111111111111",
  name: "窓辺の箱庭",
  unread: 0,
  publicTurns: 0,
  places: [],
};
const place = {
  id: "22222222-2222-4222-8222-222222222222",
  name: "中庭",
  unread: 1,
  publicTurns: 1,
};

test.beforeEach(async ({ page, context, baseURL }) => {
  await context.route("**/*", (route) =>
    new URL(route.request().url()).origin === baseURL
      ? route.continue()
      : route.abort(),
  );
  await page.clock.install();
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=companion");
});

function screen(page) {
  const nav = page.getByRole("navigation", { name: "画面の切り替え" });
  const companion = page.getByRole("region", { name: "観察仲間", exact: true });
  const tree = companion.getByRole("navigation", {
    name: "観察仲間の世界と場",
  });
  return {
    open: async () => {
      await nav.getByRole("button", { name: "観察仲間" }).click();
      await expect(tree).toBeVisible();
    },
    garden: () =>
      nav.getByRole("button", { name: "箱庭", exact: true }).click(),
    companion,
    tree,
    selection: companion.getByLabel("観察仲間の現在の対象"),
  };
}

function setWorlds(page, worlds) {
  return page.evaluate(
    (worlds) => window.companionFixture.setTree(() => worlds),
    worlds,
  );
}

function holdTree(page) {
  return page.evaluate(() => {
    let release;
    const response = new Promise((resolve) => {
      release = resolve;
    });
    window.companionFixture.setTree(() => response);
    window.releaseCompanionTree = release;
  });
}

function rejectTree(page) {
  return page.evaluate(() =>
    window.companionFixture.setTree(() => {
      throw new Error("synthetic tree failure");
    }),
  );
}

for (const width of [410, 1182]) {
  test(`companion shows an empty tree and selects registered targets at ${width}px`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height: 835 });
    await setWorlds(page, []);
    const { open, garden, companion, tree, selection } = screen(page);
    await open();

    const emptyState = tree.getByText(empty, { exact: true });
    await expect(emptyState).toBeVisible();
    await expect(tree.getByRole("button")).toHaveCount(0);
    await expect(selection).toHaveCount(0);
    await expect(companion).not.toContainText(
      "観察できる世界・場を選んでください。",
    );
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth),
    ).toBeLessThanOrEqual(width + 2);

    await garden();
    await holdTree(page);
    await open();
    await expect(tree.getByText(loading, { exact: true })).toBeVisible();
    await expect(emptyState).toHaveCount(0);
    await page.evaluate(
      (worlds) => window.releaseCompanionTree(worlds),
      [world],
    );
    await setWorlds(page, [world]);
    const worldButton = tree.getByRole("button", {
      name: "窓辺の箱庭、未確認 0 ターン",
    });
    await expect(worldButton).toHaveAttribute("aria-pressed", "true");
    await expect(selection).toHaveText("窓辺の箱庭 / 世界全体");

    await setWorlds(page, [
      { ...world, unread: 1, publicTurns: 1, places: [place] },
    ]);
    await page.clock.runFor(3_000);
    const placeButton = tree
      .getByRole("list")
      .last()
      .getByRole("button", { name: "中庭、未確認 1 ターン" });
    await placeButton.press("Enter");
    await expect(placeButton).toHaveAttribute("aria-pressed", "true");
    await expect(selection).toHaveText("窓辺の箱庭 / 中庭");
    await tree
      .getByRole("button", { name: "窓辺の箱庭、未確認 1 ターン" })
      .click();
    await expect(selection).toHaveText("窓辺の箱庭 / 世界全体");
    const actions = await page.evaluate(() =>
      window.companionFixture.calls.map((call) => call.action),
    );
    expect(
      actions.every((action) =>
        ["profile", "tree", "history", "approval"].includes(action),
      ),
    ).toBe(true);
  });
}

test("companion distinguishes loading and failures and retains a selected place through a failed refresh", async ({
  page,
}) => {
  await holdTree(page);
  const { open, garden, companion, tree, selection } = screen(page);
  await open();
  const loadingState = tree.getByText(loading, { exact: true });
  const emptyState = tree.getByText(empty, { exact: true });
  const failure = tree.getByRole("alert");
  await expect(loadingState).toBeVisible();
  await expect(emptyState).toHaveCount(0);

  await garden();
  await rejectTree(page);
  await open();
  await expect(failure).toHaveText(failed);
  await expect(loadingState).toHaveCount(0);
  await expect(emptyState).toHaveCount(0);
  await expect(companion.getByRole("alert")).toHaveCount(1);
  await expect(companion).not.toContainText("対象を読み込んでいます…");

  await setWorlds(page, []);
  await page.clock.runFor(3_000);
  await expect(emptyState).toBeVisible();
  await expect(failure).toHaveCount(0);

  await rejectTree(page);
  await page.clock.runFor(3_000);
  await expect(failure).toHaveText(failed);
  await expect(emptyState).toHaveCount(0);

  const registered = [{ ...world, unread: 1, publicTurns: 1, places: [place] }];
  await setWorlds(page, registered);
  await page.clock.runFor(3_000);
  const placeButton = tree.getByRole("button", {
    name: "中庭、未確認 1 ターン",
  });
  await placeButton.click();
  await expect(failure).toHaveCount(0);
  await expect(selection).toHaveText("窓辺の箱庭 / 中庭");

  await rejectTree(page);
  await page.clock.runFor(3_000);
  await expect(failure).toHaveText(failed);
  await expect(placeButton).toHaveAttribute("aria-pressed", "true");
  await expect(selection).toHaveText("窓辺の箱庭 / 中庭");

  await setWorlds(page, registered);
  await page.clock.runFor(3_000);
  await expect(failure).toHaveCount(0);
  await expect(placeButton).toHaveAttribute("aria-pressed", "true");
});
