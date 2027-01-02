import { expect, test } from "@playwright/test";

const button = (root, name) => root.getByRole("button", { name, exact: true });
const calls = (page) =>
  page.evaluate(() =>
    window.onboardingCalls.map(({ command, args }) =>
      command === "simulation_control" ? `${command}:${args.action}` : command,
    ),
  );
const progress = (page) =>
  page.getByRole("status", { name: "観察前の自動評価" });

async function openAutoScene(page, width = 520) {
  await page.setViewportSize({ width, height: 800 });
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=onboarding-models&journey&auto-eval",
  );
  await button(page, "観察").click();
  await expect(button(page, "観察を始める")).toBeEnabled();
}

async function startWithConsent(page) {
  await button(page, "観察を始める").click();
  const dialog = page.getByRole("dialog", { name: "観察を始める" });
  await expect(dialog).toBeVisible();
  await button(dialog, "送信先を確認して開始する").click();
  await expect(dialog).toBeHidden();
}

test.beforeEach(async ({ context, baseURL }) => {
  await context.route("**/*", (route) =>
    new URL(route.request().url()).origin === baseURL
      ? route.continue()
      : route.abort(),
  );
});

test("explicit start prepares unassessed residents after one range confirmation", async ({
  page,
}) => {
  await openAutoScene(page);
  const dialog = page.getByRole("dialog", { name: "観察を始める" });
  await button(page, "観察を始める").click();
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText("持続力の評価");
  await expect(dialog).toContainText("記憶特性の評価");
  await expect(dialog).toContainText("最大1回");
  await expect(dialog.getByLabel("送信先")).toContainText("東の接続先");
  await expect(dialog.getByLabel("送信先")).toContainText("同名モデル");
  expect(await calls(page)).toEqual([]);
  await button(dialog, "観察を始めるを閉じる").click();
  await expect(dialog).toBeHidden();
  expect(await calls(page)).toEqual([]);
  await startWithConsent(page);
  await expect(button(page, "一時停止")).toBeVisible();
  expect(await calls(page)).toEqual(["simulation_control:Start"]);
  await expect(progress(page)).toContainText("完了 0 / 2");
});

test("progress advances through each frozen item to one normal start", async ({
  page,
}) => {
  await openAutoScene(page);
  await startWithConsent(page);
  const view = progress(page);
  await expect(view).toBeVisible();
  await expect(view).toContainText("完了 0 / 2");
  await expect(view.locator("li").nth(0)).toContainText("アリス — 持続力");
  await expect(view.locator("li").nth(0)).toContainText("実行中");
  await expect(view.locator("li").nth(1)).toContainText("記憶特性");
  await expect(view.locator("li").nth(1)).toContainText("未実施");
  await page.evaluate(() => window.simulateAutoEvaluationStep());
  await expect(view).toContainText("完了 1 / 2");
  await expect(view.locator("li").nth(0)).toContainText("完了");
  await expect(view.locator("li").nth(1)).toContainText("実行中");
  await page.evaluate(() => window.simulateAutoEvaluationStep());
  await expect(view).toContainText("完了 2 / 2");
  await expect(view.locator("li").nth(1)).toContainText("完了");
  expect(await calls(page)).toEqual(["simulation_control:Start"]);
});

test("preparation progress keeps stop reachable on a narrow screen", async ({
  page,
}) => {
  await openAutoScene(page, 390);
  await startWithConsent(page);
  await expect(progress(page)).toBeVisible();
  const stop = button(page, "停止");
  await stop.focus();
  await page.keyboard.press("Enter");
  const stopDialog = page.getByRole("dialog", { name: "会話を停止する" });
  await button(stopDialog, "停止を確定する").click();
  await expect(stopDialog).toBeHidden();
  expect(await calls(page)).toEqual([
    "simulation_control:Start",
    "simulation_control:Stop",
  ]);
  await expect(button(page, "観察を始める")).toBeEnabled();
});

test("a failed evaluation stops the remaining items and shows the reason", async ({
  page,
}) => {
  await openAutoScene(page);
  await startWithConsent(page);
  await page.evaluate(() => window.simulateAutoEvaluationStep("failed"));
  const view = progress(page);
  await expect(view).toContainText("完了 0 / 2");
  await expect(view.locator("li").nth(0)).toContainText("失敗・要再開");
  await expect(view.locator("li").nth(1)).toContainText("未実施");
  await expect(view.getByRole("alert")).toContainText("残りは送信していません");
  await expect(page.getByRole("alert").first()).toContainText("停止した理由");
  // Observation stays paused after the failed evaluation; the user restarts
  // explicitly with the same frozen list.
  await expect(button(page, "再開する")).toBeEnabled();
  expect(await calls(page)).toEqual(["simulation_control:Start"]);
  expect(await calls(page)).toEqual(["simulation_control:Start"]);
});
