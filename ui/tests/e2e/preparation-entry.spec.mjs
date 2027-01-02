import { expect, test } from "@playwright/test";

const label = "観察をはじめる準備";
const button = (page, name) => page.getByRole("button", { name, exact: true });

test.beforeEach(async ({ context, baseURL }) => {
  await context.route("**/*", (route) =>
    new URL(route.request().url()).origin === baseURL
      ? route.continue()
      : route.abort(),
  );
});

async function expectBothEntries(page) {
  for (const tab of ["箱庭", "観察"]) {
    await button(page, tab).click();
    await expect(button(page, label)).toBeVisible();
  }
}

test("preparation entry follows the selected world and place", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=multi-scope&preparation",
  );
  const tree = page.getByRole("region", { name: "世界と場" });
  await expectBothEntries(page);

  await button(tree, "世界B").click();
  await button(tree, "Bの場").click();
  await expect(
    page.getByRole("button", { name: "観察を始める" }),
  ).toBeDisabled();
  await expectBothEntries(page);
  await expect(button(tree, "庭の世界")).toHaveAttribute(
    "aria-expanded",
    "true",
  );
  await button(tree, "庭").click();
  await expect(
    page.getByRole("button", { name: "観察を始める" }),
  ).toBeEnabled();
  await expectBothEntries(page);

  await button(tree, "別の庭").click();
  await expect(
    page.getByRole("button", { name: "観察を始める" }),
  ).toBeDisabled();
  await expectBothEntries(page);
  await button(tree, "庭").click();
  await expect(
    page.getByRole("button", { name: "観察を始める" }),
  ).toBeEnabled();
  await expectBothEntries(page);

  expect(
    await page.evaluate(() =>
      window.preparationScopeCalls.map(({ command }) => command),
    ),
  ).toEqual(Array(4).fill("select_observation_scope"));
});

test("preparation entry stays available during accounting review and inconclusive reads", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=onboarding-models",
  );
  await page.waitForFunction(() => Boolean(window.onboardingSnapshot));
  const reflectPreparation = (state) =>
    page.evaluate((state) => {
      const snapshot = window.onboardingSnapshot;
      snapshot.observationPreparation = state;
      snapshot.busy = state === "Active";
      snapshot.startPreparation =
        state === "Incomplete" ? ["AccountingReviewRequired"] : [];
      document.dispatchEvent(new Event("visibilitychange"));
    }, state);
  for (const state of [undefined, "Active", "Incomplete"]) {
    await reflectPreparation("Ready");
    await expectBothEntries(page);
    await reflectPreparation(state);
    await expectBothEntries(page);
  }
  await button(page, label).click();
  const guide = page.getByRole("region", { name: label });
  await expect(guide).toBeVisible();
  await expect(guide).toContainText("世界の予算設定は不要です");
  expect(await page.evaluate(() => window.onboardingCalls)).toEqual([]);
  await button(guide, "復旧を確認").click();
  await expect(
    page.getByRole("heading", { name: "復旧", exact: true }),
  ).toBeVisible();
  expect(await page.evaluate(() => window.onboardingCalls)).toEqual([]);
});

test("the garden entry remains available while the first world is being applied", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=onboarding-models",
  );
  await page.waitForFunction(() => Boolean(window.onboardingSnapshot));
  await page.evaluate(() => {
    const snapshot = window.onboardingSnapshot;
    snapshot.catalog = { ...snapshot.catalog, world: null, place: null };
    snapshot.editingCatalog = {
      ...snapshot.editingCatalog,
      world: null,
      place: null,
    };
    snapshot.startPreparation = ["ParticipantMissing"];
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await button(page, "箱庭").click();
  await expect(button(page, label)).toBeVisible();
  await button(page, label).click();
  await expect(page.getByRole("region", { name: label })).toBeVisible();
  expect(await page.evaluate(() => window.onboardingCalls)).toEqual([]);
});

test("re-entry waits for a fresh read and retries failure without repeating an operation", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=onboarding-models&journey",
  );
  await page.waitForFunction(() => !!window.onboardingSnapshotGate);
  await button(page, "箱庭").click();
  const time = new Date("2027-01-02T00:00:00Z");
  await page.clock.install({ time });
  await page.clock.pauseAt(new Date(time.getTime() + 500));
  await page.evaluate(() => window.onboardingSnapshotGate.hold());
  expect(
    await page.evaluate(() => window.onboardingSnapshotGate.isHeld()),
  ).toBe(true);
  await button(page, label).dispatchEvent("click");
  const guide = page.getByRole("region", { name: label });
  await expect(button(page, "箱庭")).toHaveAttribute("aria-current", "page");
  await button(page, "設定").dispatchEvent("click");
  await expect(button(page, "準備に戻る")).toHaveCount(0);
  await button(page, "箱庭").dispatchEvent("click");
  await button(page, label).dispatchEvent("click");
  await page.clock.resume();
  await page.evaluate(() => {
    const snapshot = window.onboardingSnapshot;
    snapshot.observationPreparation = "Ready";
    snapshot.startPreparation = [];
    snapshot.editingCatalog = {
      ...snapshot.editingCatalog,
      profiles: snapshot.editingCatalog.profiles.map((profile, index) =>
        index === 0 ? { ...profile, revision: profile.revision + 1 } : profile,
      ),
    };
    window.onboardingSnapshotGate.release();
  });
  await expect(guide).toContainText("設定の反映を待っています");
  await expect(guide).not.toContainText("開始前の条件が揃いました");

  await button(page, "箱庭").click();
  await page.evaluate(() => window.onboardingSnapshotGate.failNext());
  await button(page, label).click();
  await expect(guide.getByRole("alert")).toContainText(
    "保存済みの準備状況を確認できませんでした",
  );
  await expect(guide.getByText("必須の準備")).toHaveCount(0);
  const retry = button(guide, "状態を読み込み直す");
  await retry.press("Enter");
  await expect(guide.getByRole("heading", { level: 2 })).toBeFocused();
  await expect(guide).toContainText("設定の反映を待っています");
  expect(await page.evaluate(() => window.onboardingCalls)).toEqual([]);
});

test("keyboard returns from a targetless settings visit at 200 percent zoom", async ({
  page,
}) => {
  await page.setViewportSize({ width: 640, height: 760 });
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=onboarding-models",
  );
  await page.evaluate(() => {
    document.documentElement.style.zoom = "2";
  });
  await button(page, "箱庭").click();
  const entry = button(page, label);
  await entry.press("Enter");
  const guide = page.getByRole("region", { name: label });
  await expect(guide.getByRole("heading", { level: 2 })).toBeFocused();
  await button(guide, "接続とモデルを開く").press("Enter");
  const edit = button(page, "接続先を編集").first();
  await edit.press("Enter");
  const dialog = page.getByRole("dialog", { name: /接続先/ });
  await expect(dialog).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(edit).toBeFocused();
  await button(page, "準備に戻る").press("Enter");
  await expect(guide.getByRole("heading", { level: 2 })).toBeFocused();
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(640);
  await button(page, "設定").click();
  await expect(button(page, "準備に戻る")).toHaveCount(0);
  expect(await page.evaluate(() => window.onboardingCalls)).toEqual([]);
});

test("an accepted save can be read after abandoning its guided route", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=onboarding-read-error",
  );
  await button(page, label).click();
  const guide = page.getByRole("region", { name: label });
  await button(guide, "接続先を追加").click();
  const editor = page.getByRole("dialog", { name: "接続先を追加" });
  await editor.getByLabel("接続名").fill("再取得の接続先");
  await button(editor, "接続先を保存").click();
  await expect(editor).toContainText("最新の状態を読み込めませんでした");
  await page.keyboard.press("Escape");
  await expect(guide).toContainText(
    "操作は受け付けました。最新の状態を読み込み直してください。",
  );
  await button(page, "設定").click();
  await expect(button(page, "準備に戻る")).toHaveCount(0);
  await button(page, "状態を読み込み直す").click();
  await expect(button(page, "状態を読み込み直す")).toHaveCount(0);
  await expect(guide).toHaveCount(0);
  await expect(button(page.getByRole("navigation"), "設定")).toHaveAttribute(
    "aria-current",
    "page",
  );
  await button(page, "箱庭").click();
  await button(page, label).click();
  await expect(guide).toContainText(
    "接続先は登録済み。モデルを登録してください。",
  );
  expect(
    await page.evaluate(() =>
      window.onboardingCalls.map(({ command }) => command),
    ),
  ).toEqual(["apply_change"]);
});
