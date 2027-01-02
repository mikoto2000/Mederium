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
  await page
    .getByRole("button", { name: "観察をはじめる準備", exact: true })
    .click();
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
  await page
    .getByRole("button", { name: "観察をはじめる準備", exact: true })
    .click();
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
  await dialog.getByRole("button", { name: "取り込み内容を確認" }).click();
  await dialog.getByRole("button", { name: "取り込みを確定" }).click();
  await expect(
    dialog.getByRole("region", { name: "取り込み結果" }),
  ).toBeVisible();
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
  const click = (parent, name) =>
    parent.getByRole("button", { name, exact: true }).click();
  await click(dialog, "取り込み結果を閉じる");
  await click(page, "箱庭");
  await click(
    page.getByRole("complementary", { name: "世界と場" }),
    "窓辺の談話室",
  );
  await click(page, "この場を観察する");
  await click(page, "観察をはじめる準備");
}

test("preparation reuses an existing model and offers either world creation path", async ({
  page,
}) => {
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=onboarding-ready");
  await page
    .getByRole("button", { name: "観察をはじめる準備", exact: true })
    .click();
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

test("guided manual registration returns to the saved world with no place selected", async ({
  page,
}) => {
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=onboarding-ready");
  const title = "観察をはじめる準備";
  await page.getByRole("button", { name: title, exact: true }).click();
  const guide = page.getByRole("region", { name: title });
  const create = "自分で世界を登録";
  await guide.getByRole("button", { name: create }).click();
  const editor = page.getByRole("dialog", { name: create });
  await editor.getByRole("textbox", { name: "世界の名前" }).fill("準備の世界");
  await editor.getByRole("button", { name: "世界を登録確定" }).press("Enter");
  await expect(guide.getByRole("heading", { level: 2 })).toBeFocused();
  await expect(guide).toContainText("世界を登録済み。場を登録してください。");
  expect(
    await page.evaluate(() => ({
      place: window.onboardingSnapshot.catalog.place,
      writes: window.onboardingCalls.map(({ command }) => command),
    })),
  ).toEqual({ place: null, writes: ["apply_change"] });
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
  await expect(dialog).toContainText("承認後、確認用に固定の挨拶を1回送ります");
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
    const snapshot = window.onboardingSnapshot;
    snapshot.observationPreparation = "Incomplete";
    snapshot.startPreparation = ["AccountingReviewRequired"];
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await expect(guide).toContainText("世界の予算設定は不要です");
  await expect(guide.getByRole("button", { name: "復旧を確認" })).toBeVisible();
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

test("review regression shows a pending participation change waiting for application", async ({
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
  await expect(guide).toContainText("参加の反映待ち", {
    timeout: 2500,
  });
  await expect(
    guide.getByRole("button", { name: /場に招く|場から退出/ }),
  ).toHaveCount(0);
  await page.evaluate(() => {
    const state = window.onboardingSnapshot;
    state.memberships = structuredClone(state.editingMemberships);
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await expect(guide).not.toContainText("参加の反映待ち");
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

test("preparation offers an existing model probe without any registered world", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=onboarding-ready&probe-needs-world",
  );
  await page
    .getByRole("button", { name: "観察をはじめる準備", exact: true })
    .click();
  const guide = page.getByRole("region", { name: "観察をはじめる準備" });
  const next = guide.locator("h3 + div").first();
  const response = next.getByRole("button", { name: "モデルの応答確認へ" });
  await expect(response).toBeVisible();
  await expect(guide).toContainText("世界・場を登録してください。");
  await expect(
    guide.getByRole("button", { name: "サンプルワールドを選ぶ" }),
  ).toBeVisible();
  await expect(
    guide.getByRole("button", { name: "自分で世界を登録" }),
  ).toBeVisible();
  await expect(guide).not.toContainText("世界はまだ登録されていません。");
  await expect(guide).not.toContainText("観察する場が未選択です。");

  const tab = (name) =>
    page.getByRole("navigation").getByRole("button", { name, exact: true });
  await tab("設定").click();
  await expect(
    page.getByRole("button", { name: "モデルの応答を確認" }),
  ).toBeVisible();
  await tab("箱庭").click();
  await expect(
    page.getByRole("button", { name: "箱庭で世界を登録する" }),
  ).toHaveCount(0);
  await page
    .getByRole("button", { name: "観察をはじめる準備", exact: true })
    .click();
  await expect(
    guide.getByRole("button", { name: "モデルの応答確認へ" }),
  ).toBeVisible();
  await guide.getByRole("button", { name: "モデルの応答確認へ" }).click();
  const review = page.getByRole("dialog", {
    name: "モデルの応答を確認 — 既存の接続先 / 登録済みモデル",
  });
  await review.getByLabel("今回だけ許可するトークン上限").fill("4096");
  await review.getByRole("button", { name: "今回の内容と上限を確認" }).click();
  await expect(
    review.getByRole("button", { name: "表示した上限で承認して実行" }),
  ).toBeVisible();
  const state = await page.evaluate(() => ({
    commands: window.onboardingCalls.map(({ command }) => command),
    profileId: window.onboardingCalls.at(-1)?.args.profileId,
    world: window.onboardingSnapshot.catalog.world,
    observationWorlds: window.onboardingSnapshot.observationWorlds,
  }));
  expect(state.commands).toEqual(["review_connection_probe"]);
  expect(state.profileId).toBe("ready-profile");
  expect(state.world).toBeNull();
  expect(state.observationWorlds).toEqual([]);
});

test("confirming model info without a world, then registering a world first, returns to model settings", async ({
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
    "/ui/tests/fixtures/resource-ui.html?scene=onboarding-ready&probe-needs-world",
  );
  await page
    .getByRole("button", { name: "観察をはじめる準備", exact: true })
    .click();
  const guide = page.getByRole("region", { name: "観察をはじめる準備" });
  await expect(
    guide.getByRole("button", { name: "モデルの応答確認へ" }),
  ).toBeVisible();
  await expect(guide).not.toContainText("世界はまだ登録されていません。");

  // 世界未登録のまま、設定からモデル情報を確認できる。
  const tab = (name) =>
    page.getByRole("navigation").getByRole("button", { name, exact: true });
  await tab("設定").click();
  const format = page.getByRole("button", {
    name: "API形式とモデル情報を確認",
    exact: true,
  });
  await expect(format).toBeEnabled();
  await expect(
    page.getByRole("button", { name: "モデルの応答を確認", exact: true }),
  ).toBeVisible();
  await tab("箱庭").click();
  await page
    .getByRole("button", { name: "観察をはじめる準備", exact: true })
    .click();
  await expect(
    guide.getByRole("button", { name: "モデルの応答確認へ" }),
  ).toBeVisible();
  expect(
    await page.evaluate(() => window.onboardingSnapshot.catalog.world),
  ).toBeNull();

  // 世界を先に作成し、場は選ばない。
  const create = "自分で世界を登録";
  await guide.getByRole("button", { name: create }).click();
  const editor = page.getByRole("dialog", { name: create });
  await editor.getByRole("textbox", { name: "世界の名前" }).fill("準備の世界");
  await editor.getByRole("button", { name: "世界を登録確定" }).click();
  await expect(guide).toContainText("世界を登録済み。場を登録してください。");
  await expect(
    guide.getByRole("button", { name: "モデルの応答確認へ" }),
  ).toBeVisible();
  const afterWorld = await page.evaluate(() => ({
    place: window.onboardingSnapshot.catalog.place,
    world: window.onboardingSnapshot.catalog.world?.name,
    worlds: window.onboardingSnapshot.observationWorlds.map(
      ({ name, selectedPlaceId }) => [name, selectedPlaceId],
    ),
    commands: window.onboardingCalls.map(({ command }) => command),
  }));
  expect(afterWorld).toEqual({
    place: null,
    world: "準備の世界",
    worlds: [["準備の世界", null]],
    commands: ["apply_change"],
  });

  // 準備に戻り、観察対象未選択のままモデル設定を継続できる。
  await guide.getByRole("button", { name: "モデルの応答確認へ" }).click();
  const review = page.getByRole("dialog", {
    name: "モデルの応答を確認 — 既存の接続先 / 登録済みモデル",
  });
  await review.getByLabel("今回だけ許可するトークン上限").fill("4096");
  await review.getByRole("button", { name: "今回の内容と上限を確認" }).click();
  await expect(
    review.getByRole("button", { name: "表示した上限で承認して実行" }),
  ).toBeVisible();
  const state = await page.evaluate(() => ({
    commands: window.onboardingCalls.map(({ command }) => command),
    world: window.onboardingSnapshot.catalog.world?.name,
    place: window.onboardingSnapshot.catalog.place,
  }));
  expect(state).toEqual({
    commands: ["apply_change", "review_connection_probe"],
    world: "準備の世界",
    place: null,
  });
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
    "review_usage",
    "approve_usage",
    "repair_known_usage",
  ]);
  const [reviewed, approved, settled] = calls;
  expect(reviewed.args.executionId).toBe("A-Unknown");
  expect(approved.args.reviewId).toBe("A-Unknown");
  expect(settled.args.executionId).toBe("A-PendingSettlement");
});

test("usage recovery shows world-independent connection-check rows separately from worlds", async ({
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
  await page.setViewportSize({ width: 500, height: 700 });
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=accounting-owners",
  );
  await page.getByRole("button", { name: "設定", exact: true }).click();
  await page
    .getByRole("button", { name: "利用量で未確定の明細を確認" })
    .click();
  await page.getByText("未確定・精算待ちの明細", { exact: true }).click();
  const table = page.getByRole("table", { name: "確認が必要な利用" });
  const selector = page.getByLabel("明細を表示する世界");
  await expect(
    selector.getByRole("option", { name: "世界に所属しない確認（接続確認）" }),
  ).toHaveCount(1);
  await expect(
    page.getByText(/接続確認の利用は「世界に所属しない確認（接続確認）」/),
  ).toBeVisible();
  await selector.selectOption("world-independent-connection-test");
  const connection = table.getByRole("row").filter({
    has: page.getByRole("cell", {
      name: "接続確認（世界予算外）",
      exact: true,
    }),
  });
  await expect(connection).toHaveCount(1);
  await expect(connection).toContainText("接続確認の接続");
  await expect(connection).toContainText("精算の確認待ち");
  await expect(connection).toContainText("12");
  await expect(
    table.getByRole("row").filter({ hasText: "所有世界A" }),
  ).toHaveCount(0);
  await selector.selectOption("owner-a");
  await expect(connection).toHaveCount(0);
  await expect(
    table.getByRole("row").filter({ hasText: "所有世界A" }),
  ).toHaveCount(2);
  expect(await page.evaluate(() => window.accountingOwnerCalls)).toEqual([]);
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
  await button(dialog, "取り込む ZIP ファイルを選ぶ").click();
  const review = button(dialog, "取り込み内容を確認");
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
  const area = dialog.getByRole("region", { name: "取り込み結果" });
  await expect(area.getByText("「架空の住人」", { exact: true })).toBeVisible();
  await expect(area.getByRole("heading", { name: "世界 0 件" })).toBeVisible();
  await expect(area.getByRole("heading", { name: "場 0 件" })).toBeVisible();
  await expect(area.getByRole("heading", { name: "住人 1 件" })).toBeVisible();
  await expect(area.getByRole("button")).toHaveCount(0);
  await button(dialog, "取り込み結果を閉じる").click();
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

test("ZIP results distinguish same-name worlds and places without selecting a destination", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=world-sets&sampleStart=empty",
  );
  const button = (area, name) =>
    area.getByRole("button", { name, exact: typeof name === "string" });
  await openFileTransfer(page);
  const dialog = page.getByRole("dialog", { name: "ワールドセットを取り込む" });
  let expectedReceipt;
  for (const previous of [false, true]) {
    await button(page, "ワールドセットを取り込む").click();
    await button(dialog, "取り込む ZIP ファイルを選ぶ").click();
    const places = dialog
      .getByRole("group", { name: "場", exact: true })
      .getByRole("checkbox");
    await places.nth(0).check();
    await places.nth(2).check();
    await button(dialog, "取り込み内容を確認").click();
    await button(
      dialog,
      previous ? "前回の取り込み結果を見る" : "取り込みを確定",
    ).click();
    const results = dialog.getByRole("region", { name: "取り込み結果" });
    await expect(
      results.getByRole("heading", { name: "世界 2 件" }),
    ).toBeVisible();
    await expect(
      results.getByRole("heading", { name: "場 2 件" }),
    ).toBeVisible();
    await expect(
      results.getByRole("heading", { name: "住人 0 件" }),
    ).toBeVisible();
    for (const [placeNumber, worldNumber] of [
      [3, 1],
      [5, 2],
    ]) {
      await expect(
        results.getByRole("listitem").filter({
          hasText: new RegExp(
            `一覧番号 ${placeNumber}.*合成の庭.*一覧番号 ${worldNumber}`,
          ),
        }),
      ).toHaveCount(1);
    }
    await expect(results.getByRole("button")).toHaveCount(0);
    const receipt = await page.evaluate(() => window.readWorldSetReceipt());
    expectedReceipt ??= receipt;
    expect(receipt).toEqual(expectedReceipt);
    await button(dialog, "取り込み結果を閉じる").click();
    expect(
      await page.evaluate(() => window.readWorldSetSnapshot().catalog.world),
    ).toBeNull();
  }
  const commands = await page.evaluate(() =>
    window.worldSetCalls
      .map(({ command }) => command)
      .filter((command) => command !== "cancel_world_set_preview"),
  );
  expect(commands).toEqual(
    Array(2)
      .fill([
        "preview_world_set_import",
        "review_world_set_import",
        "accept_world_set",
      ])
      .flat(),
  );
});

for (const kinds of [
  { world: "世界" },
  { world: "世界", place: "場", resident: "住人" },
]) {
  test(`world set distinguishes a live name from a deleted status in ${Object.values(kinds).join("・")} results`, async ({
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
      "/ui/tests/fixtures/resource-ui.html?scene=world-sets&sampleStart=empty&receiptNameCollision",
    );
    await openFileTransfer(page);
    const button = (parent, name) =>
      parent.getByRole("button", { name, exact: true });
    const dialog = page.getByRole("dialog", {
      name: "ワールドセットを取り込む",
    });
    const result = dialog.getByRole("region", { name: "取り込み結果" });
    async function review() {
      await button(page, "ワールドセットを取り込む").click();
      await button(dialog, "取り込む ZIP ファイルを選ぶ").click();
      for (const name of Object.values(kinds)) {
        const choices = dialog
          .getByRole("group", { name, exact: true })
          .getByRole("checkbox");
        await choices.nth(0).check();
        await choices.nth(1).check();
      }
      await button(dialog, "取り込み内容を確認").click();
    }

    await review();
    await button(dialog, "取り込みを確定").click();
    await button(dialog, "取り込み結果を閉じる").click();
    const original = await page.evaluate(() =>
      window.markWorldSetReceiptItemsDeleted(),
    );
    for (const kind of Object.keys(kinds)) {
      expect(original.items.filter((item) => item.kind === kind)).toMatchObject(
        [
          { deleted: false, name: "削除済み" },
          { deleted: true, name: null },
        ],
      );
    }

    await review();
    await button(dialog, "前回の取り込み結果を見る").click();
    for (const [kind, name] of Object.entries(kinds)) {
      const group = result
        .getByRole("heading", { name: `${name} 2 件` })
        .locator("..");
      const rows = group.getByRole("listitem");
      const parent = kind === "place" ? "（「削除済み」）" : "";
      const liveLabel = `「削除済み」${parent}`;
      const deletedLabel = `削除済みの${name}${parent}`;
      await expect(group.getByText("うち削除済み 1 件")).toBeVisible();
      await expect(rows).toHaveText([liveLabel, deletedLabel]);
      expect(await rows.nth(0).ariaSnapshot()).toContain(
        `listitem: ${liveLabel}`,
      );
      expect(await rows.nth(1).ariaSnapshot()).toContain(
        `listitem: ${deletedLabel}`,
      );
    }
    await expect(result.getByText(/合成の削除対象/)).toHaveCount(0);
    expect(await page.evaluate(() => window.readWorldSetReceipt())).toEqual(
      original,
    );
  });
}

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
    await button(dialog, "取り込む ZIP ファイルを選ぶ").click();
    await dialog
      .getByRole("group", { name: "住人", exact: true })
      .getByRole("checkbox", { name: /一覧番号 6/ })
      .check();
    await button(dialog, "取り込み内容を確認").click();
    return dialog;
  }
  const first = await reviewImport();
  await button(first, "取り込みを確定").click();
  await button(first, "取り込み結果を閉じる").click();
  const originalId = (await receipt()).items[0].id;
  await button(
    page.getByRole("navigation", { name: "画面の切り替え" }),
    "住人",
  ).click();
  await button(page, "削除").click();
  const deletion = page.getByRole("dialog", { name: "架空の住人の削除" });
  await expect(deletion.getByText(`住人ID ${originalId}`)).toBeVisible();
  await button(deletion, "この住人を削除").click();
  await expect(deletion).toBeHidden();
  expect(await residents()).toEqual([]);

  const retry = await reviewImport();
  await button(retry, "前回の取り込み結果を見る").click();
  const result = retry.getByRole("region", { name: "取り込み結果" });
  await expect(result.getByText("うち削除済み 1 件")).toBeVisible();
  await expect(
    result.getByText("削除済みの住人", { exact: true }),
  ).toBeVisible();
  await expect(result.getByText(/架空の住人/)).toHaveCount(0);
  expect((await receipt()).items).toMatchObject([
    { id: originalId, deleted: true, name: null },
  ]);
  expect(await residents()).toEqual([]);
  await button(retry, "取り込み結果を閉じる").click();

  const copy = await reviewImport();
  await button(copy, "もう一組取り込む").click();
  await expect(copy.getByText(/選んだ住人を別の一組/)).toBeVisible();
  await button(copy, "取り込みを確定").click();
  await expect(
    result.getByText("「架空の住人」", { exact: true }),
  ).toBeVisible();
  const newId = (await receipt()).items[0].id;
  expect(newId).not.toBe(originalId);
  expect(await residents()).toMatchObject([
    { definition: { id: newId }, worldId: null, placeId: null, present: false },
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
    await navigate("既定のモデルを変更");
    const settings = page.getByRole("dialog", {
      name: "既定のモデルを変更",
    });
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
  await expect(model).toHaveValue("");
  await expect(model.locator("option:checked")).toHaveText(
    "既定のモデルを使う",
  );
  const canceledPortrait = await pastePortrait("#bd312d");
  await dialog.getByRole("button", { name: "閉じる" }).click();
  await expect(dialog).toBeHidden();

  let savedPortrait;
  for (const [index, name] of ["既定の住人 一", "既定の住人 二"].entries()) {
    await openRegistration();
    await expect(model).toHaveValue("");
    await expect(portrait).toHaveCount(0);
    if (index === 0) {
      savedPortrait = await pastePortrait("#275991");
      expect(savedPortrait).not.toBe(canceledPortrait);
      await expect(model).toHaveValue("");
    }
    await expect(model.locator("option:checked")).toHaveText(
      "既定のモデルを使う",
    );
    await expect(
      dialog.getByRole("checkbox", { name: /持続力/ }),
    ).not.toBeChecked();
    await expect(
      dialog.getByRole("checkbox", { name: /記憶特性/ }),
    ).not.toBeChecked();
    await register(name);
  }
  const resident = page.locator("article").filter({
    has: page.getByRole("heading", { name: "既定の住人 一", exact: true }),
  });
  await expect(
    resident
      .getByText("既定のモデルを使う：東 · selected-fixture-model", {
        exact: true,
      })
      .filter({ visible: true })
      .first(),
  ).toBeVisible();
  await changeDefault(west);
  await openRegistration();
  await expect(model).toHaveValue("");
  await model.selectOption(east);
  await register("個別指定の住人");
  const explicit = page.locator("article").filter({
    has: page.getByRole("heading", { name: "個別指定の住人", exact: true }),
  });
  await expect(
    explicit
      .getByText("個別設定済み：東 · selected-fixture-model", {
        exact: true,
      })
      .filter({ visible: true })
      .first(),
  ).toBeVisible();
  await resident.getByRole("button", { name: "設定を見る" }).click();
  const edit = page.getByRole("dialog", { name: "既定の住人 一の設定" });
  await expect(edit.getByLabel("会話に使うモデル")).toHaveValue("");
  await expect(
    edit.getByText(
      "既定のモデルの送信先: 西 · https://west.example.invalid/v1 / モデル: selected-fixture-model（既定のモデルを使う）",
      { exact: true },
    ),
  ).toBeVisible();
  await edit.getByRole("button", { name: "閉じる" }).click();

  await openRegistration();
  await model.selectOption(west);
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
  await model.selectOption("");
  await register("既定に戻した住人");
  await openRegistration();
  await expect(model).toHaveValue("");
  await expect(model.locator("option:checked")).toHaveText(
    "既定のモデルを使う（未設定）",
  );
  await dialog.getByRole("button", { name: "閉じる" }).click();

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
    [null, false, false],
    [null, false, false],
    [east, false, false],
    [null, false, false],
  ]);
  expect(
    changes
      .filter(({ command }) => command === "register_resident")
      .map(({ args }) => args.value.iconDataUrl),
  ).toEqual([savedPortrait, null, null, null]);
  expect(externalRequests).toEqual([]);
});
