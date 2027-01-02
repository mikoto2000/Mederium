import { expect, test } from "@playwright/test";

const title = "観察をはじめる準備";
const button = (scope, name) =>
  scope.getByRole("button", { name, exact: true });
const guide = (page) => page.getByRole("region", { name: title });
const loading = (page) => page.getByRole("dialog", { name: "準備の処理中" });
const editor = (page) => page.getByRole("dialog", { name: "接続先を追加" });
const commands = (page) => page.evaluate(() => window.preparationLoading.calls);

test.beforeEach(async ({ page, context, baseURL }) => {
  await context.route("**/*", (route) =>
    new URL(route.request().url()).origin === baseURL
      ? route.continue()
      : route.abort(),
  );
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=onboarding&loading",
  );
  await button(page, title).click();
  await expect(button(guide(page), "接続先を追加")).toBeEnabled();
});

async function hold(page, name, command, readNow = false) {
  await page.evaluate(
    ([name, command, readNow]) => {
      window[name] = window.preparationLoading.hold(command);
      if (readNow) document.dispatchEvent(new Event("visibilitychange"));
    },
    [name, command, readNow],
  );
}

function started(page, name) {
  return page.waitForFunction((name) => window[name]?.started, name);
}

async function release(page, name, error) {
  await page.evaluate(
    ([name, error]) => window[name].release(error),
    [name, error],
  );
}

async function fillConnection(page) {
  await button(guide(page), "接続先を追加").click();
  await editor(page).getByLabel("接続名").fill("合成接続");
  await editor(page)
    .getByLabel("送信先のAPI URL")
    .fill("https://fixture.invalid/v1");
}

test("a guided save waits for IPC and its read, blocks background input, and hands focus back", async ({
  page,
}) => {
  await page.setViewportSize({ width: 360, height: 540 });
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.clock.install();
  await fillConnection(page);
  await hold(page, "write", "apply_change");
  const save = button(editor(page), "接続先を保存");
  const rect = await save.boundingBox();
  await page.mouse.dblclick(rect.x + rect.width / 2, rect.y + rect.height / 2);
  await started(page, "write");
  const overlay = loading(page);
  const status = overlay.getByRole("status");
  await expect(status).toContainText("操作の結果を待っています");
  await expect(status).toBeFocused();
  await expect(page.locator("main")).toHaveAttribute("aria-busy", "true");
  expect(
    await overlay.evaluate((dialog) => ({
      backdrop: getComputedStyle(dialog, "::backdrop").backgroundColor,
      animation: getComputedStyle(dialog.querySelector('[aria-hidden="true"]'))
        .animationName,
    })),
  ).toEqual({ backdrop: "rgba(0, 0, 0, 0.45)", animation: "none" });
  const bounds = await overlay.boundingBox();
  const viewport = await page.evaluate(() => ({
    width: window.innerWidth,
    height: window.innerHeight,
  }));
  expect(Math.abs(bounds.x + (bounds.width - viewport.width) / 2)).toBeLessThan(
    2,
  );
  expect(
    Math.abs(bounds.y + (bounds.height - viewport.height) / 2),
  ).toBeLessThan(2);
  await page.keyboard.press("Enter");
  await page.keyboard.press("Space");
  await page.keyboard.press("Tab");
  await expect(button(overlay, "処理の停止を要求")).toBeFocused();
  await page.keyboard.press("Shift+Tab");
  await page.keyboard.press("Escape");
  await page.mouse.click(5, 5);
  await expect(overlay).toBeVisible();
  await hold(page, "read", "snapshot");
  await release(page, "write");
  await started(page, "read");
  await page.clock.runFor(3000);
  await expect(status).toContainText("最新の準備状況を確認しています");
  expect(
    (await commands(page)).filter((name) => name === "apply_change"),
  ).toHaveLength(1);
  expect(await commands(page)).not.toContain("simulation_control");

  await release(page, "read");
  await expect(overlay).toBeHidden();
  await expect(button(guide(page), "送信先を承認")).toBeVisible();
  await expect(guide(page).getByRole("heading", { name: title })).toBeFocused();
  await expect(page.locator("main")).toHaveAttribute("aria-busy", "false");
});

test("a pending read keeps the original screen until the guided dialog can open", async ({
  page,
}) => {
  await hold(page, "read", "snapshot", true);
  await started(page, "read");
  await button(guide(page), "接続先を追加").click();
  await expect(loading(page).getByRole("status")).toContainText(
    "最新の準備状況",
  );
  await expect(page.locator(".resource-preparation")).toBeVisible();
  await expect(loading(page).getByRole("button")).toHaveCount(0);
  await release(page, "read");
  await expect(loading(page)).toBeHidden();
  await expect(editor(page).getByLabel("接続名")).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(guide(page).getByRole("heading", { name: title })).toBeFocused();
  expect(await page.evaluate(() => window.onboardingCalls)).toEqual([]);
});

test("a read failure while opening a step leaves the guide in place", async ({
  page,
}) => {
  await hold(page, "read", "snapshot", true);
  await started(page, "read");
  await button(guide(page), "接続先を追加").click();
  await expect(loading(page)).toBeVisible();
  await release(page, "read", "Storage");
  await expect(loading(page)).toBeHidden();
  await expect(guide(page)).toBeVisible();
  await expect(editor(page)).toHaveCount(0);
  await expect(
    page.getByRole("alert").filter({
      hasText: "状態を確認できませんでした。自動再送はしていません",
    }),
  ).toBeVisible();
  expect(await page.evaluate(() => window.onboardingCalls)).toEqual([]);
});

test("the fresh entry read keeps the garden behind the only loading display until preparation is ready", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=onboarding-models&loading",
  );
  await button(page, "箱庭").click();
  const garden = page.locator('section[aria-label="箱庭"]');
  await expect(garden).toBeVisible();
  const time = new Date("2027-01-02T00:00:00Z");
  await page.clock.install({ time });
  await page.clock.pauseAt(new Date(time.getTime() + 500));
  await hold(page, "read", "snapshot");
  const rect = await button(page, title).boundingBox();
  await page.mouse.click(rect.x + rect.width / 2, rect.y + rect.height / 2);
  await expect.poll(() => page.evaluate(() => window.read.started)).toBe(true);
  await page.clock.runFor(149);
  const backgroundDuringGrace = await garden.count();
  await expect(loading(page)).toHaveCount(0);
  await page.clock.runFor(2);
  await page.clock.resume();
  await expect(loading(page)).toBeVisible();
  const backgroundBehindOverlay = await garden.count();
  const preparationBehindOverlay = await page
    .locator(".resource-preparation")
    .count();
  await release(page, "read");
  await expect(guide(page).getByRole("heading", { name: title })).toBeFocused();
  await expect(loading(page)).toHaveCount(0);
  await expect(garden).toHaveCount(0);
  expect(await page.evaluate(() => window.onboardingCalls)).toEqual([]);
  expect({
    backgroundDuringGrace,
    backgroundBehindOverlay,
    preparationBehindOverlay,
  }).toEqual({
    backgroundDuringGrace: 1,
    backgroundBehindOverlay: 1,
    preparationBehindOverlay: 0,
  });
});

test("the garden entry opens preparation when the first saved world is applied during the read", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=onboarding-models&loading",
  );
  await page.waitForFunction(() => Boolean(window.onboardingSnapshot));
  const registered = await page.evaluate(() => {
    const snapshot = window.onboardingSnapshot;
    window.appliedCatalog = snapshot.catalog;
    snapshot.catalog = { ...snapshot.catalog, world: null, place: null };
    snapshot.observationPreparation = "Incomplete";
    snapshot.startPreparation = ["ParticipantMissing"];
    document.dispatchEvent(new Event("visibilitychange"));
    return `${window.appliedCatalog.world.name} / ${window.appliedCatalog.place.name}を登録済み`;
  });
  await button(page, "箱庭").click();
  await expect(button(page, "観察")).toBeDisabled();
  await hold(page, "read", "snapshot", true);
  await started(page, "read");
  await button(page, title).click();
  await expect(loading(page)).toBeVisible();
  await hold(page, "fresh", "snapshot");
  await page.evaluate(() => {
    window.onboardingSnapshot.catalog = window.appliedCatalog;
    window.read.release();
  });
  await started(page, "fresh");
  await expect(loading(page)).toBeVisible();
  await release(page, "fresh");
  await expect(guide(page)).toContainText(registered);
  await expect(loading(page)).toBeHidden();
  expect(await page.evaluate(() => window.onboardingCalls)).toEqual([]);
});

test("switching the managed world during the grace period cancels the waiting preparation entry", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=multi-scope&preparation&loading",
  );
  const observedTree = page.getByRole("region", { name: "世界と場" });
  await button(observedTree, "世界B").click();
  await button(observedTree, "Bの場").click();
  await expect(button(page, "観察を始める")).toBeDisabled();
  const garden = button(page, "箱庭");
  await garden.click();
  const entry = button(page, title);
  const target = button(page, "庭の世界");
  await expect(entry).toBeVisible();
  await expect(target).not.toHaveAttribute("aria-current", "true");
  const time = new Date("2027-01-02T00:00:00Z");
  await page.clock.install({ time });
  await page.clock.pauseAt(new Date(time.getTime() + 500));
  await hold(page, "read", "snapshot", true);
  expect(await page.evaluate(() => window.read.started)).toBe(true);
  for (const control of [entry, target]) {
    const rect = await control.boundingBox();
    await page.mouse.click(rect.x + rect.width / 2, rect.y + rect.height / 2);
  }
  await expect(target).toHaveAttribute("aria-current", "true");
  await page.clock.runFor(151);
  await page.clock.resume();
  const loadingOpened = await loading(page).isVisible();
  const detailReads = async () =>
    (await commands(page)).filter((name) => name === "garden_detail").length;
  const previousDetailReads = await detailReads();
  await release(page, "read");
  await expect(loading(page)).toBeHidden();
  await expect(target).toHaveAttribute("aria-current", "true");
  await expect.poll(detailReads).toBeGreaterThan(previousDetailReads);
  await expect(garden).toHaveAttribute("aria-current", "page");
  await expect(guide(page)).toHaveCount(0);
  expect(loadingOpened).toBe(false);
  expect(
    await page.evaluate(() =>
      window.preparationScopeCalls.map(({ command }) => command),
    ),
  ).toEqual(["select_observation_scope"]);
});

test("a guided destination without a dialog receives focus after the pending read", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=onboarding-models&loading",
  );
  await button(page, title).click();
  await page.evaluate(() => {
    window.onboardingSnapshot.observationPreparation = "Incomplete";
    window.onboardingSnapshot.startPreparation = ["AccountingReviewRequired"];
    document.dispatchEvent(new Event("visibilitychange"));
  });
  const recovery = button(guide(page), "復旧を確認");
  await expect(recovery).toBeVisible();
  await hold(page, "read", "snapshot", true);
  await started(page, "read");
  await recovery.click();
  await expect(loading(page)).toBeVisible();
  await release(page, "read");
  await expect(
    page.getByRole("heading", { name: "復旧", exact: true }),
  ).toBeFocused();
});

test("a timeout returns focus to the existing error on the original form", async ({
  page,
}) => {
  await fillConnection(page);
  await hold(page, "write", "apply_change");
  await button(editor(page), "接続先を保存").click();
  await expect(loading(page)).toBeVisible();
  await release(page, "write", "ConnectionTimedOut");
  await expect(loading(page)).toBeHidden();
  const alert = editor(page).getByRole("alert");
  await expect(alert).toContainText("タイムアウトしました");
  await expect(alert).toBeFocused();
  await expect(editor(page).getByLabel("接続名")).toHaveValue("合成接続");
});

test("a failed post-save read can be retried without resending the save", async ({
  page,
}) => {
  await fillConnection(page);
  await hold(page, "write", "apply_change");
  await button(editor(page), "接続先を保存").click();
  await started(page, "write");
  await hold(page, "read", "snapshot");
  await release(page, "write");
  await expect(loading(page)).toBeVisible();
  await release(page, "read", "Storage");
  await expect(editor(page).getByRole("alert")).toContainText(
    "最新の状態を読み込めません",
  );
  await hold(page, "retry", "snapshot");
  await button(editor(page), "状態を読み込み直す").click();
  await expect(loading(page).getByRole("status")).toContainText(
    "最新の準備状況",
  );
  await release(page, "retry");
  await expect(button(guide(page), "送信先を承認")).toBeVisible();
  expect(
    (await commands(page)).filter((name) => name === "apply_change"),
  ).toHaveLength(1);
});

test("the overlay delegates to the existing stop action and a late write keeps the stop result", async ({
  page,
}) => {
  await fillConnection(page);
  await hold(page, "write", "apply_change");
  await button(editor(page), "接続先を保存").click();
  const stop = button(loading(page), "処理の停止を要求");
  await expect(stop).toBeVisible();
  await stop.press("Enter");
  await expect(loading(page)).toBeHidden();
  await expect(editor(page).getByRole("status")).toContainText(
    "停止を要求しました",
  );
  await release(page, "write");
  await expect(button(editor(page), "接続先を保存")).toBeEnabled();
  await expect(editor(page).getByRole("status")).toContainText(
    "停止を要求しました",
  );
  await expect(guide(page)).toHaveCount(0);
  expect(
    (await commands(page)).filter((name) => name === "simulation_control"),
  ).toHaveLength(1);
});

test("a model list stays within its dialog while a background IPC is pending", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=onboarding-discovery&loading&approved",
  );
  await button(page, title).click();
  await button(guide(page), "モデル一覧の取得へ").click();
  const dialog = page.getByRole("dialog", { name: "モデルを登録" });
  const list = button(dialog, "モデル一覧を取得");
  await page.clock.install();
  await hold(page, "models", "list_connection_models");
  await list.click();
  await started(page, "models");
  await page.clock.runFor(200);
  await expect(dialog).toBeVisible();
  await expect(loading(page)).toBeHidden();
  expect(
    (await commands(page)).filter((name) => name === "list_connection_models"),
  ).toHaveLength(1);
  await release(page, "models");
  await expect(dialog.getByLabel("取得したモデル")).toBeEnabled();
});

test("leaving and re-entering the same guide during the grace period preserves the new destination", async ({
  page,
}) => {
  const time = new Date("2027-01-02T00:00:00Z");
  await page.clock.install({ time });
  await page.clock.pauseAt(new Date(time.getTime() + 500));
  await hold(page, "read", "snapshot", true);
  expect(await page.evaluate(() => window.read.started)).toBe(true);
  await button(guide(page), "接続先を追加").dispatchEvent("click");
  await expect(loading(page)).toBeHidden();
  await button(page, "住人").dispatchEvent("click");
  await button(page, "箱庭").dispatchEvent("click");
  await button(page, title).dispatchEvent("click");
  await page.clock.runFor(151);
  await page.clock.resume();
  await expect(loading(page)).toBeVisible();
  await release(page, "read");
  await expect(button(guide(page), "接続先を追加")).toBeEnabled();
  await expect(editor(page)).toHaveCount(0);
  await expect(loading(page)).toBeHidden();
});

test("an immediate save never opens the loading dialog", async ({ page }) => {
  await page.evaluate(() => {
    window.loadingOpened = [];
    const open = HTMLDialogElement.prototype.showModal;
    HTMLDialogElement.prototype.showModal = function () {
      window.loadingOpened.push(this.className);
      return open.call(this);
    };
  });
  await fillConnection(page);
  await button(editor(page), "接続先を保存").click();
  await expect(button(guide(page), "送信先を承認")).toBeVisible();
  expect(await page.evaluate(() => window.loadingOpened)).toEqual([
    "action-dialog",
  ]);
});
