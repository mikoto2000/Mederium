import { expect, test } from "@playwright/test";

const button = (page, name) => page.getByRole("button", { name, exact: true });
const tree = (page) => page.getByRole("complementary", { name: "世界と場" });
const placeButtons = (page) =>
  tree(page).getByRole("button", { name: /^場を追加 — / });
const calls = (page) => page.evaluate(() => window.gardenAdditions.calls);

test.beforeEach(async ({ context, baseURL }) => {
  await context.route("**/*", (route) =>
    new URL(route.request().url()).origin === baseURL
      ? route.continue()
      : route.abort(),
  );
});

async function openGarden(page, empty = false) {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=garden-additions" +
      (empty ? "-empty" : ""),
  );
  await button(page, "箱庭").click();
  await expect(
    tree(page).getByRole("heading", { name: "箱庭一覧" }),
  ).toBeVisible();
}

for (const width of [1182, 860, 500, 390, 320]) {
  test(`addition buttons align and fit at ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 720 });
    await openGarden(page);
    await expect(button(page, "世界と場を追加")).toHaveCount(0);
    const add = button(tree(page), "世界を追加");
    const places = placeButtons(page);
    await expect(places).toHaveCount(3);
    const edge = (await add.boundingBox()).x + (await add.boundingBox()).width;
    for (const target of [add, ...(await places.all())]) {
      const box = await target.boundingBox();
      expect(box.width).toBeGreaterThanOrEqual(32);
      expect(box.height).toBeGreaterThanOrEqual(32);
      expect(Math.abs(box.x + box.width - edge)).toBeLessThanOrEqual(1);
      await target.click({ trial: true });
    }
    await places.last().click();
    await expect(
      page.getByRole("textbox", { name: "新しい場の名前" }),
    ).toBeFocused();
    expect(
      await page.locator("html").evaluate((element) => element.scrollWidth),
    ).toBeLessThanOrEqual(width);
  });
}

test("world expansion, selection and addition work at a direct 390px viewport", async ({
  page,
}) => {
  await page.setViewportSize({ width: 390, height: 660 });
  await openGarden(page);
  expect(await page.evaluate(() => innerWidth)).toBe(390);
  const garden = tree(page);
  const world = garden.getByRole("button", { name: /^長い世界の名前.*（1）$/ });
  const row = world.locator("..");
  const toggle = row.locator("button[aria-expanded]");
  const addPlace = row.getByRole("button", { name: /^場を追加 — / });
  const place = button(garden, "庭");
  const mark = world.locator('.world-mark[aria-hidden="true"]');
  await expect(world).toHaveAttribute("aria-current", "true");
  await expect(mark).toBeInViewport({ ratio: 1 });
  await expect(world).toHaveAccessibleName(/^長い世界の名前/);
  await expect(world).toHaveAttribute("title", /^長い世界の名前/);
  for (const control of [toggle, world, addPlace]) {
    await control.click({ trial: true });
  }
  const [toggleBox, worldBox, addBox] = await Promise.all(
    [toggle, world, addPlace].map((control) => control.boundingBox()),
  );
  expect(toggleBox.x + toggleBox.width).toBeLessThanOrEqual(worldBox.x);
  expect(worldBox.x + worldBox.width).toBeLessThanOrEqual(addBox.x);
  expect(
    await garden.evaluate(
      (element) => element.scrollWidth - element.clientWidth,
    ),
  ).toBe(0);

  await toggle.focus();
  await page.keyboard.press("Enter");
  await expect(toggle).toHaveAttribute("aria-expanded", "false");
  await expect(place).toHaveCount(0);
  await page.keyboard.press("Enter");
  await expect(toggle).toHaveAttribute("aria-expanded", "true");
  await place.click();
  await expect(place).toHaveAttribute("aria-current", "true");
  await toggle.focus();
  await page.keyboard.press("Tab");
  await expect(world).toBeFocused();
  await expect(world).toHaveCSS("outline-style", "solid");
  await page.keyboard.press("Enter");
  await expect(world).toHaveAttribute("aria-current", "true");
  await page.keyboard.press("Tab");
  await expect(addPlace).toBeFocused();
  await expect(addPlace.locator(".garden-add-label")).toBeInViewport({
    ratio: 1,
  });
  await page.keyboard.press("Space");
  await expect(
    page.getByRole("textbox", { name: "新しい場の名前" }),
  ).toBeFocused();
  await button(page, "取り消す").click();
  await expect(addPlace).toBeFocused();
  await expect(world).toHaveAttribute("aria-current", "true");
  await expect(toggle).toHaveAttribute("aria-expanded", "true");
  expect(await calls(page)).toEqual([]);
});

test("keyboard focus shows both addition labels in the narrow garden", async ({
  page,
}) => {
  await page.setViewportSize({ width: 320, height: 720 });
  await openGarden(page);
  const addWorld = button(tree(page), "世界を追加");
  const addPlace = placeButtons(page).nth(1);
  const worldLabel = addWorld.locator(".garden-add-label");
  const placeLabel = addPlace.locator(".garden-add-label");
  await expect(worldLabel).toBeHidden();
  await expect(placeLabel).toBeHidden();
  const headerButton = await addWorld.boundingBox();
  const edge = headerButton.x + headerButton.width;

  await addWorld.focus();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Shift+Tab");
  await expect(addWorld).toBeFocused();
  await expect(worldLabel).toBeInViewport();
  await expect(worldLabel).toHaveText("世界を追加");

  const row = addPlace.locator("..");
  await row.getByRole("button", { name: "場の一覧を開く" }).focus();
  await page.keyboard.press("Tab");
  await expect(row.locator(".tree-world-name")).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(addPlace).toBeFocused();
  await expect(worldLabel).toBeHidden();
  await expect(placeLabel).toBeInViewport();
  await expect(placeLabel).toHaveText("場を追加");
  const target = await addPlace.boundingBox();
  const label = await placeLabel.boundingBox();
  const rowBox = await row.boundingBox();
  expect(Math.abs(target.x + target.width - edge)).toBeLessThanOrEqual(1);
  expect(label.y).toBeGreaterThanOrEqual(target.y + target.height);
  expect(label.y + label.height).toBeLessThanOrEqual(rowBox.y + rowBox.height);
  expect(
    await tree(page).evaluate((element) => element.scrollWidth),
  ).toBeLessThanOrEqual(
    await tree(page).evaluate((element) => element.clientWidth),
  );
  expect(await calls(page)).toEqual([]);
});

test("keyboard and mouse add to the explicit same-name world without opening or selecting it", async ({
  page,
}) => {
  await openGarden(page);
  const preparation = button(page, "観察をはじめる準備");
  await expect(preparation).toBeVisible();
  await updateSnapshot(page, {
    observationPreparation: "Ready",
    startPreparation: [],
  });
  await expect(preparation).toHaveCount(0);
  const actions = page.locator(".management-actions");
  await expect(actions).toHaveCount(0);
  const observedScope = () =>
    page.evaluate(() => {
      const catalog = window.gardenAdditions.snapshot.catalog;
      return [catalog.world.id, catalog.place.id];
    });
  const originalScope = await observedScope();
  const selectedWorld = tree(page).getByRole("button", {
    name: /^長い世界の名前.*（1）$/,
  });
  await expect(selectedWorld).toHaveAttribute("aria-current", "true");
  const add = placeButtons(page).nth(1);
  const name = (await add.getAttribute("aria-label")).split(" — ")[1];
  expect(name).toMatch(/（2）$/);
  const row = add.locator("..");
  const toggle = row.getByRole("button", { name: /場の一覧を開く/ });
  await expect(toggle).toHaveAttribute("aria-expanded", "false");
  const detail = page.locator(".garden-detail > h3");
  const original = await detail.textContent();
  const otherWorld = button(row, name);
  await toggle.focus();
  await page.keyboard.press("Tab");
  await expect(otherWorld).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(add).toBeFocused();
  await expect(add).toHaveCSS("outline-style", "solid");
  await page.keyboard.press("Shift+Tab");
  await expect(otherWorld).toBeFocused();
  await page.keyboard.press("Tab");
  await page.keyboard.press("Space");
  const input = page.getByRole("textbox", { name: "新しい場の名前" });
  await expect(input).toBeFocused();
  await expect(page.getByText(`${name}の場`, { exact: true })).toBeVisible();
  await expect(detail).toHaveText(original);
  await expect(toggle).toHaveAttribute("aria-expanded", "false");
  expect(await calls(page)).toEqual([]);
  await button(page, "取り消す").click();
  await expect(add).toBeFocused();
  await add.click();
  await input.fill("  第二の場  ");
  await input.press("Enter");
  await expect(page.getByRole("status")).toContainText(
    "この世界に場を登録しました",
  );
  await expect(add).toBeFocused();
  await expect(toggle).toHaveAttribute("aria-expanded", "false");
  await expect(detail).toHaveText(original);
  await expect(selectedWorld).toHaveAttribute("aria-current", "true");
  expect(await observedScope()).toEqual(originalScope);
  await expect(preparation).toHaveCount(0);
  await expect(actions).toHaveCount(0);
  expect(await calls(page)).toEqual([
    {
      command: "create_observation_place",
      args: {
        worldId: "world-b",
        worldRevision: 7,
        place: {
          id: expect.any(String),
          worldId: "world-b",
          name: "第二の場",
          markdown: "第二の場",
          revision: 0,
        },
        operationContext: {
          sessionId: "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb",
          epoch: "0",
        },
      },
    },
  ]);
  await toggle.click();
  await expect(tree(page).getByText("第二の場", { exact: true })).toBeVisible();
});

test("empty garden registers the first world and place together and restores focus", async ({
  page,
}) => {
  await openGarden(page, true);
  const add = button(tree(page), "世界を追加");
  await add.focus();
  await page.keyboard.press("Enter");
  await expect(
    page.getByRole("textbox", { name: "新しい世界の名前" }),
  ).toBeFocused();
  await page
    .getByRole("textbox", { name: "新しい世界の名前" })
    .fill("最初の世界");
  await page.getByRole("textbox", { name: "最初の場の名前" }).fill("最初の庭");
  await button(page.locator(".garden-creation"), "世界を追加").click();
  await expect(tree(page).getByText("最初の庭", { exact: true })).toBeVisible();
  await expect(add).toBeFocused();
  const writes = await calls(page);
  expect(writes).toHaveLength(1);
  expect(writes[0]).toMatchObject({
    command: "create_observation_world",
    args: {
      world: { name: "最初の世界", revision: 0 },
      place: {
        name: "最初の庭",
        worldId: writes[0].args.world.id,
        revision: 0,
      },
    },
  });
});

async function updateSnapshot(page, patch) {
  await page.evaluate((patch) => {
    Object.assign(window.gardenAdditions.snapshot, patch);
    document.dispatchEvent(new Event("visibilitychange"));
  }, patch);
}

test("stopped and paused gates, validation, single flight and write failures", async ({
  page,
}) => {
  await openGarden(page);
  const add = placeButtons(page).first();
  for (const patch of [
    { lifecycle: "Running", runIntent: false },
    { lifecycle: "Stopped", runIntent: true },
    { lifecycle: "Stopped", runIntent: false, busy: true },
  ]) {
    await updateSnapshot(page, patch);
    await expect(add).toBeDisabled();
    await expect(button(tree(page), "世界を追加")).toBeDisabled();
  }
  await updateSnapshot(page, {
    lifecycle: "Paused",
    busy: false,
    runIntent: false,
  });
  await add.click();
  const name = page.getByRole("textbox", { name: "新しい場の名前" });
  const submit = button(page.locator(".garden-creation"), "場を追加");
  for (const invalid of ["   ", "場".repeat(101)]) {
    await name.fill(invalid);
    await submit.click();
    expect(await calls(page)).toEqual([]);
  }
  const valid = "𠮷".repeat(100);
  await name.fill(valid);
  for (const error of ["Conflict", "Storage"]) {
    await page.evaluate((error) => {
      window.gardenAdditions.error = error;
    }, error);
    await submit.click();
    await expect(page.getByRole("alert")).toBeVisible();
    await expect(name).toHaveValue(valid);
    await expect(submit).toBeEnabled();
  }
  await page.evaluate(() => {
    window.gardenAdditions.error = null;
    window.gardenAdditions.hold = true;
  });
  await submit.evaluate((element) => {
    element.click();
    element.click();
  });
  await expect(submit).toBeDisabled();
  expect(await calls(page)).toHaveLength(3);
  await page.evaluate(() => window.gardenAdditions.release());
  await expect(add).toBeFocused();
});

test("a read retry after a saved place never repeats the write", async ({
  page,
}) => {
  await openGarden(page);
  await placeButtons(page).first().click();
  await page
    .getByRole("textbox", { name: "新しい場の名前" })
    .fill("読込再試行の庭");
  await page.evaluate(() => {
    window.gardenAdditions.failRead = true;
  });
  await button(page.locator(".garden-creation"), "場を追加").click();
  await expect(page.getByRole("alert")).toContainText("操作は受け付けました");
  await expect(
    button(page.locator(".garden-creation"), "場を追加"),
  ).toBeDisabled();
  await button(page, "状態を読み込み直す").click();
  await expect(
    tree(page).getByText("読込再試行の庭", { exact: true }),
  ).toBeVisible();
  await expect(placeButtons(page).first()).toBeFocused();
  expect(await calls(page)).toHaveLength(1);
});

test("canceling a rejected place form removes just that form's error", async ({
  page,
}) => {
  await openGarden(page);
  const add = placeButtons(page).first();
  await add.click();
  const form = page.locator(".garden-creation");
  await form.getByRole("textbox", { name: "新しい場の名前" }).fill("合成の場");
  await page.evaluate(() => {
    window.gardenAdditions.error = "Conflict";
  });
  await button(form, "場を追加").click();
  await expect(form.getByRole("alert")).toContainText("設定の変更がありました");
  await button(form, "取り消す").click();
  await expect(form).toHaveCount(0);
  await expect(page.getByText(/設定の変更がありました/)).toHaveCount(0);
  await expect(add).toBeFocused();
  expect(await calls(page)).toHaveLength(1);
});
