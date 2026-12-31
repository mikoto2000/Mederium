import { expect, test } from "@playwright/test";

const tree = (page) => page.getByRole("region", { name: "世界と場" });
const log = (page) => page.getByRole("log", { name: "場の出来事" });
const open = (page, options = "") =>
  page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=multi-scope&tree&compact" +
      options,
  );
const button = (page, name) => page.getByRole("button", { name, exact: true });
const current = (page) => tree(page).locator('[aria-current="location"]');
const overflow = (page) =>
  tree(page).getByRole("button", { name: /Bの場の在席者を全員表示/ });
const panel = (page) =>
  tree(page).getByRole("region", { name: "Bの場の在席者一覧" });
const calls = (page) => page.evaluate(() => window.worldTreeFixture.calls);

test.beforeEach(async ({ context, baseURL }) => {
  await context.route("**/*", (route) =>
    new URL(route.request().url()).origin === baseURL
      ? route.continue()
      : route.abort(),
  );
});

test("normal observation has a world and place tree beside the conversation", async ({
  page,
}) => {
  await open(page);
  await expect(tree(page)).toBeVisible();
  await expect(current(page)).toHaveText("庭（1）");
  await expect(log(page)).toContainText("Aの場にだけ表示する発話");
  const startingRow = current(page).locator("..");
  await expect(startingRow.getByRole("img", { name: "アリス" })).toBeVisible();
  await expect(startingRow.locator("img")).toHaveJSProperty("naturalWidth", 1);
  const empty = button(tree(page), "庭（2）").locator("..");
  await expect(empty.getByRole("img")).toHaveCount(0);
  await expect(empty.getByRole("button")).toHaveCount(1);

  await button(tree(page), "場のない世界").press("Space");
  await expect(tree(page)).toContainText("場はありません。");
  await button(tree(page), "庭の世界（1）").press("Enter");
  await expect(current(page)).toHaveCount(0);
  await button(tree(page), "庭の世界（1）").press("Enter");
  await expect(current(page)).toHaveText("庭（1）");

  const initialWidth = await log(page).evaluate((node) => node.clientWidth);
  await button(tree(page), "世界と場を閉じる").press("Space");
  await expect(log(page)).toContainText("Aの場にだけ表示する発話");
  expect(await log(page).evaluate((node) => node.clientWidth)).toBeGreaterThan(
    initialWidth,
  );
  await expect(button(tree(page), "世界と場を開く")).toBeFocused();
  await button(tree(page), "世界と場を開く").press("Enter");
  await expect(current(page)).toHaveText("庭（1）");
  expect(await calls(page)).toEqual([]);
});

test("overflow shows all names, stays open across pointer movement and updates with confirmed participation", async ({
  page,
}) => {
  await open(page);
  const world = button(tree(page), "庭の世界（2）");
  await world.click();
  const badge = overflow(page);
  const row = button(tree(page), "Bの場").locator("..");
  const capacity = await row
    .locator(".observation-roster")
    .evaluate((element) => Math.floor(element.clientWidth / 26));
  await page.evaluate(
    (count) => window.worldTreeFixture.setResidents(count),
    capacity,
  );
  await expect(row.getByRole("img")).toHaveCount(capacity);
  await expect(badge).toHaveCount(0);
  await page.evaluate(() => window.worldTreeFixture.setResidents(12));
  await expect(badge).toBeVisible();
  const shown = await row.getByRole("img").count();
  expect(shown).toBeGreaterThan(0);
  await expect(badge).toHaveText(`+${12 - shown}`);
  await badge.hover();
  await expect(panel(page).getByRole("listitem")).toHaveCount(12);
  await expect(panel(page)).toContainText("同名の住人（1）");
  await expect(panel(page)).toContainText("同名の住人（2）");
  await expect(panel(page).getByRole("listitem").nth(1)).toContainText("同");
  await expect(
    panel(page).getByRole("listitem").nth(1).locator("img"),
  ).toHaveCount(0);
  await panel(page).hover();

  await page.evaluate(() => window.worldTreeFixture.setResidents("join"));
  await expect(panel(page).getByRole("listitem")).toHaveCount(13);
  await expect(panel(page)).toContainText("新しい住人");
  await expect(panel(page)).not.toContainText("雨を眺める住人11");
  await expect(badge).toHaveText(`+${13 - shown}`);
  await page.evaluate(() => window.worldTreeFixture.setResidents("leave"));
  await expect(panel(page).getByRole("listitem")).toHaveCount(11);
  await expect(panel(page)).not.toContainText("新しい住人");
  await page.mouse.move(0, 0);
  await expect(panel(page)).toBeHidden();

  await button(tree(page), "Bの場").focus();
  await page.keyboard.press("Tab");
  await expect(badge).toBeFocused();
  await expect(panel(page).getByRole("listitem")).toHaveCount(11);
  await page.keyboard.press("Tab");
  await expect(panel(page)).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(badge).toBeFocused();
  await expect(panel(page)).toBeHidden();
  await expect(current(page)).toHaveText("庭（1）");
  expect(await calls(page)).toEqual([]);
});

test("numbered labels never collide with saved world, place or resident names", async ({
  page,
}) => {
  await open(page, "&names");
  for (const name of ["庭の世界", "庭"]) {
    for (const suffix of [1, 2, 3]) {
      await expect(button(tree(page), `${name}（${suffix}）`)).toHaveCount(1);
    }
  }
  await expect(current(page)).toHaveText("庭（2）");
  await button(tree(page), "庭の世界（3）").click();
  await overflow(page).focus();
  for (const suffix of [1, 2, 3]) {
    await expect(
      panel(page).getByText(`同名の住人（${suffix}）`, { exact: true }),
    ).toHaveCount(1);
  }
  await page.keyboard.press("Escape");
  expect(await calls(page)).toEqual([]);
  await button(tree(page), "庭（3）").click();
  await expect(current(page)).toHaveText("庭（3）");
  await button(tree(page), "庭の世界（3）").click();
  await button(tree(page), "Bの場").click();
  await expect(current(page)).toHaveText("Bの場");
  expect(
    (await calls(page)).map(({ args }) => args.destination.placeId),
  ).toEqual(["second-place", "place-b"]);
  expect((await calls(page)).at(-1).args.destination.worldId).toBe("world-b");
});

test("keyboard focus returns to the place when the focused roster or badge disappears", async ({
  page,
}) => {
  await open(page);
  await button(tree(page), "庭の世界（2）").click();
  const place = button(tree(page), "Bの場");
  await place.focus();
  await page.keyboard.press("Tab");
  await expect(overflow(page)).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(panel(page)).toBeFocused();
  await page.evaluate(() => window.worldTreeFixture.setResidents(2));
  await expect(overflow(page)).toHaveCount(0);
  await expect(place).toBeFocused();
  await expect(place.locator("..").getByRole("img")).toHaveCount(2);

  await page.evaluate(() => window.worldTreeFixture.setResidents(12));
  await page.keyboard.press("Tab");
  await expect(overflow(page)).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(panel(page)).toBeHidden();
  await page.evaluate(() => window.worldTreeFixture.setResidents(0));
  await expect(overflow(page)).toHaveCount(0);
  await expect(place).toBeFocused();
  await expect(place.locator("..").getByRole("img")).toHaveCount(0);
  await expect(current(page)).toHaveText("庭（1）");
  expect(await calls(page)).toEqual([]);
});

test("a shrinking roster returns focus to the world when the place is locked", async ({
  page,
}) => {
  await open(page);
  const world = button(tree(page), "庭の世界（2）");
  await world.click();
  await page.evaluate(() => window.worldTreeFixture.setLifecycle("Paused"));
  await expect(button(tree(page), "Bの場")).toBeDisabled();
  await overflow(page).hover();
  await expect(panel(page)).toBeVisible();
  const unrelated = button(page, "観察");
  await unrelated.focus();
  await page.evaluate(() => window.worldTreeFixture.setResidents(2));
  await expect(overflow(page)).toHaveCount(0);
  await expect(unrelated).toBeFocused();
  await page.mouse.move(0, 0);
  await page.evaluate(() => window.worldTreeFixture.setResidents(12));
  await overflow(page).focus();
  await page.keyboard.press("Tab");
  await expect(panel(page)).toBeFocused();
  await page.evaluate(() => window.worldTreeFixture.setResidents(2));
  await expect(overflow(page)).toHaveCount(0);
  await expect(world).toBeFocused();
  await expect(current(page)).toHaveText("庭（1）");
  expect(await calls(page)).toEqual([]);
});

for (const width of [320, 500]) {
  test(`tree and conversation fit at ${width} CSS pixels`, async ({ page }) => {
    await page.setViewportSize({ width, height: 720 });
    await open(page);
    const toggle = button(tree(page), "世界と場を開く");
    await toggle.press("Enter");
    await expect(current(page)).toHaveText("庭（1）");
    await button(tree(page), "庭の世界（2）").press("Space");
    await overflow(page).focus();
    await expect(panel(page)).toBeVisible();
    const bounds = await panel(page).boundingBox();
    expect(bounds.x).toBeGreaterThanOrEqual(0);
    expect(bounds.x + bounds.width).toBeLessThanOrEqual(width);
    expect(bounds.y + bounds.height).toBeLessThanOrEqual(720);
    await page.keyboard.press("Escape");
    await expect(panel(page)).toBeHidden();
    await expect(log(page)).toContainText("Aの場にだけ表示する発話");
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth),
    ).toBeLessThanOrEqual(width);
    await button(tree(page), "世界と場を閉じる").press("Space");
    await expect(log(page)).toBeInViewport();
    expect(await calls(page)).toEqual([]);
  });
}

test("only explicit place selection writes, and a lost readback retries only the snapshot", async ({
  page,
}) => {
  await open(page);
  await button(tree(page), "庭の世界（2）").click();
  const place = button(tree(page), "Bの場");
  for (const state of ["Running", "Paused", "Stopping"]) {
    await page.evaluate(
      (value) => window.worldTreeFixture.setLifecycle(value),
      state,
    );
    await expect(place).toBeDisabled();
    await overflow(page).hover();
    await expect(panel(page)).toBeVisible();
    await page.mouse.move(0, 0);
    expect(await calls(page)).toEqual([]);
  }

  await page.evaluate(() => {
    window.worldTreeFixture.setLifecycle("Stopped");
    window.worldTreeFixture.staleNextSelection();
  });
  await place.press("Enter");
  await expect(page.getByRole("alert")).toContainText("別の処理や設定の変更");
  await expect(current(page)).toHaveText("庭（1）");
  await expect(log(page)).toContainText("Aの場にだけ表示する発話");
  expect(await calls(page)).toHaveLength(1);

  await page.evaluate(() => window.worldTreeFixture.failNextReadback());
  await place.click();
  const retry = button(page, "状態を読み込み直す");
  await expect(retry).toBeVisible();
  await expect(place).toBeDisabled();
  await retry.press("Enter");
  await expect(current(page)).toHaveText("Bの場");
  await expect(log(page)).toContainText("Bの場にだけ表示する発話");
  await expect(log(page)).not.toContainText("Aの場にだけ表示する発話");
  const commands = await calls(page);
  expect(commands).toHaveLength(2);
  for (const event of commands) {
    expect(event).toMatchObject({
      command: "select_observation_scope",
      args: {
        destination: {
          worldId: "world-b",
          worldRevision: 1,
          placeId: "place-b",
          placeRevision: 1,
        },
      },
    });
  }
});

test("the companion browsing target and normal observation tree remain independent", async ({
  page,
}) => {
  await open(page, "&companionScope");
  const nav = page.getByRole("navigation", { name: "画面の切り替え" });
  const companionTab = button(nav, "観察仲間");
  const observeTab = button(nav, "観察");
  const companion = page.getByRole("region", { name: "観察仲間", exact: true });
  const selected = companion.getByLabel("観察仲間の現在の対象");

  await expect(current(page)).toHaveText("庭（1）");
  await expect(log(page)).toContainText("Aの場にだけ表示する発話");
  await companionTab.press("Enter");
  await button(companion, "Bの場、未確認 0 ターン").press("Space");
  await expect(selected).toHaveText("庭の世界（2） / Bの場");
  await expect(
    companion.getByText("この対象のチャットはまだありません。"),
  ).toBeVisible();
  expect(await calls(page)).toEqual([]);

  await observeTab.press("Enter");
  await expect(current(page)).toHaveText("庭（1）");
  await expect(log(page)).toContainText("Aの場にだけ表示する発話");
  await button(tree(page), "庭（2）").press("Enter");
  await expect(current(page)).toHaveText("庭（2）");
  await companionTab.press("Enter");
  await expect(selected).toHaveText("庭の世界（2） / Bの場");
  await observeTab.press("Enter");
  await expect(current(page)).toHaveText("庭（2）");
  expect(await calls(page)).toMatchObject([
    {
      command: "select_observation_scope",
      args: { destination: { placeId: "second-place", placeRevision: 1 } },
    },
  ]);
});

test("compact round trip keeps the selected scope and returns focus to the normal control", async ({
  page,
}) => {
  await open(page);
  await button(page, "コンパクト表示").click();
  await expect(tree(page)).toHaveCount(0);
  await expect(page.getByRole("region", { name: "観察の内容" })).toContainText(
    "Aの場にだけ表示する発話",
  );
  await button(page, "通常表示に戻る").press("Enter");
  await expect(button(page, "コンパクト表示")).toBeFocused();
  await expect(current(page)).toHaveText("庭（1）");
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "set_observation_window_mode",
    "set_observation_window_mode",
  ]);
});
