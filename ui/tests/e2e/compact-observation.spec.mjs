import { expect, test } from "@playwright/test";

const open = (page) =>
  page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=observation-paging&compact",
  );
const enter = (page) =>
  page.getByRole("button", { name: "コンパクト表示", exact: true });
const restore = (page) => page.getByRole("button", { name: "通常表示に戻る" });
const log = (page) => page.getByRole("log", { name: "場の出来事" });
const operations = (page) => page.evaluate(() => window.compactFixture.calls);
const retiredControls = (page) =>
  page.getByRole("button", {
    name: /^(履歴を検索|しおり|ターンの公開記録)$/,
  });

for (const viewport of [
  { width: 1182, height: 832 },
  { width: 500, height: 650 },
]) {
  test(`observation has no retired controls at ${viewport.width}px`, async ({
    page,
  }) => {
    await page.setViewportSize(viewport);
    await open(page);
    await expect(log(page)).toContainText("記録 2042");
    await expect(retiredControls(page)).toHaveCount(0);
    await enter(page).press("Enter");
    await expect(restore(page)).toBeFocused();
    await page.setViewportSize({ width: 360, height: 280 });
    await expect(retiredControls(page)).toHaveCount(0);
    await page.setViewportSize(viewport);
    await restore(page).press("Enter");
    await expect(enter(page)).toBeFocused();
    await expect(retiredControls(page)).toHaveCount(0);
    expect(await operations(page)).toEqual([
      { command: "set_observation_window_mode", args: { mode: "Compact" } },
      { command: "set_observation_window_mode", args: { mode: "Normal" } },
    ]);
  });
}

const firstVisible = (page) =>
  log(page).evaluate((element) => {
    const top = element.getBoundingClientRect().top;
    const row = [...element.querySelectorAll("article[data-sequence]")].find(
      (item) => item.getBoundingClientRect().bottom > top,
    );
    return row?.dataset.sequence;
  });

test("compact observation follows the same public snapshot and restores the frozen reading position", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1000, height: 700 });
  await open(page);
  await log(page).evaluate((element) => (element.scrollTop = 0));
  await expect(page.getByRole("button", { name: /最新に戻る/ })).toBeVisible();
  const anchor = await firstVisible(page);
  expect(anchor).toBeDefined();

  await enter(page).press("Enter");
  await expect(restore(page)).toBeFocused();
  await page.setViewportSize({ width: 360, height: 280 });
  const content = page.getByRole("region", { name: "観察の内容" });
  await expect(content).toContainText("庭の世界");
  await expect(content).toContainText("アリス");
  await expect(content).toContainText("記録 2042");
  expect(
    await content.evaluate((element) => element.scrollWidth),
  ).toBeLessThanOrEqual(360);
  await page.evaluate(() => {
    window.observationFixture.append(2);
    window.observationFixture.refresh();
  });
  await expect(content).toContainText("記録 2044");
  await expect(content).not.toContainText("記録 2042");
  await expect(restore(page)).toBeInViewport();

  await page.setViewportSize({ width: 1000, height: 700 });
  await restore(page).press("Enter");
  await expect(enter(page)).toBeFocused();
  await expect(
    page.getByRole("button", { name: /最新に戻る.*新着あり/ }),
  ).toBeVisible();
  await expect.poll(() => firstVisible(page)).toBe(anchor);
  expect(await operations(page)).toEqual([
    { command: "set_observation_window_mode", args: { mode: "Compact" } },
    { command: "set_observation_window_mode", args: { mode: "Normal" } },
  ]);
});

test("a failed return leaves the compact control available and a stop notification opens recovery", async ({
  page,
}) => {
  await open(page);
  await enter(page).click();
  await expect(restore(page)).toBeEnabled();
  await page.evaluate(() => window.compactFixture.failNextSwitch());
  await restore(page).click();
  await expect(page.getByRole("alert")).toContainText(
    "切替を確認できませんでした",
  );
  await expect(restore(page)).toBeEnabled();
  await page.evaluate(() => window.compactFixture.openFromTray());
  await expect(restore(page)).toBeVisible();
  await page.evaluate(() => window.compactFixture.openStopNotice());
  await expect(page.locator("#observation-stop-reason")).toContainText(
    "タイムアウト",
  );
  expect((await operations(page)).map(({ command }) => command)).toEqual([
    "set_observation_window_mode",
    "set_observation_window_mode",
  ]);
});

test("a polled stop reason remains in compact and normal observation until the state changes", async ({
  page,
}) => {
  await page.setViewportSize({ width: 360, height: 350 });
  await open(page);
  await enter(page).click();
  await page.evaluate(() => window.compactFixture.stop("ConnectionTimedOut"));
  const compact = page.getByRole("main", { name: "コンパクト観察" });
  await expect(compact.getByRole("alert")).toContainText(
    /停止した理由.*タイムアウト/,
  );
  await expect(restore(page)).toBeInViewport();
  await page.evaluate(() => window.observationFixture.refresh());
  await expect(compact.getByRole("alert")).toHaveCount(1);
  await restore(page).press("Enter");
  await expect(page.locator("#observation-stop-reason")).toContainText(
    "タイムアウト",
  );
  await page.getByRole("button", { name: "設定", exact: true }).click();
  await expect(page.getByText("停止した理由", { exact: true })).toHaveCount(0);
  await page.getByRole("button", { name: "観察", exact: true }).click();
  await expect(page.locator("#observation-stop-reason")).toContainText(
    "タイムアウト",
  );
  expect((await operations(page)).map(({ command }) => command)).toEqual([
    "set_observation_window_mode",
    "set_observation_window_mode",
  ]);
});

test("a world or place snapshot change replaces all scoped content while compact", async ({
  page,
}) => {
  await open(page);
  await enter(page).click();
  const compact = page.getByRole("main", { name: "コンパクト観察" });
  const content = compact.getByRole("region", { name: "観察の内容" });
  await expect(content).toContainText("庭の世界");
  await expect(content).toContainText("アリス");
  await expect(content).toContainText("庭を眺める");
  await expect(content).toContainText("記録 2042");
  await expect(compact.getByRole("status")).toHaveText("ひと休み");

  await page.evaluate(() => {
    window.compactFixture.replaceScope(
      { id: "11111111-1111-4111-8111-111111111111", name: "庭の世界" },
      { id: "room", name: "書斎" },
      "Running",
      {
        id: "reader",
        name: "フユ",
        activity: "古い本を読む",
        speech: "静かな部屋です。",
      },
    );
  });
  await expect(compact.getByRole("status")).toHaveText("日常を観察中");
  await expect(content).toContainText("書斎");
  await expect(content).toContainText("フユ");
  await expect(content).toContainText("古い本を読む");
  await expect(content).toContainText("静かな部屋です。");
  await expect(content).not.toContainText(/アリス|庭を眺める|記録 2042/);

  await page.evaluate(() => {
    window.compactFixture.replaceScope(
      { id: "snow-world", name: "雪の世界" },
      { id: "hut", name: "山小屋" },
      "Dormant",
    );
  });
  await expect(compact.getByRole("status")).toHaveText("世界は休眠中");
  await expect(content).toContainText("雪の世界");
  await expect(content).toContainText("山小屋");
  await expect(content).toContainText("在席している住人はいません");
  await expect(content).toContainText("直近の記録に発話はありません");
  await expect(content).not.toContainText(
    /庭の世界|書斎|フユ|古い本を読む|静かな部屋です。/,
  );
  await expect(restore(page)).toBeEnabled();
  expect((await operations(page)).map(({ command }) => command)).toEqual([
    "set_observation_window_mode",
  ]);
});

test("a stale stop notification restores the normal window at the garden", async ({
  page,
}) => {
  await open(page);
  await enter(page).click();
  await expect(restore(page)).toBeVisible();
  await page.evaluate(() => window.compactFixture.openStopNotice(true));
  await expect(
    page.getByRole("button", { name: "箱庭", exact: true }),
  ).toHaveAttribute("aria-current", "page");
  await expect(page.locator("#observation-stop-reason")).toHaveCount(0);
});

test("a scene retry survives compact mode and its publication stays in the normal history", async ({
  page,
}) => {
  await open(page);
  const envelope = page.getByRole("button", { name: "話題の種や情景を届ける" });
  const dialog = page.getByRole("dialog", { name: "情景を届ける" });
  const description = "霧が庭の下から流れこんだ。";
  async function sendScene() {
    await envelope.press("Enter");
    await page.getByLabel("届けるもの").selectOption("Scene");
    await expect(dialog).not.toContainText("届け先");
    await dialog
      .getByRole("textbox", { name: "情景", exact: true })
      .fill(description);
    await dialog.getByRole("button", { name: "届ける", exact: true }).click();
  }

  await page.evaluate(() => window.observationFixture.loseSceneReceipt());
  await sendScene();
  await expect(dialog.getByRole("alert")).toBeVisible();
  await dialog.getByRole("button", { name: "閉じる" }).click();
  await enter(page).click();
  await expect(envelope).toHaveCount(0);
  await restore(page).click();
  await sendScene();
  await expect(dialog).toBeHidden();
  await expect(log(page)).not.toContainText(description);
  const writes = await page.evaluate(() => window.observationFixture.writes());
  expect(writes.map(({ command }) => command)).toEqual([
    "apply_change",
    "set_observation_window_mode",
    "set_observation_window_mode",
    "apply_change",
  ]);
  expect(writes[3]).toEqual(writes[0]);

  await enter(page).click();
  await expect(restore(page)).toBeEnabled();
  await page.evaluate(() => {
    window.observationFixture.append(1);
    window.observationFixture.publishScenes();
    window.observationFixture.refresh();
  });
  const compact = page.getByRole("region", { name: "観察の内容" });
  await expect(compact).toContainText("記録 2043");
  await expect(compact).not.toContainText(description);
  await restore(page).click();
  const published = log(page)
    .locator("article")
    .filter({ hasText: description });
  await expect(published).toHaveCount(1);
  await expect(published).toContainText("· 情景");
});
