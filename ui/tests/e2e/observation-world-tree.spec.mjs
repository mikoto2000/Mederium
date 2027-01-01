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
const gardenTree = (page) =>
  page.getByRole("complementary", { name: "世界と場" });
const gardenBranch = (page, name) =>
  button(gardenTree(page), `場を追加 — ${name}`)
    .locator("..")
    .locator(".tree-toggle");
const firstWorldId = "11111111-1111-4111-8111-111111111111";
const firstPlaceId = "22222222-2222-4222-8222-222222222222";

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

test("expansion survives same-world and cross-world selections", async ({
  page,
}) => {
  await open(page);
  const worldA = button(tree(page), "庭の世界（1）");
  const worldB = button(tree(page), "庭の世界（2）");
  const empty = button(tree(page), "場のない世界");
  await worldB.press("Enter");
  await empty.press("Space");
  await button(tree(page), "庭（2）").press("Enter");
  await expect(current(page)).toHaveText("庭（2）");
  await expect(log(page)).not.toContainText("Aの場にだけ表示する発話");
  await expect(worldB).toHaveAttribute("aria-expanded", "true");
  await expect(empty).toHaveAttribute("aria-expanded", "true");

  await button(tree(page), "Bの場").press("Enter");
  await expect(current(page)).toHaveText("Bの場");
  await expect(log(page)).toContainText("Bの場にだけ表示する発話");
  await expect(worldA).toHaveAttribute("aria-expanded", "true");
  await worldA.press("Space");
  await button(page, "箱庭").press("Enter");
  await gardenBranch(page, "庭の世界（1）").press("Space");
  await button(gardenTree(page), "庭（1）").press("Enter");
  expect(await calls(page)).toHaveLength(2);
  await button(page.locator(".garden-detail"), "この場を観察する").press(
    "Enter",
  );
  await expect(log(page)).toContainText("Aの場にだけ表示する発話");
  await expect(log(page)).not.toContainText("Bの場にだけ表示する発話");
  await expect(worldA).toHaveAttribute("aria-expanded", "false");
  await expect(worldB).toHaveAttribute("aria-expanded", "true");
  await expect(empty).toHaveAttribute("aria-expanded", "true");
  await expect(current(page)).toHaveCount(0);
  await worldA.press("Enter");
  await expect(current(page)).toHaveText("庭（1）");
  const destinations = (await calls(page)).map(({ command, args }) => {
    expect(command).toBe("select_observation_scope");
    expect(args.destination).toMatchObject({
      worldRevision: 1,
      placeRevision: 1,
    });
    return [args.destination.worldId, args.destination.placeId];
  });
  expect(destinations).toEqual([
    [firstWorldId, "second-place"],
    ["world-b", "place-b"],
    [firstWorldId, firstPlaceId],
  ]);
});

test("world IDs preserve expansion through updates and discard deleted branches", async ({
  page,
}) => {
  await open(page);
  const worldA = { id: firstWorldId, name: "庭の世界" };
  const worldB = { id: "world-b", name: "新しい名前の世界" };
  const added = { id: "added-world", name: "追加した世界" };
  const setWorldList = (items) =>
    page.evaluate(
      (worlds) => window.worldTreeFixture.setWorldList(worlds),
      items,
    );

  await button(tree(page), "庭の世界（1）").press("Enter");
  await button(tree(page), "庭の世界（2）").press("Space");
  const place = button(tree(page), "Bの場");
  await page.evaluate(() => window.worldTreeFixture.failNextRead());
  await expect(place).toBeDisabled();
  await page.evaluate(() => window.worldTreeFixture.setResidents(1));
  await expect(place).toBeEnabled();
  await expect(place.locator("..").getByRole("img")).toHaveCount(1);

  await setWorldList([worldB, added, worldA]);
  await expect(button(tree(page), worldB.name)).toHaveAttribute(
    "aria-expanded",
    "true",
  );
  await expect(button(tree(page), worldA.name)).toHaveAttribute(
    "aria-expanded",
    "false",
  );
  await expect(button(tree(page), added.name)).toHaveAttribute(
    "aria-expanded",
    "false",
  );
  await expect(button(tree(page), "場のない世界")).toHaveCount(0);
  await button(page, "箱庭").press("Enter");
  await gardenBranch(page, worldB.name).press("Enter");
  await expect(gardenBranch(page, worldB.name)).toHaveAttribute(
    "aria-expanded",
    "true",
  );
  await setWorldList(null);
  await expect(gardenBranch(page, worldB.name)).toHaveCount(0);
  await expect(gardenBranch(page, worldA.name)).toHaveAttribute(
    "aria-expanded",
    "true",
  );
  await setWorldList([worldA, worldB, added]);
  await expect(gardenBranch(page, worldB.name)).toHaveAttribute(
    "aria-expanded",
    "true",
  );
  await button(page, "観察").press("Enter");
  await expect(button(tree(page), worldB.name)).toHaveAttribute(
    "aria-expanded",
    "true",
  );
  await expect(button(tree(page), worldA.name)).toHaveAttribute(
    "aria-expanded",
    "false",
  );
  await setWorldList([worldA, added]);
  await expect(button(tree(page), worldB.name)).toHaveCount(0);
  await setWorldList([worldB, worldA, added]);
  await expect(button(tree(page), worldB.name)).toHaveAttribute(
    "aria-expanded",
    "false",
  );
  await button(page, "箱庭").press("Enter");
  await expect(gardenBranch(page, worldB.name)).toHaveAttribute(
    "aria-expanded",
    "false",
  );
  expect(await calls(page)).toEqual([]);
});

for (const width of [320, 390, 500, 1182]) {
  test(`each tab keeps its own expansion and keyboard controls at ${width}px`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height: 720 });
    await open(page);
    const showObservation = button(tree(page), "世界と場を開く");
    const hideObservation = button(tree(page), "世界と場を閉じる");
    if (width <= 680) await showObservation.press("Enter");
    await button(tree(page), "庭の世界（1）").press("Space");
    await button(tree(page), "庭の世界（2）").press("Enter");
    await hideObservation.press("Space");
    await expect(showObservation).toBeFocused();
    await button(page, "箱庭").press("Enter");
    const gardenA = gardenBranch(page, "庭の世界（1）");
    const gardenB = gardenBranch(page, "庭の世界（2）");
    await expect(gardenA).toHaveAttribute("aria-expanded", "true");
    await expect(gardenB).toHaveAttribute("aria-expanded", "false");
    await gardenB.press("Space");
    const hideGarden = button(gardenTree(page), "箱庭一覧を閉じる");
    const showGarden = button(gardenTree(page), "箱庭一覧を開く");
    await hideGarden.press("Enter");
    await expect(showGarden).toBeFocused();
    await expect(gardenB).toHaveCount(0);
    const addWorld = button(gardenTree(page), "世界を追加");
    await page.keyboard.press("Tab");
    await expect(addWorld).toBeFocused();
    await addWorld.press("Enter");
    await expect(
      page.getByRole("textbox", { name: "新しい世界の名前" }),
    ).toBeFocused();
    await button(page, "取り消す").click();
    await expect(addWorld).toBeFocused();
    await expect(page.locator(".garden-detail h3").first()).toHaveText(
      "庭の世界（1）",
    );
    expect(
      await gardenTree(page).evaluate((node) => node.scrollWidth),
    ).toBeLessThanOrEqual(
      await gardenTree(page).evaluate((node) => node.clientWidth),
    );
    await button(page, "観察").press("Enter");
    await expect(showObservation).toBeVisible();
    await page.setViewportSize({
      width: width <= 680 ? 1182 : 390,
      height: 720,
    });
    await expect(showObservation).toBeVisible();
    await showObservation.press("Enter");
    await page.setViewportSize({ width, height: 720 });
    await expect(hideObservation).toBeVisible();
    await expect(button(tree(page), "庭の世界（1）")).toHaveAttribute(
      "aria-expanded",
      "false",
    );
    await expect(button(tree(page), "庭の世界（2）")).toHaveAttribute(
      "aria-expanded",
      "true",
    );
    expect(
      await page.locator("html").evaluate((node) => node.scrollWidth),
    ).toBeLessThanOrEqual(width);
    await button(page, "箱庭").press("Enter");
    await expect(showGarden).toBeVisible();
    await showGarden.press("Space");
    await expect(gardenA).toHaveAttribute("aria-expanded", "true");
    await expect(gardenB).toHaveAttribute("aria-expanded", "true");
    expect(
      await page.locator("html").evaluate((node) => node.scrollWidth),
    ).toBeLessThanOrEqual(width);
    expect(await calls(page)).toEqual([]);
  });
}

test("garden branches, list and detail survive an explicit observation scope remount", async ({
  page,
}) => {
  await open(page);
  await button(page, "箱庭").press("Enter");
  const worldA = gardenBranch(page, "庭の世界（1）");
  const worldB = gardenBranch(page, "庭の世界（2）");
  const detail = page.locator(".garden-detail");
  await button(gardenTree(page), "庭（2）").press("Enter");
  await expect(
    detail.getByRole("heading", { name: "庭（2）", exact: true }),
  ).toBeVisible();
  await worldA.press("Space");
  await expect(
    detail.getByRole("heading", { name: "庭（2）", exact: true }),
  ).toBeVisible();

  await button(gardenTree(page), "庭の世界（2）").press("Enter");
  await expect(
    detail.getByRole("heading", { name: "庭の世界（2）", exact: true }),
  ).toBeVisible();
  await expect(worldB).toHaveAttribute("aria-expanded", "false");
  await worldB.press("Space");
  await button(gardenTree(page), "Bの場").press("Enter");
  await expect(
    detail.getByRole("heading", { name: "Bの場", exact: true }),
  ).toBeVisible();
  await button(gardenTree(page), "箱庭一覧を閉じる").press("Enter");
  await expect(
    detail.getByRole("heading", { name: "Bの場", exact: true }),
  ).toBeVisible();
  await button(page, "観察").press("Enter");
  await expect(current(page)).toHaveText("庭（1）");
  await expect(log(page)).toContainText("Aの場にだけ表示する発話");
  expect(await calls(page)).toEqual([]);

  await button(page, "箱庭").press("Enter");
  await expect(button(gardenTree(page), "箱庭一覧を開く")).toBeVisible();
  await expect(
    detail.getByRole("heading", { name: "Bの場", exact: true }),
  ).toBeVisible();
  await button(detail, "この場を観察する").press("Enter");
  await expect(log(page)).toContainText("Bの場にだけ表示する発話");
  const observationWorldB = button(tree(page), "庭の世界（2）");
  await expect(observationWorldB).toHaveAttribute("aria-expanded", "false");
  await expect(current(page)).toHaveCount(0);
  await observationWorldB.press("Space");
  await expect(current(page)).toHaveText("Bの場");
  expect(await calls(page)).toEqual([
    {
      command: "select_observation_scope",
      args: expect.objectContaining({
        destination: {
          worldId: "world-b",
          worldRevision: 1,
          placeId: "place-b",
          placeRevision: 1,
        },
      }),
    },
  ]);

  await button(page, "箱庭").press("Enter");
  await expect(
    detail.getByRole("heading", { name: "Bの場", exact: true }),
  ).toBeVisible();
  await button(gardenTree(page), "箱庭一覧を開く").press("Space");
  await expect(worldA).toHaveAttribute("aria-expanded", "false");
  await expect(worldB).toHaveAttribute("aria-expanded", "true");
  await expect(button(gardenTree(page), "Bの場")).toHaveAttribute(
    "aria-current",
    "true",
  );
  expect(await calls(page)).toHaveLength(1);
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
  await button(tree(page), "庭の世界（1）").press("Space");
  await button(tree(page), "庭の世界（2）").press("Enter");
  await button(tree(page), "世界と場を閉じる").press("Enter");
  await button(page, "コンパクト表示").click();
  await expect(tree(page)).toHaveCount(0);
  await expect(page.getByRole("region", { name: "観察の内容" })).toContainText(
    "Aの場にだけ表示する発話",
  );
  await button(page, "通常表示に戻る").press("Enter");
  await expect(button(page, "コンパクト表示")).toBeFocused();
  await button(tree(page), "世界と場を開く").press("Enter");
  await expect(button(tree(page), "庭の世界（1）")).toHaveAttribute(
    "aria-expanded",
    "false",
  );
  await expect(button(tree(page), "庭の世界（2）")).toHaveAttribute(
    "aria-expanded",
    "true",
  );
  await button(tree(page), "庭の世界（1）").press("Space");
  await expect(current(page)).toHaveText("庭（1）");
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "set_observation_window_mode",
    "set_observation_window_mode",
  ]);
});
