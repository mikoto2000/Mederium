import { expect, test } from "@playwright/test";

async function openFileTransfer(page) {
  await page.getByRole("button", { name: "設定", exact: true }).click();
  await page
    .getByRole("navigation", { name: "設定の目次" })
    .getByRole("button", { name: "インポート・エクスポート" })
    .click();
}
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
          dialog.getByText("送信回数は最大0回", { exact: false }),
        ).toBeVisible();
        await checkbox.press("Space");
        await expect(checkbox).toBeChecked();
        await expect(
          dialog.getByText("送信回数は最大1回", { exact: false }),
        ).toBeVisible();
        await memory.press("Space");
        await expect(
          dialog.getByText("送信回数は最大2回", { exact: false }),
        ).toBeVisible();
        await checkbox.press("Space");
        await expect(checkbox).not.toBeChecked();
        await expect(memory).toBeChecked();
        await expect(
          dialog.getByText("送信回数は最大1回", { exact: false }),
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

async function acceptPreparationSample(page, guide) {
  const title = "サンプルワールドを選ぶ";
  await guide.getByRole("button", { name: title, exact: true }).click();
  await page.getByRole("button", { name: title, exact: true }).click();
  const dialog = page.getByRole("dialog", { name: title });
  await dialog
    .getByRole("button", { name: "「雨窓の休憩室」の内容を確認" })
    .click();
  await dialog.getByRole("button", { name: "選択内容を確認" }).click();
  await dialog.getByRole("button", { name: "取り込みを確定" }).click();
  const place = dialog.getByRole("button", { name: /「窓辺の談話室」を開く/ });
  await expect(place).toBeVisible();
  expect(
    await page.evaluate(() => ({
      observedWorld: window.onboardingSnapshot.catalog.world,
      calls: window.onboardingCalls.map(({ command }) => command),
    })),
  ).toEqual({
    observedWorld: null,
    calls: [
      "preview_world_set_import",
      "review_world_set_import",
      "accept_world_set",
      "cancel_world_set_preview",
    ],
  });
  await place.click();
}

test("preparation reuses an existing model and offers either world creation path", async ({
  page,
}) => {
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=onboarding-ready");
  const guide = page.getByRole("region", { name: "観察をはじめる準備" });
  await expect(guide).toContainText("既存の接続先 / 登録済みモデル");
  await expect(
    guide.getByRole("button", { name: "サンプルを確認", exact: true }),
  ).toHaveCount(0);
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
  await acceptPreparationSample(page, guide);
  await expect(guide).toContainText("雨窓の休憩室 / 窓辺の談話室を登録済み");
  await expect(guide).toContainText("既存の接続先 / 登録済みモデル");
  await expect(
    guide.getByRole("button", { name: "所属を設定する" }),
  ).toHaveCount(3);
  expect(
    await page.evaluate(() =>
      window.onboardingSnapshot.managedResidents.map(
        ({ worldId, placeId, present, definition }) => [
          worldId,
          placeId,
          present,
          definition.modelProfileId,
        ],
      ),
    ),
  ).toEqual(Array.from({ length: 3 }, () => [null, null, false, null]));
});

test("preparation keeps identically named models and resident assessment distinct", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=onboarding-models",
  );
  await page.getByRole("button", { name: "観察をはじめる準備" }).click();
  const guide = page.getByRole("region", { name: "観察をはじめる準備" });
  await page.evaluate(() => {
    window.onboardingSnapshot.observationPreparation = "Ready";
    document.dispatchEvent(new Event("visibilitychange"));
  });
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
    next.getByRole("button", { name: "サンプルワールドを選ぶ" }),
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
  await acceptPreparationSample(page, next);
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
  ).toEqual([
    "preview_world_set_import",
    "review_world_set_import",
    "accept_world_set",
    "cancel_world_set_preview",
    "select_observation_scope",
  ]);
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
    "preview_world_set_import",
    "review_world_set_import",
    "accept_world_set",
    "cancel_world_set_preview",
    "select_observation_scope",
    "review_connection_probe",
  ]);
  expect(calls.at(-1).args.profileId).toBe("ready-profile");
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
  await expect(world("A")).toHaveCount(1);
  await expect(world("B")).toHaveCount(1);
  await expect(
    recovery.getByRole("button", { name: "利用実績を確認" }),
  ).toHaveCount(0);
  await page
    .getByRole("button", { name: "利用量で未確定の明細を確認" })
    .click();
  await page.getByText("未確定・精算待ちの明細", { exact: true }).click();
  await expect(world("B")).toHaveCount(2);
  await page.getByLabel("明細を表示する世界").selectOption("owner-a");
  await expect(world("B")).toHaveCount(0);
  await expect(world("A")).toHaveCount(2);
  await expect(world("A").first()).toContainText("共通の接続");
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
  await page.getByLabel("明細を表示する世界").selectOption("owner-b");
  await expect(world("B")).toHaveCount(2);
  const calls = await page.evaluate(() => window.accountingOwnerCalls);
  expect(calls.map(({ command }) => command)).toEqual([
    "world_usage_chart",
    "review_usage",
    "approve_usage",
    "repair_known_usage",
  ]);
  expect(calls[1].args.executionId).toBe("A-Unknown");
  expect(calls[2].args.reviewId).toBe("A-Unknown");
  expect(calls[3].args.executionId).toBe("A-PendingSettlement");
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
  await expect(importButton).toHaveCount(0);
  await expect(
    page.getByRole("button", { name: "ファイルに書き出す" }),
  ).toHaveCount(0);
  await openFileTransfer(page);
  const roster = page
    .getByRole("combobox", { name: "書き出す住人" })
    .getByRole("option");
  await page
    .getByRole("combobox", { name: "書き出す住人" })
    .selectOption({ index: 1 });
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
  await expect(roster).toHaveCount(original + 2);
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
  await expect(roster).toHaveCount(original + 2);
  await dialog.getByRole("button", { name: "ファイルを選ぶ" }).click();
  await dialog
    .getByRole("button", { name: "別の住人として追加登録する" })
    .click();
  await expect(dialog).not.toBeVisible();
  await expect(roster).toHaveCount(original + 3);
  await page.getByRole("button", { name: "住人", exact: true }).click();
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

test("world set exports across worlds without moving observation", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=world-sets&memory",
  );
  const button = (parent, name) =>
    parent.getByRole("button", { name, exact: true });
  await button(page, "設定").click();
  await button(
    page.getByRole("navigation", { name: "設定の目次" }),
    "インポート・エクスポート",
  ).click();
  await button(page, "ワールドセットを書き出す").click();
  const dialog = page.getByRole("dialog", { name: "ワールドセットを書き出す" });
  const worlds = dialog
    .getByRole("group", { name: "世界", exact: true })
    .getByRole("checkbox");
  const places = dialog
    .getByRole("group", { name: "場", exact: true })
    .getByRole("checkbox");
  await places.nth(1).check();
  await expect(worlds.nth(1)).toBeChecked();
  await expect(worlds.nth(0)).not.toBeChecked();
  await expect(places.nth(2)).not.toBeChecked();
  await worlds.nth(1).click();
  await expect(
    dialog.getByRole("status").filter({ hasText: /先にこの世界の場/ }),
  ).toBeVisible();
  await expect(worlds.nth(1)).toBeChecked();
  await places.nth(0).check();
  await expect(worlds.nth(0)).toBeChecked();
  await button(dialog, "選択内容を確認").click();
  await button(dialog, "ZIP に保存").click();
  await expect(dialog).toBeHidden();
  const calls = await page.evaluate(() => window.worldSetCalls);
  expect(
    calls.some(({ command }) => command === "select_observation_scope"),
  ).toBe(false);
  expect(
    calls.find(({ command }) => command === "review_world_set_export").args
      .selection,
  ).toEqual({
    definitions: [
      "world-set-a",
      "world-set-b",
      "world-set-place-a",
      "world-set-place-b",
    ],
    memory: [],
  });
});

test("world set imports only the selected unaffiliated resident and their opted-in memory", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=world-sets&memory&sampleStart=empty",
  );
  const button = (parent, name) =>
    parent.getByRole("button", { name, exact: true });
  await button(page, "設定").click();
  await button(
    page.getByRole("navigation", { name: "設定の目次" }),
    "インポート・エクスポート",
  ).click();
  await button(page, "ワールドセットを取り込む").click();
  const dialog = page.getByRole("dialog", { name: "ワールドセットを取り込む" });
  await button(dialog, "ファイルを選ぶ").click();
  const review = button(dialog, "選択内容を確認");
  await expect(review).toBeDisabled();
  const residents = dialog.getByRole("group", { name: "住人", exact: true });
  const resident = residents.getByRole("checkbox", { name: /一覧番号 7/ });
  await resident.check();
  const memory = residents.getByRole("checkbox", { name: /の記憶を含める$/ });
  await expect(memory).not.toBeChecked();
  await memory.check();
  await review.click();
  await expect(dialog.getByText(/平文 ZIP には/)).toBeVisible();
  await expect(dialog.getByText(/一覧番号 7.*本人記憶を含む/)).toBeVisible();
  await expect(dialog.getByRole("listitem")).toHaveCount(1);
  await button(dialog, "取り込みを確定").click();
  await expect(dialog).toBeHidden();
  const area = page.getByRole("region", { name: "受入結果" });
  await expect(area.getByText("住人「架空の住人」")).toBeVisible();
  await expect(area.getByRole("button")).toHaveCount(0);
  const calls = await page.evaluate(() => window.worldSetCalls);
  expect(
    calls.find(({ command }) => command === "review_world_set_import").args
      .selection,
  ).toEqual({
    definitions: ["world-set-resident-b"],
    memory: ["world-set-resident-b"],
  });
  expect(
    calls.some(
      ({ command }) =>
        command === "select_observation_scope" ||
        command === "simulation_control",
    ),
  ).toBe(false);
});

test("world set receipts distinguish identical places and open each accepted destination", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=world-sets&sampleStart=empty",
  );
  const button = (area, name) =>
    area.getByRole("button", { name, exact: typeof name === "string" });
  await openFileTransfer(page);
  const dialog = page.getByRole("dialog", { name: "ワールドセットを取り込む" });
  let expected;
  for (const [index, placeNumber, worldNumber] of [
    [0, 3, 1],
    [1, 5, 2],
  ]) {
    await button(page, "ワールドセットを取り込む").click();
    await button(dialog, "ファイルを選ぶ").click();
    const places = dialog
      .getByRole("group", { name: "場", exact: true })
      .getByRole("checkbox");
    await places.nth(0).check();
    await places.nth(2).check();
    await button(dialog, "選択内容を確認").click();
    await button(dialog, index ? "受入結果を表示" : "取り込みを確定").click();
    const results = page.getByRole("region", { name: "受入結果" });
    const open = results.getByRole("button", {
      name: new RegExp(
        `一覧番号 ${placeNumber}.*合成の庭.*親世界 一覧番号 ${worldNumber}`,
      ),
    });
    await expect(open).toHaveCount(1);
    expected ??= await page.evaluate(() => window.readWorldSetReceipt().items);
    const place = expected.filter(({ kind }) => kind === "place")[index];
    await open.click();
    const calls = await page.evaluate(() => window.worldSetCalls);
    expect(
      calls
        .filter(({ command }) => command === "select_observation_scope")
        .at(-1).args.destination,
    ).toMatchObject({ worldId: place.worldId, placeId: place.id });
  }
});

test("world set replays a deleted resident receipt and recreates only an explicit copy", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=world-sets&sampleStart=empty",
  );
  const button = (parent, name) =>
    parent.getByRole("button", { name, exact: true });
  const receipt = () => page.evaluate(() => window.readWorldSetReceipt());
  const residents = () =>
    page.evaluate(() => window.readWorldSetSnapshot().managedResidents);
  async function reviewImport() {
    await openFileTransfer(page);
    await button(page, "ワールドセットを取り込む").click();
    const dialog = page.getByRole("dialog", {
      name: "ワールドセットを取り込む",
    });
    await button(dialog, "ファイルを選ぶ").click();
    await dialog
      .getByRole("group", { name: "住人", exact: true })
      .getByRole("checkbox", { name: /一覧番号 6/ })
      .check();
    await button(dialog, "選択内容を確認").click();
    return dialog;
  }
  const first = await reviewImport();
  await button(first, "取り込みを確定").click();
  await expect(first).toBeHidden();
  const originalId = (await receipt()).items[0].id;
  await button(
    page.getByRole("navigation", { name: "画面の切り替え" }),
    "住人",
  ).click();
  await button(page, "削除を確認").click();
  const deletion = page.getByRole("dialog", { name: "架空の住人の削除" });
  await expect(deletion.getByText(`住人ID ${originalId}`)).toBeVisible();
  await button(deletion, "この住人を削除").click();
  await expect(deletion).toBeHidden();
  expect(await residents()).toEqual([]);

  const retry = await reviewImport();
  await button(retry, "受入結果を表示").click();
  const result = page.getByRole("region", { name: "受入結果" });
  await expect(result.getByText(/一覧番号 6.*住人（削除済み）/)).toBeVisible();
  expect((await receipt()).items).toMatchObject([
    { id: originalId, deleted: true, name: null },
  ]);
  expect(await residents()).toEqual([]);

  const copy = await reviewImport();
  await button(copy, "追加コピーを確認").click();
  await button(copy, "追加コピーを確定").click();
  await expect(
    result.getByText(/一覧番号 6.*住人「架空の住人」/),
  ).toBeVisible();
  const newId = (await receipt()).items[0].id;
  expect(newId).not.toBe(originalId);
  expect(await residents()).toMatchObject([
    { definition: { id: newId }, worldId: null, placeId: null, present: false },
  ]);
});

test("resident definition v1 still supports confirmation, cancellation, and receipt replay", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=resident-definition",
  );
  await openFileTransfer(page);
  await page
    .getByRole("combobox", { name: "書き出す住人" })
    .selectOption({ index: 1 });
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
