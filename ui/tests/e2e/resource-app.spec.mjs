import { expect, test } from "@playwright/test";

const scenes = [
  "navigation",
  "observe",
  "dormant",
  "manage",
  "usage",
  "setup",
  "models",
  "reasoning",
  "recovery",
];

for (const width of [500, 1182]) {
  for (const scene of scenes) {
    test(`${scene} at ${width}px`, async ({ page, context, baseURL }) => {
      const externalRequests = [];
      await context.route("**/*", (route) => {
        const url = new URL(route.request().url());
        if (url.origin === baseURL) return route.continue();
        externalRequests.push(url.origin);
        return route.abort();
      });
      await page.setViewportSize({ width, height: 832 });
      await page.goto(`/ui/tests/fixtures/resource-ui.html?scene=${scene}`);

      const output = page.locator("#resource-ui-result");
      await expect(output).not.toBeEmpty({ timeout: 20_000 });
      const result = JSON.parse(await output.textContent());
      expect(result.scene).toBe(scene);
      expect(result.errors).toEqual([]);
      expect(result.passed).toBe(true);
      if (scene === "navigation") {
        await page.getByRole("button", { name: "住人", exact: true }).click();
        await page.getByRole("button", { name: "新しい住人を登録" }).click();
        const checkbox = page.getByRole("checkbox", {
          name: /登録時に1回だけ持続力を評価する/,
        });
        await expect(checkbox).not.toBeChecked();
        await checkbox.press("Space");
        await expect(checkbox).toBeChecked();
        await checkbox.press("Space");
        await expect(checkbox).not.toBeChecked();
      }
      expect(externalRequests).toEqual([]);
    });
  }
}

test("preparation opens the exact editor and returns after a successful save", async ({
  page,
}) => {
  await page.setViewportSize({ width: 500, height: 832 });
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=onboarding");
  const guide = page.getByRole("region", { name: "観察をはじめる準備" });
  await expect(guide).toBeVisible();
  await guide.getByRole("button", { name: "接続先を追加" }).press("Enter");
  const editor = page.getByRole("dialog", { name: "接続先を追加" });
  await expect(editor.getByLabel("接続名")).toBeFocused();
  await editor.getByLabel("接続名").fill("Conflict");
  await editor.getByLabel("送信先のAPI URL").fill("https://fixture.invalid/v1");
  await editor.getByRole("button", { name: "接続先を保存" }).click();
  await expect(editor.getByRole("alert")).toContainText("変更がありました");
  await expect(editor.getByLabel("送信先のAPI URL")).toHaveValue(
    "https://fixture.invalid/v1",
  );
  await editor.getByLabel("接続名").fill("隔離テスト");
  await editor.getByRole("button", { name: "接続先を保存" }).click();
  await expect(
    guide.getByRole("button", { name: "モデルを登録" }),
  ).toBeVisible();
  await expect(editor).toHaveCount(0);
  expect(
    await page.evaluate(() =>
      window.onboardingCalls.map(({ command }) => command),
    ),
  ).toEqual(["apply_change", "apply_change"]);
});

test("preparation retries only the snapshot when a save succeeded", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=onboarding-read-error",
  );
  const guide = page.getByRole("region", { name: "観察をはじめる準備" });
  await guide.getByRole("button", { name: "接続先を追加" }).click();
  const editor = page.getByRole("dialog", { name: "接続先を追加" });
  await editor.getByLabel("接続名").fill("隔離テスト");
  await editor.getByRole("button", { name: "接続先を保存" }).click();
  await expect(editor.getByRole("alert")).toContainText(
    "最新の状態を読み込めません",
  );
  await expect(editor.getByLabel("接続名")).toHaveValue("隔離テスト");
  await editor.getByRole("button", { name: "状態を読み込み直す" }).click();
  await expect(
    guide.getByRole("button", { name: "モデルを登録" }),
  ).toBeVisible();
  expect(
    await page.evaluate(() =>
      window.onboardingCalls.map(({ command }) => command),
    ),
  ).toEqual(["apply_change"]);
});

test("preparation reuses an existing model and offers either world creation path", async ({
  page,
}) => {
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=onboarding-ready");
  const guide = page.getByRole("region", { name: "観察をはじめる準備" });
  await expect(guide).toContainText("既存の接続先 / 登録済みモデル");
  await expect(guide.getByRole("button", { name: "接続先を追加" })).toHaveCount(
    0,
  );
  const manual = guide.getByRole("button", { name: "自分で世界を登録" });
  await manual.click();
  const editor = page.getByRole("dialog", { name: "自分で世界を登録" });
  await expect(editor).toBeVisible();
  await editor.press("Escape");
  await expect(
    guide.getByRole("heading", { name: "観察をはじめる準備" }),
  ).toBeFocused();
  await guide.getByRole("button", { name: "サンプルを確認" }).click();
  const samples = page.getByRole("dialog", { name: "サンプルを確認" });
  await samples.getByRole("button", { name: "この内容で登録確定" }).click();
  await expect(
    guide.getByRole("button", { name: "世界の上限設定" }),
  ).toBeVisible();
  expect(
    await page.evaluate(() =>
      window.onboardingCalls.map(({ command }) => command),
    ),
  ).toEqual(["sample_definitions", "load_samples"]);
});

test("preparation keeps identically named models and resident assessment distinct", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=onboarding-models",
  );
  await page.getByRole("button", { name: "観察をはじめる準備" }).click();
  const guide = page.getByRole("region", { name: "観察をはじめる準備" });
  await expect(guide).toContainText("記憶特性評価済み");
  await expect(
    guide.getByRole("button", { name: "記憶特性を評価", exact: true }),
  ).toHaveCount(0);
  await expect(guide).toContainText("開始前の条件が揃いました");
  await expect(guide.getByRole("button", { name: "観察画面へ" })).toBeVisible();
  await expect(
    guide.getByRole("button", { name: "使うモデルを選ぶ" }),
  ).toBeVisible();
  const east = guide
    .getByRole("listitem")
    .filter({ hasText: /^東の接続先 \/ 同名モデル/ });
  await east.getByRole("button", { name: "モデルの応答確認へ" }).click();
  const dialog = page.getByRole("dialog", {
    name: "モデルの応答を確認 — 東の接続先 / 同名モデル",
  });
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText("承認すると");
  await dialog.press("Escape");
  await page.evaluate(() => {
    const state = window.onboardingSnapshot;
    state.editingCatalog = structuredClone(state.catalog);
    state.editingCatalog.profiles[1].revision += 1;
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await expect(guide).toContainText(
    "東の接続先 / 同名モデル — 登録済み。設定の反映を待っています。",
  );
  await expect(guide).toContainText(
    "西の接続先 / 同名モデル — 会話用の接続とモデル設定を確認済み",
  );
  await page.evaluate(() => {
    window.onboardingSnapshot.observationPreparation = "BudgetWaiting";
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await expect(guide).toContainText("開始すると予算待ちになります");
  await expect(guide.getByRole("button", { name: "観察画面へ" })).toHaveCount(
    0,
  );
  expect(await page.evaluate(() => window.onboardingCalls)).toEqual([]);
});

test("preparation remains reachable when native start is blocked", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=onboarding-models&blocked",
  );
  await expect(
    page.getByRole("button", { name: "観察を始める" }),
  ).toBeDisabled();
  await page
    .getByRole("button", { name: "観察をはじめる準備" })
    .click({ timeout: 2000 });
  await expect(
    page.getByRole("region", { name: "観察をはじめる準備" }),
  ).toBeVisible();
  expect(await page.evaluate(() => window.onboardingCalls)).toEqual([]);
});
