import { writeFile } from "node:fs/promises";
import { expect, test } from "@playwright/test";

const preparation = "観察をはじめる準備";
const interrupt = "処理を中断して会話を停止";
const button = (page, name) => page.getByRole("button", { name, exact: true });
const stopCalls = (page) =>
  page.evaluate(() =>
    window.gardenActions.calls.filter(
      ({ command }) => command === "simulation_control",
    ),
  );

test.beforeEach(async ({ context, baseURL }) => {
  await context.route("**/*", (route) =>
    new URL(route.request().url()).origin === baseURL
      ? route.continue()
      : route.abort(),
  );
});

async function openGarden(page, width) {
  await page.setViewportSize({ width, height: 832 });
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=garden-actions");
  await expect(page.locator("#resource-ui-result")).not.toBeEmpty();
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
  await button(page, "箱庭").click();
  await expect(page.locator(".garden-panes")).toBeVisible();
}

function setRunning(page, busy) {
  return page.evaluate((busy) => {
    Object.assign(window.gardenActions.snapshot, {
      busy,
      lifecycle: "Running",
      runIntent: true,
      turnTiming: busy ? { kind: "processing" } : null,
    });
    document.dispatchEvent(new Event("visibilitychange"));
  }, busy);
}

async function measure(page, label) {
  return button(page, label).evaluate((element) => {
    const { x, y, height, width, right, bottom } =
      element.getBoundingClientRect();
    const navBottom = document
      .querySelector(".primary-navigation")
      .getBoundingClientRect().bottom;
    // scrollWidth catches clipping even if the border box fits the action row.
    return {
      x,
      top: y - navBottom,
      height,
      width,
      right,
      bottom,
      fits: element.scrollWidth <= element.clientWidth + 1,
    };
  });
}

function expectAligned(actual, reference) {
  for (const property of ["x", "top", "height"])
    expect(
      Math.abs(actual[property] - reference[property]),
      property,
    ).toBeLessThanOrEqual(1);
}

for (const width of [500, 1182]) {
  test(`garden actions align with the other management tabs at ${width}px`, async ({
    page,
  }, testInfo) => {
    await openGarden(page, width);
    await expect(button(page, interrupt)).toHaveCount(0);
    const idlePreparation = await measure(page, preparation);
    const idleGarden = await page.locator(".garden-panes").boundingBox();

    await setRunning(page, true);
    await expect(button(page, interrupt)).toBeVisible();
    const prepareBox = await measure(page, preparation);
    const stopBox = await measure(page, interrupt);
    await expect(button(page, preparation)).toBeEnabled();
    const references = {};
    for (const tab of ["住人", "利用量", "設定"]) {
      await button(page, tab).click();
      references[tab] = await measure(page, interrupt);
    }
    await writeFile(
      testInfo.outputPath("coordinates.json"),
      JSON.stringify(
        { width, idlePreparation, prepareBox, stopBox, references },
        null,
        2,
      ),
    );
    for (const reference of Object.values(references)) {
      expectAligned(prepareBox, reference);
      expect(Math.abs(stopBox.width - reference.width)).toBeLessThanOrEqual(1);
    }
    expectAligned(idlePreparation, prepareBox);
    expect(stopBox.top).toBe(prepareBox.top);
    expect(stopBox.x).toBeGreaterThan(prepareBox.right);
    for (const box of [prepareBox, stopBox]) {
      expect(box.fits).toBe(true);
      expect(box.width).toBeLessThan(idleGarden.width / 2);
    }
    await button(page, "箱庭").click();
    await page.screenshot({ path: testInfo.outputPath("garden.png") });
  });
}

test("garden actions wrap and keep keyboard order at 320px", async ({
  page,
}, testInfo) => {
  await openGarden(page, 320);
  await setRunning(page, true);
  const prepare = button(page, preparation);
  const stop = button(page, interrupt);
  await expect(stop).toBeVisible();
  const prepareBox = await measure(page, preparation);
  const stopBox = await measure(page, interrupt);
  for (const box of [prepareBox, stopBox]) {
    expect(box.x).toBeGreaterThan(0);
    expect(box.right).toBeLessThan(320);
    expect(box.fits).toBe(true);
  }
  expect(stopBox.x).toBeCloseTo(prepareBox.x, 0);
  expect(stopBox.bottom - stopBox.height).toBeGreaterThan(prepareBox.bottom);
  expect(
    await page.locator("html").evaluate((element) => element.scrollWidth),
  ).toBeLessThanOrEqual(320);

  await button(page, "設定").focus();
  await page.keyboard.press("Tab");
  await expect(prepare).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(stop).toBeFocused();
  await page.screenshot({ path: testInfo.outputPath("garden-wrapped.png") });
});

test("garden preparation opens without dispatch and the delayed interrupt is single flight", async ({
  page,
}) => {
  await openGarden(page, 500);
  await setRunning(page, false);
  await button(page, "観察").click();
  await expect(button(page, "一時停止")).toBeVisible();
  await button(page, "箱庭").click();
  await expect(button(page, interrupt)).toHaveCount(0);

  await button(page, preparation).click();
  await expect(page.getByRole("region", { name: preparation })).toBeVisible();
  await expect(button(page, preparation)).toHaveCount(0);
  expect(await page.evaluate(() => window.gardenActions.calls)).toEqual([]);
  await setRunning(page, true);
  await expect(button(page, interrupt)).toBeVisible();
  await button(page, "箱庭").click();

  await page.evaluate(() => window.gardenActions.hold("simulation_control"));
  const stop = button(page, interrupt);
  await stop.evaluate((element) => {
    element.click();
    element.click();
  });
  await expect(stop).toBeDisabled();
  expect(await stopCalls(page)).toEqual([
    { command: "simulation_control", args: { action: "Stop" } },
  ]);
  await page.evaluate(() => window.gardenActions.finish("simulation_control"));
  await expect(stop).toHaveCount(0);
  await expect(
    page.getByRole("status").filter({ hasText: "停止を要求しました" }),
  ).toBeVisible();
});

test("local work exposes interrupt on management tabs and preserves failure feedback", async ({
  page,
}) => {
  await openGarden(page, 1182);
  await page.evaluate(() => {
    window.gardenActions.hold("care");
    window.gardenActions.hold("simulation_control");
  });
  await button(page, "住人").click();
  await button(page, "お手入れ").click();
  const stop = button(page, interrupt);
  await expect(stop).toBeVisible();
  for (const tab of ["利用量", "設定", "箱庭"]) {
    await button(page, tab).click();
    await expect(stop).toBeVisible();
  }
  await stop.click();
  await expect(stop).toBeDisabled();
  expect(await stopCalls(page)).toHaveLength(1);
  await page.evaluate(() =>
    window.gardenActions.finish("simulation_control", true),
  );
  await expect(
    page
      .getByRole("alert")
      .filter({ hasText: "別の処理や設定の変更がありました" }),
  ).toBeVisible();
  await page.evaluate(() => window.gardenActions.finish("care"));
  await expect(stop).toHaveCount(0);
});

test("garden tree and detail keep their selection and scroll independently", async ({
  page,
}) => {
  await openGarden(page, 500);
  await page.setViewportSize({ width: 500, height: 330 });
  await page.evaluate(() => {
    const { world, place } = window.gardenActions.snapshot.editingCatalog;
    world.name = "庭の世界" + "あいうえお".repeat(18);
    place.name = "庭の場所" + "かきくけこ".repeat(18);
    world.markdown = "登録したWORLD\n".repeat(50);
    document.dispatchEvent(new Event("visibilitychange"));
  });
  const tree = page.getByRole("complementary", { name: "世界と場" });
  const world = tree.getByRole("button", { name: /^庭の世界あ/ });
  const place = tree.getByRole("button", { name: /^庭の場所か/ });
  const detail = page.locator(".garden-detail");
  await expect(world).toHaveAttribute("aria-current", "true");
  await expect(detail.locator(".registered-definition")).toContainText(
    "登録したWORLD",
  );
  const treeScroll = () => tree.evaluate((element) => element.scrollTop);
  const detailScroll = () => detail.evaluate((element) => element.scrollTop);
  const scrollPane = (pane) =>
    pane.evaluate((element) => {
      element.scrollTop = 100;
    });
  await scrollPane(tree);
  expect(await treeScroll()).toBeGreaterThan(0);
  expect(await detailScroll()).toBe(0);
  const treePosition = await treeScroll();
  await scrollPane(detail);
  expect(await detailScroll()).toBeGreaterThan(0);
  expect(await treeScroll()).toBe(treePosition);
  await button(page, "場の一覧を閉じる").click();
  await expect(place).toHaveCount(0);
  await button(page, "場の一覧を開く").click();
  await place.click();
  await expect(place).toHaveAttribute("aria-current", "true");
  await expect(detail.locator(".registered-definition")).toHaveText("PLACE");
  await world.click();
  await expect(world).toHaveAttribute("aria-current", "true");
  await expect(detail.locator(".registered-definition")).toContainText(
    "登録したWORLD",
  );
});

test("an unregistered garden offers embedded preparation and sample registration", async ({
  page,
}) => {
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=onboarding");
  const guide = page.getByRole("region", { name: preparation });
  await expect(guide).toBeVisible();
  await expect(button(page, preparation)).toHaveCount(0);
  await expect(button(page, interrupt)).toHaveCount(0);
  await guide.getByRole("button", { name: "サンプルを確認" }).click();
  await expect(
    page.getByRole("dialog", { name: "サンプルを確認" }),
  ).toBeVisible();
});
