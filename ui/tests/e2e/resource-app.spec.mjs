import { expect, test } from "@playwright/test";
import { runPreparationJourney } from "./preparation-journey.mjs";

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
        const memory = page.getByRole("checkbox", {
          name: /登録時に1回だけ記憶特性を評価する/,
        });
        const dialog = page.getByRole("dialog", { name: "新しい住人を登録" });
        await expect(checkbox).not.toBeChecked();
        await expect(memory).not.toBeChecked();
        await expect(
          dialog.getByText("生成リクエストは最大0回", { exact: false }),
        ).toBeVisible();
        await checkbox.press("Space");
        await expect(checkbox).toBeChecked();
        await expect(
          dialog.getByText("生成リクエストは最大1回", { exact: false }),
        ).toBeVisible();
        await memory.press("Space");
        await expect(
          dialog.getByText("生成リクエストは最大2回", { exact: false }),
        ).toBeVisible();
        await checkbox.press("Space");
        await expect(checkbox).not.toBeChecked();
        await expect(memory).toBeChecked();
        await expect(
          dialog.getByText("生成リクエストは最大1回", { exact: false }),
        ).toBeVisible();
        await dialog.getByLabel("住人の名前").fill("登録確認の住人");
        await dialog.getByLabel("住人の設定（SOUL）").fill("合成SOUL");
        await dialog.getByLabel("会話に使うモデル").selectOption({ index: 1 });
        await dialog.getByRole("button", { name: "評価内容を確認" }).click();
        const review = dialog.getByRole("region", {
          name: "登録時の評価を確認",
        });
        await expect(
          review.getByText("記憶特性（短期・長期） 最大1回。合計最大1回。"),
        ).toBeVisible();
        await expect(
          review.getByText("合成接続（http://127.0.0.1:1/v1）"),
        ).toBeVisible();
        const registrations = () =>
          page.evaluate(() => window.registrationCalls);
        expect((await registrations()).map(({ command }) => command)).toEqual([
          "review_resident_registration",
        ]);
        await review.getByRole("button", { name: "入力に戻る" }).click();
        await expect(memory).toBeChecked();
        await dialog.getByRole("button", { name: "評価内容を確認" }).click();
        await dialog.getByRole("button", { name: "住人を登録確定" }).click();
        await expect(dialog).toBeHidden();
        const calls = await registrations();
        expect(calls.map(({ command }) => command)).toEqual([
          "review_resident_registration",
          "review_resident_registration",
          "register_resident",
        ]);
        expect(calls[2].args).toMatchObject({
          commandId: calls[0].args.commandId,
          value: { id: calls[0].args.value.id, markdown: "合成SOUL" },
          assessWhenReady: false,
          assessMemoryTraits: true,
          confirmation: "registration-fake-approval",
        });
      }
      expect(externalRequests).toEqual([]);
    });
  }
}

test("local evaluation starts explicitly without a world and shows completed and stopped results", async ({
  page,
  context,
  baseURL,
}) => {
  const external = [];
  await context.route("**/*", (route) => {
    const url = new URL(route.request().url());
    if (url.origin === baseURL) return route.continue();
    external.push(url.origin);
    return route.abort();
  });
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=local-evaluation");
  await page.getByRole("button", { name: "箱庭", exact: true }).click();
  const control = page.getByRole("button", { name: "合成評価", exact: true });
  const calls = () => page.evaluate(() => window.localEvaluationCalls);
  await expect(control).toBeVisible();
  expect(await calls()).toEqual([]);
  await control.click();
  await expect(page.getByText("庭 v1", { exact: false })).toBeVisible();
  await expect(page.getByText("費用 0 · 送信先 なし")).toBeVisible();
  expect(
    (await calls()).every(
      ({ command }) => command === "local_evaluation_status",
    ),
  ).toBe(true);

  const start = page.getByRole("button", { name: "評価を開始" });
  await start.click();
  const stop = page.getByRole("button", { name: "評価を停止" });
  await expect(stop).toBeVisible();
  await expect(page.getByText("芽が出ました。")).toBeVisible();
  await page.evaluate(() => window.finishLocalEvaluation());
  await expect(
    page.getByText("固定2ターン完了", { exact: false }),
  ).toBeVisible();
  await expect(page.getByText("沈黙", { exact: true })).toBeVisible();
  await expect(
    page.getByText("花壇のそばで休む", { exact: false }),
  ).toBeVisible();
  await expect(page.getByText("結果ファイル", { exact: false })).toBeVisible();

  await start.click();
  await stop.click();
  await expect(
    page.getByText("ターン境界で停止しました", { exact: false }),
  ).toBeVisible();
  await expect(page.getByText("ターン 2", { exact: true })).toHaveCount(0);
  const sent = await calls();
  expect(
    sent.filter(({ command }) => command !== "local_evaluation_status"),
  ).toEqual([
    { command: "start_local_evaluation", args: {} },
    { command: "start_local_evaluation", args: {} },
    { command: "stop_local_evaluation", args: {} },
  ]);

  await page.reload();
  await page.getByRole("button", { name: "箱庭", exact: true }).click();
  await expect(control).toBeVisible();
  expect(await calls()).toEqual([]);
  expect(external).toEqual([]);
});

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
    guide.getByRole("button", { name: "送信先を承認" }),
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
    guide.getByRole("button", { name: "送信先を承認" }),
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

async function openReviewFixture(page) {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=onboarding-models",
  );
  await page.getByRole("button", { name: "観察をはじめる準備" }).click();
  return page.getByRole("region", { name: "観察をはじめる準備" });
}

test("review regression selects only the native world or resident settlement execution", async ({
  page,
}) => {
  const guide = await openReviewFixture(page);
  await page.evaluate(() => {
    const state = window.onboardingSnapshot;
    const execution = (executionId, status, modelName) => ({
      executionId,
      status,
      modelName,
      modelId: modelName,
      scope: "World",
      worldId: `owner-of-${executionId}`,
      worldName: "精算先の世界",
      usageRevision: 1,
    });
    state.accountingExecutions = [
      execution("past-unknown", "Unknown", "過去の利用"),
      execution("resident-settlement", "PendingSettlement", "住人の評価"),
      execution("world-settlement", "PendingSettlement", "現在の世界"),
    ];
    state.observationSettlementExecutionId = "world-settlement";
    state.settings.worldTokens.admissionBlocked = true;
    state.observationPreparation = "Incomplete";
    const resident = state.residents[0];
    resident.memoryAssessmentState = "SettlementRequired";
    resident.memoryAssessmentExecutionId = "resident-settlement";
    state.setupResidents.unshift({
      agentId: resident.id,
      status: "ResidentMemoryAssessmentMissing",
    });
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await guide.getByRole("button", { name: "復旧を確認", exact: true }).click();
  let dialog = page.getByRole("dialog", { name: "保存済み実績で精算" });
  await expect(dialog).toContainText("現在の世界", { timeout: 2500 });
  await expect(dialog).toContainText("owner-of-world-settlement");
  await dialog.press("Escape");
  await guide.getByRole("button", { name: "記憶特性評価の精算へ" }).click();
  await expect(dialog).toContainText("住人の評価");
  expect(await page.evaluate(() => window.onboardingCalls)).toEqual([]);
});

test("review regression retains a valid probe after refreshing without resending", async ({
  page,
}) => {
  const guide = await openReviewFixture(page);
  await guide.getByRole("button", { name: "モデルの応答確認へ" }).click();
  const dialog = page.getByRole("dialog", { name: /東の接続先/ });
  await dialog.getByLabel("今回だけ許可するトークン上限").fill("4096");
  await dialog.getByRole("button", { name: "今回の内容と上限を確認" }).click();
  await dialog.getByRole("button", { name: "状態を読み込み直す" }).click();
  const approve = dialog.getByRole("button", {
    name: "表示した上限で承認して実行",
  });
  await expect(approve).toBeVisible({ timeout: 2500 });
  await expect(dialog).toContainText("4096");
  await page.evaluate(() => {
    window.onboardingSnapshot.activeProbeReviewId = null;
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await expect(approve).toHaveCount(0);
  await expect(dialog).toContainText("確認内容を作り直してください");
  expect(
    await page.evaluate(() =>
      window.onboardingCalls.map(({ command }) => command),
    ),
  ).toEqual(["review_connection_probe"]);
});

test("review regression model edit survives concurrent revisions and requires reconfirmation", async ({
  page,
}) => {
  const guide = await openReviewFixture(page);
  await page.evaluate(() => {
    window.onboardingSnapshot.modelPreparation[1].status = "ModelContract";
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await guide
    .getByRole("button", { name: "API形式とモデル情報を確認" })
    .click();
  const dialog = page.getByRole("dialog", {
    name: "API形式とモデル情報を確認",
  });
  const evidence = dialog.getByLabel("出典（任意）");
  await evidence.fill("保持する合成の出典");
  await page.evaluate(() => {
    window.onboardingSnapshot.catalog.profiles[1].revision++;
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await expect(dialog.getByRole("alert")).toContainText("編集中に", {
    timeout: 2500,
  });
  await expect(evidence).toHaveValue("保持する合成の出典");
  const save = dialog.getByRole("button", {
    name: "API形式とモデル情報を保存",
  });
  await expect(save).toBeDisabled();
  await dialog
    .getByRole("button", { name: "最新の設定を確認して入力を引き継ぐ" })
    .click();
  await expect(evidence).toHaveValue("保持する合成の出典");
  await expect(save).toBeEnabled();
  expect(await page.evaluate(() => window.onboardingCalls)).toEqual([]);
  await save.click();
  await expect(guide).toBeVisible();
  const writes = await page.evaluate(() => window.onboardingCalls);
  expect(writes).toHaveLength(1);
  expect(writes[0]).toMatchObject({
    command: "save_token_model",
    args: {
      value: { profileRevision: 2, evidenceSource: "保持する合成の出典" },
    },
  });
});

test("review regression shows an accepted invitation waiting for application", async ({
  page,
}) => {
  const guide = await openReviewFixture(page);
  await page.evaluate(() => {
    const state = window.onboardingSnapshot;
    const agentId = state.residents[0].id;
    state.memberships = [{ agentId, present: false, revision: 1 }];
    state.editingMemberships = [{ agentId, present: true, revision: 2 }];
    state.observationPreparation = "Incomplete";
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await expect(guide).toContainText("招待済み・参加の反映待ち", {
    timeout: 2500,
  });
  await expect(guide.getByRole("button", { name: "場に招く" })).toHaveCount(0);
  await page.evaluate(() => {
    const state = window.onboardingSnapshot;
    state.memberships = structuredClone(state.editingMemberships);
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await expect(guide).not.toContainText("招待済み・参加の反映待ち");
  expect(await page.evaluate(() => window.onboardingCalls)).toEqual([]);
});

test("review regression completes preparation and explicit start and stop with a fake", async ({
  page,
  context,
  baseURL,
}) => {
  const requests = [];
  await context.route("**/*", (route) => {
    if (new URL(route.request().url()).origin === baseURL)
      return route.continue();
    requests.push(route.request().url());
    return route.abort();
  });
  await runPreparationJourney(page, baseURL);
  expect(requests).toEqual([]);
});

test("preparation requires a saved and applied world before offering an existing model probe", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=onboarding-ready&probe-needs-world",
  );
  const guide = page.getByRole("region", { name: "観察をはじめる準備" });
  const next = guide.locator("h3 + div").first();
  const response = guide.getByRole("button", { name: "モデルの応答確認へ" });
  await expect(
    next.getByRole("button", { name: "サンプルを確認" }),
  ).toBeVisible({ timeout: 2500 });
  await expect(
    guide.getByRole("button", { name: "自分で世界を登録" }),
  ).toBeVisible();
  await expect(guide).toContainText(
    "世界を登録してからモデルの応答を確認できます",
  );
  await expect(response).toHaveCount(0);

  const tab = (name) =>
    page.getByRole("navigation").getByRole("button", { name, exact: true });
  await tab("設定").click();
  await expect(
    page.getByRole("button", { name: "モデルの応答を確認" }),
  ).toHaveCount(0);
  await tab("箱庭").click();
  await next.getByRole("button", { name: "サンプルを確認" }).click();
  await page
    .getByRole("dialog", { name: "サンプルを確認" })
    .getByRole("button", { name: "この内容で登録確定" })
    .click();
  await expect(guide).toContainText("世界の登録を反映しています");
  await expect(response).toHaveCount(0);

  await page.evaluate(() => {
    const snapshot = window.onboardingSnapshot;
    snapshot.catalog = { ...snapshot.editingCatalog };
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await expect(
    next.getByRole("button", { name: "モデルの応答確認へ" }),
  ).toBeVisible();
  expect(
    await page.evaluate(() =>
      window.onboardingCalls.map(({ command }) => command),
    ),
  ).toEqual(["sample_definitions", "load_samples"]);
  await response.click();
  const review = page.getByRole("dialog", {
    name: "モデルの応答を確認 — 既存の接続先 / 登録済みモデル",
  });
  await review.getByLabel("今回だけ許可するトークン上限").fill("4096");
  await review.getByRole("button", { name: "今回の内容と上限を確認" }).click();
  await expect(
    review.getByRole("button", { name: "表示した上限で承認して実行" }),
  ).toBeVisible();
  const calls = await page.evaluate(() => window.onboardingCalls);
  expect(calls.map(({ command }) => command)).toEqual([
    "sample_definitions",
    "load_samples",
    "review_connection_probe",
  ]);
  expect(calls.at(-1).args.profileId).toBe("ready-profile");
});

test("selected Fresh UI requires review and confirmation without contacting its configured model", async ({
  page,
  context,
  baseURL,
}) => {
  const external = [];
  await context.route("**/*", (route) => {
    const url = new URL(route.request().url());
    if (url.origin === baseURL) return route.continue();
    external.push(url.origin);
    return route.abort();
  });
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=selected-evaluation",
  );
  await page.getByRole("button", { name: "箱庭", exact: true }).click();
  const panel = page.locator("#selected-evaluation-content");
  const applications = () =>
    page.evaluate(() => window.selectedEvaluationCalls);
  expect(await applications()).toEqual([]);
  await page.getByRole("button", { name: "設定済みの箱庭で評価" }).click();
  await page
    .getByRole("combobox", { name: "住人", exact: true })
    .selectOption({ label: "アリス" });
  await page
    .getByRole("combobox", { name: "モデル", exact: true })
    .selectOption({ label: "selected-fixture-model · 合成 LAN" });
  const review = page.getByRole("button", { name: "条件を確認", exact: true });
  await review.click();
  await expect(panel.getByText("登録したWORLD", { exact: true })).toBeVisible();
  await expect(panel.getByText("登録したSOUL", { exact: true })).toBeVisible();
  await expect(panel.getByText("3分間隔 · 開始から9時間28分")).toBeVisible();
  await expect(panel.getByText("最大3回 · 10 / 30 / 60秒")).toBeVisible();
  await expect(
    page.getByText("http://192.168.55.44:18743/v1", { exact: true }),
  ).toBeVisible();
  const start = page.getByRole("button", { name: "この条件で評価を開始" });
  await expect(start).toBeDisabled();
  await page.getByRole("button", { name: "取消", exact: true }).click();
  expect(
    (await applications()).filter(
      ({ command }) => command === "start_selected_evaluation",
    ),
  ).toEqual([]);
  await review.click();
  await page
    .getByRole("checkbox", {
      name: "この自己管理接続と転送先で課金されないことを確認しました",
    })
    .check();
  await start.click();
  await expect(
    page.getByText("C:/selected-fixture/selected-result.json"),
  ).toBeVisible();
  const sends = (await applications()).filter(
    ({ command }) => command === "start_selected_evaluation",
  );
  expect(sends).toHaveLength(1);
  expect(sends[0].args).toEqual({
    selection: {
      worldId: "11111111-1111-4111-8111-111111111111",
      placeId: "22222222-2222-4222-8222-222222222222",
      residentId: "33333333-3333-4333-8333-333333333333",
      profileId: "66666666-6666-4666-8666-666666666666",
      maxTurns: 2,
    },
    confirmation: "fixture-confirmation",
    confirmedUnmetered: true,
  });
  expect(external).toEqual([]);
});

test("comparison Fresh UI confirms two conditions, starts once and shows unstarted trials after Stop", async ({
  page,
  context,
  baseURL,
}) => {
  const external = [];
  await context.route("**/*", (route) => {
    const url = new URL(route.request().url());
    if (url.origin === baseURL) return route.continue();
    external.push(url.origin);
    return route.abort();
  });
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=selected-evaluation&longComparison=1",
  );
  await page.getByRole("button", { name: "箱庭", exact: true }).click();
  await page.getByRole("button", { name: "設定済みの箱庭で評価" }).click();
  const panel = page.locator("#selected-evaluation-content");
  await panel.getByLabel("評価方法").selectOption("comparison");
  await panel.getByRole("button", { name: "現在の定義を転記" }).click();

  for (const condition of ["A", "B"]) {
    await panel.getByText("条件 " + condition + " の世界と場").click();
    await panel.getByLabel(condition + " WORLD の名前").fill("合成世界");
    await panel.getByLabel(condition + " WORLD の本文").fill("世界の本文");
    await panel.getByLabel(condition + " PLACE の名前").fill("場 " + condition);
    await panel
      .getByLabel(condition + " PLACE の本文")
      .fill("場の本文 " + condition);
  }
  await panel.getByText("共通の3住人", { exact: true }).click();
  const longSoul = "あ".repeat(12_376) + "x😀e\u0301\r\n\r\\  ";
  expect(Buffer.byteLength(longSoul)).toBe(37142);
  await panel
    .getByLabel("比較で使う共通モデル")
    .selectOption({ label: "selected-fixture-model" });
  await panel.getByLabel("条件ごとの反復").selectOption("2");
  await panel.getByRole("button", { name: "比較条件を確認" }).click();
  await expect(panel.getByText("A1 → B1 → A2 → B2 · 各2ターン")).toBeVisible();
  const firstSoul = panel.getByLabel("住人 1 SOUL の本文");
  const pasteOverField = async (text) => {
    await firstSoul.press("ControlOrMeta+a");
    await firstSoul.evaluate((field, contents) => {
      const clipboardData = new DataTransfer();
      clipboardData.setData("text/plain", contents);
      field.dispatchEvent(
        new ClipboardEvent("paste", {
          bubbles: true,
          cancelable: true,
          clipboardData,
        }),
      );
    }, text);
  };
  const typed = "base text  ";
  await firstSoul.fill(typed);
  await firstSoul.press("End");
  await firstSoul.press("x");
  await expect(firstSoul).toHaveValue(typed + "x");
  await firstSoul.press("ControlOrMeta+z");
  await expect(firstSoul).toHaveValue(typed);

  const prior = "元の文\r\n2行目\r末尾  ";
  const content = (text) => text.replace(/\r\n?/g, "\n");
  await pasteOverField(prior);
  await expect(firstSoul).toHaveValue(content(prior));
  await pasteOverField(longSoul);
  await expect(firstSoul).toHaveValue(content(longSoul));
  await firstSoul.press("ControlOrMeta+z");
  await expect(firstSoul).toHaveValue(content(prior));
  await panel.getByRole("button", { name: "比較条件を確認" }).click();
  await expect(panel.getByText("A1 → B1 → A2 → B2 · 各2ターン")).toBeVisible();
  await firstSoul.press("ControlOrMeta+Shift+z");
  await expect(firstSoul).toHaveValue(content(longSoul));
  await firstSoul.press("ControlOrMeta+z");
  await expect(firstSoul).toHaveValue(content(prior));
  await firstSoul.press("ControlOrMeta+y");
  await expect(firstSoul).toHaveValue(content(longSoul));
  await expect(
    panel.getByText("37,142 / 1,048,576 UTF-8 バイト"),
  ).toBeVisible();
  await panel.getByRole("button", { name: "比較条件を確認" }).click();
  await expect(panel.getByText("A1 → B1 → A2 → B2 · 各2ターン")).toBeVisible();
  await expect(panel.getByText("http://192.168.55.44:18743/v1")).toBeVisible();
  await expect(
    panel.getByText(
      "準備 24 · ターン 32 · 記憶 512 要求。2326528 tokens · 116742秒",
    ),
  ).toBeVisible();
  await expect(panel.getByText("最大3回 · 10 / 30 / 60秒")).toBeVisible();
  await expect(panel.getByText("宣言した条件差分")).toBeVisible();
  await expect(
    panel.getByText("判断 default · 発話 low · 記憶 nonReasoning"),
  ).toBeVisible();
  await expect(panel.getByText("ローカル概算")).toBeVisible();
  await expect(
    panel.getByText(
      "文脈 4096 tokens · 出力 512 tokens · 生成タイムアウト 180秒",
    ),
  ).toBeVisible();
  const start = panel.getByRole("button", { name: "この条件で比較評価を開始" });
  await expect(start).toBeDisabled();
  const calls = () => page.evaluate(() => window.selectedEvaluationCalls);
  expect(
    (await calls()).filter(({ command }) => command.startsWith("start_")),
  ).toEqual([]);
  await panel
    .getByRole("checkbox", {
      name: "この自己管理接続と転送先で課金されないことを確認しました",
    })
    .check();
  await start.click();
  await expect(panel.getByRole("status").getByText("評価中")).toBeVisible();
  await panel.getByRole("button", { name: "比較評価を停止" }).click();
  await expect(panel.getByText("B1 · 未開始 · 0/2ターン")).toBeVisible();
  await expect(
    panel.getByText("C:/selected-fixture/comparison/comparison-result.json"),
  ).toBeVisible();
  const starts = (await calls()).filter(
    ({ command }) => command === "start_comparison_evaluation",
  );
  expect(starts).toHaveLength(1);
  const previews = (await calls()).filter(
    ({ command }) => command === "preview_comparison_evaluation",
  );
  expect(
    previews.map(({ args }) => args.residents[0].soul.markdown === longSoul),
  ).toEqual([true, false, true]);
  expect(previews[1].args.residents[0].soul.markdown).toBe(prior);
  expect(starts[0].args.selection.residents[0].soul.markdown === longSoul).toBe(
    true,
  );
  expect(
    starts[0].args.selection.residents.map(({ soul }) => soul.name),
  ).toEqual(["合成 1", "合成 2", "合成 3"]);
  expect(starts[0].args).toMatchObject({
    confirmation: "fixture-comparison",
    confirmedUnmetered: true,
  });
  expect(external).toEqual([]);
});

test("comparison plan import requires a fresh matching preview and explicit approval", async ({
  page,
}) => {
  const open = async () => {
    await page.getByRole("button", { name: "箱庭", exact: true }).click();
    await page.getByRole("button", { name: "設定済みの箱庭で評価" }).click();
    const panel = page.locator("#selected-evaluation-content");
    await panel.getByLabel("評価方法").selectOption("comparison");
    return panel;
  };
  const setMode = (mode) =>
    page.evaluate((mode) => {
      window.comparisonImport.mode = mode;
    }, mode);

  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=selected-evaluation",
  );
  let panel = await open();
  const load = panel.getByRole("button", { name: "計画ファイルを読み込む" });
  const check = panel.getByRole("button", { name: "取込条件を再確認" });
  const confirmation = panel.getByRole("region", { name: "比較の開始確認" });
  const approval = confirmation.getByRole("checkbox");
  const start = confirmation.getByRole("button", {
    name: "この条件で比較評価を開始",
  });
  await load.click();
  await expect(
    confirmation.getByText("A1 → B1 → A2 → B2 · 各2ターン"),
  ).toBeVisible();
  await expect(
    confirmation.getByText("2000-01-01T12:00:00+09:00"),
  ).toBeVisible();
  await expect(
    confirmation.getByText(/予定の終了時刻を過ぎます/),
  ).toBeVisible();
  await panel.getByText("条件 B の世界と場", { exact: true }).click();
  await expect(panel.getByLabel("B PLACE の名前")).toHaveValue("取込 B");
  await expect(panel.getByLabel("B PLACE の名前")).toBeDisabled();
  await approval.check();
  await expect(start).toBeEnabled();

  await setMode("cancel");
  await load.click();
  await expect(confirmation).toHaveCount(0);
  await expect(panel.getByLabel("B PLACE の名前")).toHaveValue("取込 B");
  await setMode("mismatch");
  await check.click();
  await expect(confirmation.getByRole("alert")).toContainText(
    "出力上限（計画 1、実効 512）",
  );
  await expect(confirmation.getByRole("alert")).toContainText(
    "比較全体のトークン上限",
  );
  await expect(start).toBeDisabled();
  await expect(approval).toHaveCount(0);

  await setMode("bad-digest");
  await load.click();
  await expect(
    panel.getByRole("alert").filter({ hasText: "照合値" }),
  ).toContainText("条件 B の PLACE");
  await expect(panel.getByLabel("B PLACE の名前")).toHaveValue("取込 B");

  await setMode("valid");
  await check.click();
  await expect(approval).not.toBeChecked();
  await panel.getByRole("button", { name: "手入力として編集" }).click();
  await expect(confirmation).toHaveCount(0);
  await expect(panel.getByLabel("B PLACE の名前")).toBeEnabled();

  await page.evaluate(() => {
    window.comparisonImport.hold = true;
  });
  await load.click();
  await expect
    .poll(() => page.evaluate(() => !!window.comparisonImport.release))
    .toBe(true);
  await panel.getByLabel("評価方法").selectOption("single");
  await panel.getByLabel("評価方法").selectOption("comparison");
  await page.evaluate(() => window.comparisonImport.release());
  await expect(
    panel.getByRole("button", { name: "手入力として編集" }),
  ).toHaveCount(0);
  await expect(confirmation).toHaveCount(0);
  expect(
    await page.evaluate(() =>
      window.selectedEvaluationCalls.filter(({ command }) =>
        /^(start_|approve_|execute_)/.test(command),
      ),
    ),
  ).toEqual([]);

  await page.reload();
  panel = await open();
  await expect(confirmation).toHaveCount(0);
  await load.click();
  await expect(start).toBeDisabled();
  await approval.check();
  await start.click();
  const starts = await page.evaluate(() =>
    window.selectedEvaluationCalls.filter(
      ({ command }) => command === "start_comparison_evaluation",
    ),
  );
  expect(starts).toHaveLength(1);
  expect(starts[0].args.confirmedUnmetered).toBe(true);
  expect(starts[0].args.selection.residents[0].soul.markdown).toBe(
    "あ".repeat(12_376) + "x😀e\u0301\r\n\r\\  ",
  );
});

test("comparison IME commit and cancellation preserve the raw draft and undo selection", async ({
  page,
  context,
  baseURL,
}) => {
  await context.route("**/*", (route) =>
    new URL(route.request().url()).origin === baseURL
      ? route.continue()
      : route.abort(),
  );
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=selected-evaluation&longComparison=1",
  );
  await page.getByRole("button", { name: "箱庭", exact: true }).click();
  await page.getByRole("button", { name: "設定済みの箱庭で評価" }).click();
  const panel = page.locator("#selected-evaluation-content");
  await panel.getByLabel("評価方法").selectOption("comparison");
  await panel.getByRole("button", { name: "現在の定義を転記" }).click();
  await panel
    .getByLabel("比較で使う共通モデル")
    .selectOption({ label: "selected-fixture-model" });
  await panel.getByText("共通の3住人", { exact: true }).click();
  const editor = panel.getByLabel("住人 1 SOUL の本文");
  const cdp = await context.newCDPSession(page);
  const selectedRange = () =>
    editor.evaluate((field) => [
      field.selectionStart,
      field.selectionEnd,
      field.selectionDirection,
    ]);
  const compose = (text) =>
    cdp.send("Input.imeSetComposition", {
      text,
      selectionStart: text.length,
      selectionEnd: text.length,
    });
  const recordedBody = async () => {
    await panel.getByRole("button", { name: "比較条件を確認" }).click();
    return page.evaluate(
      () =>
        window.selectedEvaluationCalls
          .filter(({ command }) => command === "preview_comparison_evaluation")
          .at(-1).args.residents[0].soul.markdown,
    );
  };

  await editor.fill("base ");
  await editor.press("End");
  await compose("k");
  await expect(editor).toHaveValue("base k");
  await compose("か");
  await expect(editor).toHaveValue("base か");
  await cdp.send("Input.insertText", { text: "仮名" });
  await expect(editor).toHaveValue("base 仮名");
  await editor.press("ControlOrMeta+z");
  expect(await recordedBody()).toBe("base ");
  await expect(editor).toHaveValue("base ");
  await editor.press("ControlOrMeta+Shift+z");
  await expect(editor).toHaveValue("base 仮名");

  const prior = "先頭\r\n\r座席\r後ろ  ";
  await editor.press("ControlOrMeta+a");
  await editor.evaluate((field, text) => {
    const clipboardData = new DataTransfer();
    clipboardData.setData("text/plain", text);
    field.dispatchEvent(
      new ClipboardEvent("paste", {
        bubbles: true,
        cancelable: true,
        clipboardData,
      }),
    );
  }, prior);
  await expect(editor).toHaveValue("先頭\n\n座席\n後ろ  ");
  await editor.evaluate((field) => field.setSelectionRange(4, 6, "backward"));
  await compose("k");
  await expect(editor).toHaveValue("先頭\n\nk\n後ろ  ");
  await compose("かな");
  await cdp.send("Input.insertText", { text: "仮名" });
  expect(await recordedBody()).toBe("先頭\r\n\r仮名\r後ろ  ");
  await editor.press("ControlOrMeta+z");
  await expect(editor).toHaveValue("先頭\n\n座席\n後ろ  ");
  expect(await selectedRange()).toEqual([4, 6, "backward"]);

  await compose("x");
  await compose("取消");
  await expect(editor).toHaveValue("先頭\n\n取消\n後ろ  ");
  await compose("");
  await expect(editor).toHaveValue("先頭\n\n座席\n後ろ  ");
  expect(await selectedRange()).toEqual([4, 6, "backward"]);
  expect(await recordedBody()).toBe(prior);
  await editor.press("ControlOrMeta+y");
  expect(await recordedBody()).toBe("先頭\r\n\r仮名\r後ろ  ");
});

test("usage recovery identifies both owning worlds before confirming either kind of record", async ({
  page,
}) => {
  await page.setViewportSize({ width: 500, height: 700 });
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=accounting-owners",
  );
  await page.getByRole("button", { name: "設定", exact: true }).click();
  const recovery = page.getByRole("table", { name: "確認が必要な利用" });
  const world = (name) =>
    recovery.getByRole("row").filter({ hasText: `所有世界${name}` });
  await expect(world("A")).toHaveCount(2);
  await expect(world("B")).toHaveCount(2);
  await expect(world("A").first()).toContainText("共通の接続");
  await expect(world("B").first()).toContainText("共通の接続");
  await world("A").getByRole("button", { name: "利用実績を確認" }).click();
  const dialog = page.getByRole("dialog", { name: "利用実績を確認" });
  await expect(dialog).toContainText("所有世界A");
  await expect(dialog).toContainText("owner-a");
  await dialog.getByLabel("確認済み入力トークン").fill("8");
  await dialog.getByLabel("確認済み出力トークン").fill("5");
  await dialog.getByRole("button", { name: "実績の確認内容を作成" }).click();
  await expect(dialog).toContainText("owner-a");
  await dialog.getByRole("button", { name: "この実績を承認" }).click();
  await expect(dialog).not.toBeVisible();
  const repair = world("A").getByRole("button", { name: "保存済み実績で精算" });
  await expect(repair).toHaveAccessibleDescription(/所有世界A.*owner-a/);
  await repair.click();
  await expect(world("A")).toHaveCount(0);
  await expect(world("B")).toHaveCount(2);
  const calls = await page.evaluate(() => window.accountingOwnerCalls);
  expect(calls.map(({ command }) => command)).toEqual([
    "review_usage",
    "approve_usage",
    "repair_known_usage",
  ]);
  expect(calls[0].args.executionId).toBe("A-Unknown");
  expect(calls[1].args.reviewId).toBe("A-Unknown");
  expect(calls[2].args.executionId).toBe("A-PendingSettlement");
});

test("resident files copy only after explicit registration and keep the source card", async ({
  page,
  context,
  baseURL,
}) => {
  const external = [];
  await context.route("**/*", (route) => {
    const origin = new URL(route.request().url()).origin;
    if (origin === baseURL) return route.continue();
    external.push(origin);
    return route.abort();
  });
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=resident-files");
  await page.getByRole("button", { name: "住人", exact: true }).click();
  const residents = page.locator(".resident-card");
  const original = await residents.count();
  const source = await residents.first().getByRole("heading").textContent();
  const importButton = page.getByRole("button", {
    name: "住人をファイルから取り込む",
  });
  const callNames = () =>
    page.evaluate(() => window.residentFileCalls.map((call) => call.command));
  await page
    .getByRole("button", { name: "ファイルに書き出す" })
    .first()
    .click();
  const exportDialog = page.getByRole("dialog", { name: "ファイルに書き出す" });
  await exportDialog.getByRole("radio", { name: "記憶付き複製" }).check();
  await expect(exportDialog.getByText(/暗号化されません/)).toBeVisible();
  await expect(exportDialog.getByText(/本人の非公開記憶/)).toBeVisible();
  expect(await callNames()).not.toContain("export_resident_file");
  await exportDialog.getByRole("button", { name: "保存先を選ぶ" }).click();
  await expect(exportDialog).not.toBeVisible();
  const exportCalls = await page.evaluate(() =>
    window.residentFileCalls.filter(
      (call) => call.command === "export_resident_file",
    ),
  );
  expect(exportCalls).toHaveLength(1);
  expect(exportCalls[0].args.kind).toBe("copy");
  expect(Object.keys(exportCalls[0].args).sort()).toEqual([
    "kind",
    "residentId",
    "residentRevision",
    "target",
  ]);
  await importButton.click();
  const dialog = page.getByRole("dialog", {
    name: "住人をファイルから取り込む",
  });
  await dialog.getByRole("button", { name: "ファイルを選ぶ" }).click();
  await expect(dialog.getByText(/元の住人はそのまま/)).toBeVisible();
  await expect(
    dialog.getByText(/このファイルは暗号化されていません/),
  ).toBeVisible();
  expect(await callNames()).not.toContain("accept_resident_file");
  await dialog
    .getByRole("button", { name: "住人をファイルから取り込むを閉じる" })
    .click();
  await expect.poll(callNames).toContain("cancel_resident_file_preview");

  await importButton.click();
  await dialog.getByRole("button", { name: "ファイルを選ぶ" }).click();
  await dialog.getByRole("button", { name: "未参加で登録する" }).click();
  await expect(dialog).not.toBeVisible();
  await expect(residents).toHaveCount(original + 1);
  await expect(residents.first().getByRole("heading")).toHaveText(source);
  expect(
    await page.getByRole("button", { name: /受入確認票|退役を確定/ }).count(),
  ).toBe(0);
  await importButton.click();
  await dialog.getByRole("button", { name: "ファイルを選ぶ" }).click();
  await expect(dialog.getByText("このファイルは取込済みです。")).toBeVisible();
  await expect(dialog.getByText(/初回登録先.*初回の世界/)).toBeVisible();
  await expect(dialog.getByText(/追加登録先.*先の世界/)).toBeVisible();
  await dialog
    .getByRole("button", { name: "初回の登録結果を確認する" })
    .click();
  await expect(dialog.getByText(/初回の住人 ID.*new-resident-1/)).toBeVisible();
  await expect(residents).toHaveCount(original + 1);
  await dialog.getByRole("button", { name: "ファイルを選ぶ" }).click();
  await dialog
    .getByRole("button", { name: "別の住人として追加登録する" })
    .click();
  await expect(dialog).not.toBeVisible();
  await expect(residents).toHaveCount(original + 2);
  await expect(residents.first().getByRole("heading")).toHaveText(source);
  const calls = await page.evaluate(() => window.residentFileCalls);
  expect(
    calls.filter((call) => call.command === "accept_resident_file"),
  ).toEqual([
    {
      command: "accept_resident_file",
      args: { previewId: "preview-2", additionalCopy: false },
    },
    {
      command: "accept_resident_file",
      args: { previewId: "preview-3", additionalCopy: false },
    },
    {
      command: "accept_resident_file",
      args: { previewId: "preview-4", additionalCopy: true },
    },
  ]);
  expect(calls.some(({ command }) => /retire|acceptance/.test(command))).toBe(
    false,
  );
  expect(external).toEqual([]);
});

test("observation shows the native retry schedule and stops without another command", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=onboarding-models&journey",
  );
  await page.waitForFunction(() => Boolean(window.onboardingSnapshot));
  const reflect = (update) =>
    page.evaluate((value) => {
      Object.assign(window.onboardingSnapshot, value);
      document.dispatchEvent(new Event("visibilitychange"));
    }, update);
  const timer = page.getByRole("timer");
  const status = page.locator(".simulation-status");
  const requests = () =>
    page.evaluate(() =>
      window.onboardingCalls.filter(
        ({ command }) => command === "simulation_control",
      ),
    );
  for (const [attempt, remainingMs] of [
    [1, 10000],
    [2, 30000],
    [3, 60000],
  ]) {
    await reflect({
      lifecycle: "Running",
      runIntent: true,
      busy: true,
      turnTiming: { kind: "retryWaiting", attempt, maximum: 3, remainingMs },
    });
    await expect(status).toContainText("再試行 " + attempt + " / 3");
    await expect(timer).toContainText(/\d{2}:\d{2}/);
  }
  expect(await requests()).toEqual([]);
  await reflect({
    turnTiming: { kind: "waiting", remainingMs: 12000 },
    busy: false,
  });
  await expect(timer).toContainText("次のターンまで");
  await reflect({
    turnTiming: {
      kind: "retryWaiting",
      attempt: 1,
      maximum: 3,
      remainingMs: 10000,
    },
    busy: true,
  });
  await expect(status).toContainText("再試行 1 / 3");
  await page.evaluate(() => window.onboardingSnapshotGate.hold());
  await page.waitForFunction(() => window.onboardingSnapshotGate.isHeld());
  await page.getByRole("button", { name: "停止", exact: true }).click();
  await page.getByRole("button", { name: "停止を確定する" }).click();
  await expect(timer).toHaveCount(0);
  expect((await requests()).map(({ args }) => args.action)).toEqual(["Stop"]);
  await page.evaluate(() => window.onboardingSnapshotGate.release());
  await expect(status.getByRole("status")).toHaveText("お休み中");
  await expect(timer).toHaveCount(0);
  await reflect({
    lastError: "TurnRetriesExhausted",
    runIntent: false,
    busy: false,
    turnTiming: null,
  });
  await expect(page.locator("#observation-stop-reason")).toContainText(
    "再試行の上限",
  );
  await reflect({ lastError: "TurnRetryEndUnconfirmed" });
  await expect(page.locator("#observation-stop-reason")).toContainText(
    "前の要求の終了",
  );
});

test("world set confirms export and new-world import without changing the current scope", async ({
  page,
  context,
  baseURL,
}) => {
  const external = [];
  await context.route("**/*", (route) => {
    const origin = new URL(route.request().url()).origin;
    if (origin === baseURL) return route.continue();
    external.push(origin);
    return route.abort();
  });
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=world-sets");
  await page.getByRole("button", { name: "箱庭", exact: true }).click();
  const calls = () =>
    page.evaluate(() => window.worldSetCalls.map((call) => call.command));
  await page.getByRole("button", { name: "ワールドセットを書き出す" }).click();
  const output = page.getByRole("dialog", { name: "ワールドセットを書き出す" });
  await output.getByRole("button", { name: "書き出す構成を確認" }).click();
  await expect(
    output.getByText("（初期表示場）", { exact: false }),
  ).toBeVisible();
  expect(await calls()).not.toContain("export_world_set");
  await output.getByRole("button", { name: "保存先を選ぶ" }).click();
  await expect(output).not.toBeVisible();

  const opener = page.getByRole("button", { name: "ワールドセットを取り込む" });
  await opener.click();
  const input = page.getByRole("dialog", { name: "ワールドセットを取り込む" });
  await input.getByRole("button", { name: "ファイルを選ぶ" }).click();
  await expect(input.getByText(/同じ名前の世界があります/)).toBeVisible();
  await input
    .getByRole("button", {
      name: "ワールドセットを取り込むを閉じる",
      exact: true,
    })
    .click();
  await expect.poll(calls).toContain("cancel_world_set_preview");
  expect(await calls()).not.toContain("accept_world_set");

  await opener.click();
  await input.getByRole("button", { name: "ファイルを選ぶ" }).click();
  await input.getByLabel("新しい世界の名前").fill("別の合成世界");
  await input.getByRole("button", { name: "新しい世界として追加する" }).click();
  await expect(input).not.toBeVisible();
  await expect(page.getByRole("combobox", { name: "世界を選択" })).toHaveValue(
    "11111111-1111-4111-8111-111111111111",
  );
  expect(await calls()).not.toContain("select_observation_scope");

  await opener.click();
  await input.getByRole("button", { name: "ファイルを選ぶ" }).click();
  await expect(input.getByText(/取り込み済みです/)).toBeVisible();
  await expect(
    input.getByRole("button", { name: "別の世界として追加する" }),
  ).toBeVisible();
  await input
    .getByRole("button", {
      name: "ワールドセットを取り込むを閉じる",
      exact: true,
    })
    .click();
  await page.getByRole("button", { name: "「別の合成世界」を開く" }).click();
  await expect(page.getByRole("combobox", { name: "世界を選択" })).toHaveValue(
    "new-world-1",
  );
  expect(
    (await calls()).filter((command) => command === "accept_world_set"),
  ).toHaveLength(1);

  await page.getByRole("button", { name: "住人", exact: true }).click();
  const first = page.locator(".resident-card").filter({
    has: page.getByRole("heading", { name: "架空の住人（1）" }),
  });
  const second = page.locator(".resident-card").filter({
    has: page.getByRole("heading", { name: "架空の住人（2）" }),
  });
  await expect(first).toBeVisible();
  await expect(second).toBeVisible();
  await second.getByRole("button", { name: "設定を見る" }).click();
  const settings = page.getByRole("dialog", { name: "架空の住人（2）の設定" });
  await expect(settings.getByLabel("住人の名前", { exact: true })).toHaveValue(
    "架空の住人",
  );
  await settings.getByRole("button", { name: /を閉じる$/ }).click();
  await second.getByRole("button", { name: "場に招く" }).click();
  await expect(
    second.getByRole("button", { name: "場から退出" }),
  ).toBeVisible();
  await expect(first.getByRole("button", { name: "場に招く" })).toBeVisible();
  const invitations = await page.evaluate(() =>
    window.worldSetCalls.filter((call) => call.command === "apply_change"),
  );
  expect(invitations.map((call) => call.args.value.value.agentId)).toEqual([
    "new-world-1-resident-b",
  ]);

  expect(external).toEqual([]);
});

test("resident definition v1 still supports confirmation, cancellation, and receipt replay", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=resident-definition",
  );
  await page.getByRole("button", { name: "住人", exact: true }).click();
  const exportButton = page
    .getByRole("button", { name: "ファイルに書き出す" })
    .first();
  await exportButton.click();
  const output = page.getByRole("dialog", { name: "ファイルに書き出す" });
  await expect(output.getByRole("radio")).toHaveCount(1);
  await output.getByRole("button", { name: "保存先を選ぶ" }).click();
  await expect(output).not.toBeVisible();
  const opener = page.getByRole("button", {
    name: "住人をファイルから取り込む",
  });
  const input = page.getByRole("dialog", {
    name: "住人をファイルから取り込む",
  });
  await opener.click();
  await input.getByRole("button", { name: "ファイルを選ぶ" }).click();
  await expect(input.getByLabel("SOUL")).toHaveValue("庭で過ごす。");
  await input
    .getByRole("button", { name: "住人をファイルから取り込むを閉じる" })
    .click();
  const calls = () => page.evaluate(() => window.residentFileCalls);
  await expect
    .poll(
      async () =>
        (await calls()).filter(
          (call) => call.command === "cancel_resident_file_preview",
        ).length,
    )
    .toBe(1);
  expect(
    (await calls()).find((call) => call.command === "export_resident_file").args
      .kind,
  ).toBe("definition");
  expect(
    (await calls()).filter((call) => call.command === "accept_resident_file"),
  ).toHaveLength(0);
  await opener.click();
  await input.getByRole("button", { name: "ファイルを選ぶ" }).click();
  await input.getByRole("button", { name: "未参加で登録する" }).click();
  await expect(input).not.toBeVisible();
  await opener.click();
  await input.getByRole("button", { name: "ファイルを選ぶ" }).click();
  await input.getByRole("button", { name: "初回の登録結果を確認する" }).click();
  await expect(input.getByText(/初回の住人 ID/)).toBeVisible();
  const accepted = (await calls()).filter(
    (call) => call.command === "accept_resident_file",
  );
  expect(accepted.map((call) => call.args.additionalCopy)).toEqual([
    false,
    false,
  ]);
});

test("new resident registration copies the app default and keeps explicit choices", async ({
  page,
  context,
  baseURL,
}) => {
  const externalRequests = [];
  await context.route("**/*", (route) => {
    const url = new URL(route.request().url());
    if (url.origin === baseURL) return route.continue();
    externalRequests.push(url.origin);
    return route.abort();
  });
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=default-resident-model",
  );
  const east = "66666666-6666-4666-8666-666666666666";
  const west = "88888888-8888-4888-8888-888888888888";
  const navigate = (name) =>
    page.getByRole("button", { name, exact: true }).click();
  const changeDefault = async (id) => {
    await navigate("設定");
    await navigate("登録時の既定モデルを変更");
    const settings = page.getByRole("dialog", { name: "新規住人の既定モデル" });
    await settings.getByRole("combobox").selectOption(id);
    await settings.getByRole("button", { name: "既定モデルを保存" }).click();
    await expect(settings).toBeHidden();
    await navigate("住人");
  };
  const dialog = page.getByRole("dialog", { name: "新しい住人を登録" });
  const model = dialog.getByLabel("会話に使うモデル");
  const openRegistration = () => navigate("新しい住人を登録");
  const portrait = dialog.locator(".avatar-picker img");
  const pastePortrait = async (color) => {
    await dialog.locator(".avatar-paste").evaluate(async (target, color) => {
      const canvas = document.createElement("canvas");
      canvas.width = 4;
      canvas.height = 2;
      const drawing = canvas.getContext("2d");
      drawing.fillStyle = color;
      drawing.fillRect(0, 0, canvas.width, canvas.height);
      const blob = await new Promise((resolve) => canvas.toBlob(resolve));
      const clipboardData = new DataTransfer();
      clipboardData.items.add(
        new File([blob], "fixture.png", { type: "image/png" }),
      );
      target.dispatchEvent(
        new ClipboardEvent("paste", {
          clipboardData,
          bubbles: true,
          cancelable: true,
        }),
      );
    }, color);
    await expect(portrait).toBeVisible();
    await expect(portrait).toHaveJSProperty("naturalWidth", 128);
    return portrait.getAttribute("src");
  };
  const register = async (name) => {
    await dialog.getByLabel("住人の名前").fill(name);
    await dialog.getByRole("button", { name: "住人を登録確定" }).click();
    await expect(dialog).toBeHidden();
  };

  await changeDefault(east);
  await openRegistration();
  await expect(model).toHaveValue(east);
  const canceledPortrait = await pastePortrait("#bd312d");
  await dialog.getByRole("button", { name: "閉じる" }).click();
  await expect(dialog).toBeHidden();

  let savedPortrait;
  for (const [index, name] of ["既定の住人 一", "既定の住人 二"].entries()) {
    await openRegistration();
    await expect(model).toHaveValue(east);
    await expect(portrait).toHaveCount(0);
    if (index === 0) {
      savedPortrait = await pastePortrait("#275991");
      expect(savedPortrait).not.toBe(canceledPortrait);
      await expect(model).toHaveValue(east);
    }
    await expect(model.locator("option:checked")).toHaveText(
      "東 · selected-fixture-model（登録時の既定）",
    );
    await expect(
      dialog.getByRole("checkbox", { name: /持続力/ }),
    ).not.toBeChecked();
    await expect(
      dialog.getByRole("checkbox", { name: /記憶特性/ }),
    ).not.toBeChecked();
    await register(name);
  }
  await changeDefault(west);
  await openRegistration();
  await expect(model).toHaveValue(west);
  await model.selectOption("");
  await register("モデル未選択の住人");
  const resident = page.locator("article").filter({
    has: page.getByRole("heading", { name: "既定の住人 一", exact: true }),
  });
  await resident.getByRole("button", { name: "設定を見る" }).click();
  const edit = page.getByRole("dialog", { name: "既定の住人 一の設定" });
  await expect(edit.getByLabel("会話に使うモデル")).toHaveValue(east);
  await edit.getByRole("button", { name: "閉じる" }).click();

  await openRegistration();
  await expect(model).toHaveValue(west);
  await dialog.getByLabel("住人の設定（SOUL）").fill("保持するSOUL");
  await page.evaluate((id) => window.residentDefaultFixture.retire(id), west);
  await expect(dialog.getByRole("alert")).toContainText(
    "選んだモデルは利用できなくなりました",
  );
  await expect(
    dialog.getByRole("button", { name: "住人を登録確定" }),
  ).toBeDisabled();
  await expect(dialog.getByLabel("住人の設定（SOUL）")).toHaveValue(
    "保持するSOUL",
  );
  await model.selectOption(east);
  await register("選び直した住人");
  await openRegistration();
  await expect(model).toHaveValue("");

  const changes = await page.evaluate(() =>
    window.residentDefaultFixture.calls.filter(
      ({ command }) => command !== "snapshot",
    ),
  );
  expect(changes.map(({ command }) => command)).toEqual([
    "save_default_resident_model",
    "register_resident",
    "register_resident",
    "save_default_resident_model",
    "register_resident",
    "register_resident",
  ]);
  expect(
    changes
      .filter(({ command }) => command === "register_resident")
      .map(({ args }) => [
        args.value.modelProfileId,
        args.assessWhenReady,
        args.assessMemoryTraits,
      ]),
  ).toEqual([
    [east, false, false],
    [east, false, false],
    [null, false, false],
    [east, false, false],
  ]);
  expect(
    changes
      .filter(({ command }) => command === "register_resident")
      .map(({ args }) => args.value.iconDataUrl),
  ).toEqual([savedPortrait, null, null, null]);
  expect(externalRequests).toEqual([]);
});
