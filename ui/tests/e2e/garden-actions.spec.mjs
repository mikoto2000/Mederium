import { expect, test as base } from "@playwright/test";

const preparation = "観察をはじめる準備";
const interrupt = "処理を中断して会話を停止";
const button = (page, name) => page.getByRole("button", { name, exact: true });
const actions = (page) => page.locator(".management-actions");
const calls = (page) => page.evaluate(() => window.gardenActions.calls);
const actionCalls = async (page) =>
  (await calls(page)).filter(({ command }) => command !== "world_usage_chart");
const stopCall = { command: "simulation_control", args: { action: "Stop" } };

const test = base.extend({
  externalRequests: [
    async ({ context, baseURL }, use) => {
      const requests = [];
      await context.route("**/*", (route) => {
        const url = new URL(route.request().url());
        if (url.origin === baseURL) return route.continue();
        requests.push(url.href);
        return route.abort();
      });
      await use(requests);
      expect(requests).toEqual([]);
    },
    { auto: true },
  ],
});

async function openGarden(page, width) {
  await page.setViewportSize({ width, height: 832 });
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=garden-actions");
  await expect(page.locator("#resource-ui-result")).not.toBeEmpty();
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
  await button(page, "箱庭").click();
  await expect(page.locator(".garden-panes")).toBeVisible();
}

function setRunning(page, busy, fixture = "gardenActions") {
  return page.evaluate(
    ({ busy, fixture }) => {
      Object.assign(window[fixture].snapshot, {
        busy,
        lifecycle: "Running",
        runIntent: true,
        turnTiming: busy
          ? { kind: "processing" }
          : { kind: "waiting", remainingMs: 60000 },
      });
      document.dispatchEvent(new Event("visibilitychange"));
    },
    { busy, fixture },
  );
}

async function expectNoInterrupt(page, preparationVisible = false) {
  await expect(
    page.getByRole("button", {
      name: interrupt,
      exact: true,
      includeHidden: true,
    }),
  ).toHaveCount(0);
  await expect(actions(page)).toHaveCount(preparationVisible ? 1 : 0);
  if (preparationVisible)
    await expect(actions(page).getByRole("button")).toHaveText(preparation);
}

async function visit(page, tab) {
  const target = page
    .getByRole("navigation", { name: "画面の切り替え" })
    .getByRole("button", { name: tab, exact: true });
  await target.click();
  await expect(target).toHaveAttribute("aria-current", "page");
}

for (const [width, zoom] of [
  [1182, 1],
  [390, 1],
  [640, 2],
]) {
  test(`care toast preserves observation controls and reading position at ${width}px and ${zoom * 100}%`, async ({
    page,
  }) => {
    await openGarden(page, width);
    await visit(page, "観察");
    await page.evaluate((scale) => {
      document.documentElement.style.zoom = scale;
    }, zoom);
    const care = button(page, "お手入れ");
    await care.scrollIntoViewIfNeeded();
    const toast = page.locator('.success-toast[data-visible="true"]');
    const close = toast.getByRole("button", { name: "成功通知を閉じる" });
    const log = page.getByRole("log", { name: "場の出来事" });
    const primary = page.getByRole("navigation", { name: "画面の切り替え" });
    const before = [await log.boundingBox(), await primary.boundingBox()];
    const scroll = await log.evaluate((element) => element.scrollTop);
    await page.clock.install();
    await care.press("Enter");
    await expect(toast.getByRole("status")).toContainText(
      "お手入れを受け付けました",
    );
    await expect(toast).toHaveCount(1);
    expect([await log.boundingBox(), await primary.boundingBox()]).toEqual(
      before,
    );
    expect(await log.evaluate((element) => element.scrollTop)).toBe(scroll);
    const toolbar = page.locator(".observer-toolbar");
    const [toastBox, toolbarBox] = await Promise.all([
      toast.boundingBox(),
      toolbar.boundingBox(),
    ]);
    expect(toastBox.y + toastBox.height).toBeLessThanOrEqual(toolbarBox.y + 1);
    await page.clock.runFor(2500);
    await care.press("Enter");
    await expect
      .poll(
        async () =>
          (await actionCalls(page)).filter(({ command }) => command === "care")
            .length,
      )
      .toBe(2);
    await expect(care).toBeEnabled();
    await page.clock.runFor(1600);
    await expect(toast).toBeVisible();
    await close.press("Enter");
    await expect(toast).toHaveCount(0);
    await expect(care).toBeFocused();
    await care.press("Enter");
    await expect(toast).toBeVisible();
    const envelope = page.getByRole("button", {
      name: "話題の種や情景を届ける",
    });
    await envelope.press("Enter");
    const dialog = page.getByRole("dialog", { name: "話題の種を届ける" });
    await expect(dialog).toBeVisible();
    await expect(toast).toBeHidden();
    await dialog.press("Escape");
    await expect(envelope).toBeFocused();
    await page.clock.runFor(4001);
    await expect(toast).toHaveCount(0);
    expect((await actionCalls(page)).map(({ command }) => command)).toEqual([
      "care",
      "care",
      "care",
    ]);
  });
}

test("prepared garden keeps its read-only entry while a turn is processing", async ({
  page,
}) => {
  await openGarden(page, 500);
  await page.evaluate(() => {
    Object.assign(window.gardenActions.snapshot, {
      observationPreparation: "Active",
      startPreparation: [],
    });
  });
  await setRunning(page, true);
  await visit(page, "観察");
  await expect(button(page, "一時停止")).toBeVisible();
  await expect(button(page, preparation)).toBeVisible();
  await visit(page, "箱庭");
  await expectNoInterrupt(page, true);
  await button(page, preparation).click();
  const guide = page.getByRole("region", { name: preparation });
  await expect(guide.getByRole("heading", { level: 2 })).toBeFocused();
  await expect(guide.getByText("必須の準備")).toBeVisible();
  expect(await page.evaluate(() => window.gardenActions.calls)).toEqual([]);
});

for (const width of [320, 500, 1182]) {
  test(`garden keeps only its preparation action at ${width}px`, async ({
    page,
  }) => {
    await openGarden(page, width);
    const prepare = actions(page).getByRole("button", { name: preparation });
    await expect(prepare).toBeVisible();
    const idle = await prepare.boundingBox();

    await setRunning(page, true);
    await visit(page, "観察");
    await expect(button(page, "一時停止")).toBeVisible();
    await visit(page, "箱庭");
    await expectNoInterrupt(page, true);
    const running = await prepare.boundingBox();
    for (const property of ["x", "y", "height"])
      expect(Math.abs(running[property] - idle[property])).toBeLessThanOrEqual(
        1,
      );
    expect(running.x).toBeGreaterThan(0);
    expect(running.x + running.width).toBeLessThanOrEqual(width);
    expect(
      await prepare.evaluate(
        (element) => element.scrollWidth <= element.clientWidth + 1,
      ),
    ).toBe(true);

    await button(page, "設定").focus();
    await page.keyboard.press("Tab");
    await expect(prepare).toBeFocused();
    await page.keyboard.press("Tab");
    await expect(
      page
        .getByRole("complementary", { name: "世界と場" })
        .getByRole("button")
        .first(),
    ).toBeFocused();
    await prepare.click();
    await expect(page.getByRole("region", { name: preparation })).toBeVisible();
    await expectNoInterrupt(page);
    expect(await actionCalls(page)).toEqual([]);
  });
}

for (const busy of [false, true]) {
  test(`management has no interrupt and observation can stop while ${busy ? "processing" : "waiting"}`, async ({
    page,
  }) => {
    await openGarden(page, 1182);
    await setRunning(page, busy);
    await visit(page, "観察");
    await expect(button(page, "一時停止")).toBeVisible();
    for (const tab of ["住人", "利用量", "設定"]) {
      await visit(page, tab);
      await expectNoInterrupt(page);
    }
    await visit(page, "観察");
    const stop = button(page, "停止");
    const dialog = page.getByRole("dialog", { name: "会話を停止する" });
    await stop.click();
    await dialog
      .getByRole("button", { name: "会話を停止するを閉じる" })
      .click();
    await expect(dialog).toHaveCount(0);
    expect(await actionCalls(page)).toEqual([]);

    await page.evaluate(() => window.gardenActions.hold("simulation_control"));
    await stop.click();
    const confirm = dialog.getByRole("button", { name: "停止を確定する" });
    await confirm.evaluate((element) => {
      element.click();
      element.click();
    });
    await expect(confirm).toBeDisabled();
    expect(await actionCalls(page)).toEqual([stopCall]);
    await page.evaluate(() =>
      window.gardenActions.finish("simulation_control"),
    );
    await expect(dialog).toHaveCount(0);
    await expect(stop).toBeDisabled();
    await expect(
      page.getByRole("status").filter({ hasText: "停止を要求しました" }),
    ).toBeVisible();
    expect(await actionCalls(page)).toEqual([stopCall]);
  });
}

test("a pending local action keeps management clear and stop failure visible in observation", async ({
  page,
}) => {
  await openGarden(page, 1182);
  await page.evaluate(() => {
    window.gardenActions.hold("care");
    window.gardenActions.hold("simulation_control");
  });
  await visit(page, "住人");
  await button(page, "お手入れ").click();
  await expect(page.locator("main")).toHaveAttribute("aria-busy", "true");
  await expectNoInterrupt(page);
  for (const tab of ["利用量", "設定", "箱庭"]) {
    await visit(page, tab);
    await expectNoInterrupt(page, tab === "箱庭");
  }
  await visit(page, "観察");
  await button(page, "停止").click();
  const dialog = page.getByRole("dialog", { name: "会話を停止する" });
  const confirm = dialog.getByRole("button", { name: "停止を確定する" });
  await confirm.click();
  await expect(confirm).toBeDisabled();
  await page.evaluate(() =>
    window.gardenActions.finish("simulation_control", true),
  );
  await expect(
    page
      .getByRole("alert")
      .filter({ hasText: "別の処理や設定の変更がありました" }),
  ).toBeVisible();
  await expect(dialog).toBeVisible();
  expect((await actionCalls(page)).map(({ command }) => command)).toEqual([
    "care",
    stopCall.command,
  ]);
  await page.evaluate(() => window.gardenActions.finish("care"));
});

test("companion and companion usage have no shared action row during a turn", async ({
  page,
}) => {
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=companion");
  await expect(page.locator("#resource-ui-result")).not.toBeEmpty();
  await setRunning(page, true, "companionFixture");
  await expect(button(page, "一時停止")).toBeVisible();
  await visit(page, "観察仲間");
  await expect(
    page.getByRole("region", { name: "観察仲間", exact: true }),
  ).toBeVisible();
  await expectNoInterrupt(page);
  await visit(page, "利用量");
  await expectNoInterrupt(page);
  const review = page.getByRole("region", { name: "利用量を振り返る" });
  await expect(review).toBeVisible();
  const purpose = review.getByLabel("用途", { exact: true });
  await purpose.selectOption({ label: "観察仲間" });
  await expect(purpose).toHaveValue("Companion");
  await expectNoInterrupt(page);
  const observed = await page.evaluate(() => ({
    resource: window.companionFixture.resourceCalls,
    companion: window.companionFixture.calls.map(({ action }) => action),
  }));
  expect(observed.resource).toEqual([]);
  expect(
    observed.companion.filter(
      (action) =>
        !["tree", "profile", "history", "approval", "diaryCandidate"].includes(
          action,
        ),
    ),
  ).toEqual([]);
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

test("an unregistered garden offers the preparation entry and sample registration", async ({
  page,
}) => {
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=onboarding");
  const guide = page.getByRole("region", { name: preparation });
  await expect(guide).toHaveCount(0);
  await expectNoInterrupt(page, true);
  await button(page, preparation).click();
  await button(guide, "サンプルワールドを選ぶ").click();
  await button(page, "サンプルワールドを選ぶ").click();
  const samples = page.getByRole("dialog", { name: "サンプルワールドを選ぶ" });
  await expect(samples).toBeVisible();
  await expect(button(samples, "「雨窓の休憩室」の内容を確認")).toBeVisible();
});

const gardenWidths = [1182, 860, 500, 320, 1182];

async function gardenGeometry(page, selectors) {
  const measurements = [];
  for (const width of gardenWidths) {
    await page.setViewportSize({ width, height: width === 1182 ? 832 : 620 });
    measurements.push(
      await page.evaluate((selectors) => {
        const main = document.querySelector("main");
        const root = document.documentElement;
        const styles = getComputedStyle(root);
        const rect = (element) => {
          const { left, right, width } = element.getBoundingClientRect();
          return { left, right, width };
        };
        const contentAreaWidth = document.body.clientWidth;
        return {
          viewport: contentAreaWidth,
          pageOverflow: root.scrollWidth - contentAreaWidth,
          mainOverflow: main.scrollWidth - main.clientWidth,
          padding:
            parseFloat(styles.getPropertyValue("--main-padding")) *
            parseFloat(styles.fontSize),
          contentWidth: parseFloat(
            styles.getPropertyValue("--main-content-width"),
          ),
          boxes: Object.fromEntries(
            Object.entries(selectors).map(([key, selector]) => {
              const element = document.querySelector(selector);
              if (key !== "heading" && key !== "notice")
                return [key, rect(element)];
              const text = document.createRange();
              text.selectNodeContents(element);
              return [key, rect(text)];
            }),
          ),
        };
      }, selectors),
    );
  }
  return measurements;
}

test("initial garden aligns its notice and preparation through resize and scroll", async ({
  page,
}, testInfo) => {
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=onboarding");
  const guide = page.getByRole("region", { name: preparation });
  const sample = button(guide, "サンプルワールドを選ぶ");
  await expect(button(page, preparation)).toBeVisible();
  await expect(button(page, "観察")).toBeDisabled();
  await expect(button(page, "観察")).toHaveAttribute(
    "aria-describedby",
    "observe-unavailable",
  );
  await expect(page.locator("#observe-unavailable")).toHaveText(
    "世界を登録すると観察できます。",
  );
  await page.evaluate(() => document.fonts.ready.then(() => undefined));

  const measurements = await gardenGeometry(page, {
    notice: "#observe-unavailable",
    heading: ".management-hub > h2",
    preparation: ".management-actions > button",
    registration: "#world-registration > h3",
    registrationButton: "#world-registration > button",
  });
  await testInfo.attach("initial-garden-geometry", {
    body: JSON.stringify(measurements, null, 2),
    contentType: "application/json",
  });
  for (const measurement of measurements) {
    const { viewport, padding, contentWidth, boxes } = measurement;
    const gutter = (viewport - Math.min(viewport, contentWidth)) / 2 + padding;
    for (const key of ["heading", "notice", "registration"]) {
      expect
        .soft(boxes[key].left, `${viewport}px: ${key}`)
        .toBeCloseTo(gutter, 0);
    }
    for (const key of ["preparation", "registrationButton"]) {
      expect.soft(boxes[key].left).toBeGreaterThanOrEqual(gutter);
      expect.soft(boxes[key].right).toBeLessThanOrEqual(viewport - gutter);
    }
    for (const box of Object.values(boxes))
      expect.soft(box.right).toBeLessThanOrEqual(viewport);
    expect.soft(measurement.pageOverflow).toBe(0);
    expect.soft(measurement.mainOverflow).toBe(0);
  }

  await page.setViewportSize({ width: 320, height: 400 });
  const manual = button(page.locator(".garden-detail"), "自分で世界を登録");
  await manual.scrollIntoViewIfNeeded();
  await expect(manual).toBeInViewport();
  expect(
    await page.locator("main").evaluate((main) => main.scrollTop),
  ).toBeGreaterThan(0);

  await button(page, preparation).click();
  await sample.click();
  const sampleTrigger = button(page, "サンプルワールドを選ぶ");
  await sampleTrigger.click();
  const dialog = page.getByRole("dialog", { name: "サンプルワールドを選ぶ" });
  await expect(dialog).toBeVisible();
  await button(dialog, "「雨窓の休憩室」の内容を確認").click();
  await expect(button(dialog, "取り込み内容を確認")).toBeVisible();
  await button(dialog, "サンプルワールドの選択を閉じる").click();
  await expect(dialog).toHaveCount(0);
  await expect(guide.getByRole("heading", { level: 2 })).toBeFocused();
  await expect
    .poll(() =>
      page.evaluate(() => window.onboardingCalls.map(({ command }) => command)),
    )
    .toEqual(["preview_world_set_import", "cancel_world_set_preview"]);
});

test("registered garden keeps full-width panes and read-only navigation", async ({
  page,
}, testInfo) => {
  await openGarden(page, 1182);
  await expect(page.locator("#observe-unavailable")).toHaveCount(0);
  const measurements = await gardenGeometry(page, {
    main: "main",
    panes: ".garden-panes",
    tree: ".garden-tree",
    detail: ".garden-detail",
  });
  await testInfo.attach("registered-garden-geometry", {
    body: JSON.stringify(measurements, null, 2),
    contentType: "application/json",
  });
  for (const { viewport, boxes, pageOverflow, mainOverflow } of measurements) {
    expect(boxes.main.left).toBe(0);
    expect(boxes.panes.left).toBe(0);
    expect(boxes.panes.right).toBe(viewport);
    expect(boxes.tree.right).toBe(boxes.detail.left);
    expect(boxes.detail.right).toBe(boxes.panes.right);
    expect(pageOverflow).toBe(0);
    expect(mainOverflow).toBe(0);
  }

  const worldSettings = button(page, "世界の設定");
  await worldSettings.click();
  const dialog = page.getByRole("dialog", { name: "世界の設定" });
  await expect(dialog).toBeVisible();
  await dialog.getByRole("button", { name: "世界の設定を閉じる" }).click();
  await expect(dialog).toHaveCount(0);
  await expect(worldSettings).toBeFocused();

  await button(page, preparation).click();
  await expect(page.getByRole("region", { name: preparation })).toBeVisible();
  await visit(page, "箱庭");
  await expect(page.locator(".garden-panes")).toBeVisible();
  await visit(page, "観察");
  await expect(page.getByRole("region", { name: "箱庭の観察" })).toBeVisible();
  await visit(page, "住人");
  await expect(page.getByRole("region", { name: "住人" })).toBeVisible();
  await visit(page, "観察仲間");
  await expect(
    page.getByRole("region", { name: "観察仲間", exact: true }),
  ).toBeVisible();
  await visit(page, "利用量");
  await expect(
    page.getByRole("region", { name: "利用量を振り返る" }),
  ).toBeVisible();
  await visit(page, "設定");
  await expect(
    page.getByRole("navigation", { name: "設定の目次" }),
  ).toBeVisible();
  expect(await actionCalls(page)).toEqual([]);
});
