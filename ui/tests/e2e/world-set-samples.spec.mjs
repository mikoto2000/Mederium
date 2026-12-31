import { expect, test } from "@playwright/test";

const title = "サンプルワールドを選ぶ";
const sample = (dialog, name) =>
  dialog.getByRole("button", { name: `「${name}」の内容を確認` });
const called = (page) => page.evaluate(() => window.worldSetCalls);
const settings = (page) =>
  page.getByRole("button", { name: "設定", exact: true });
const transfer = (page) =>
  page
    .getByRole("navigation", { name: "設定の目次" })
    .getByRole("button", { name: "インポート・エクスポート" });

test("first preparation adds a local sample and waits for explicit selection", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=world-sets&sampleStart=empty",
  );
  const preparation = page.getByRole("region", { name: "観察をはじめる準備" });
  await preparation.getByRole("button", { name: title }).click();
  const dialog = page.getByRole("dialog", { name: title });
  await expect(dialog).toBeHidden();
  expect(await called(page)).toEqual([]);
  await page.getByRole("button", { name: title, exact: true }).click();
  await expect(dialog.getByText("窓辺の談話室")).toBeVisible();
  await expect(dialog.getByText("霧の石段")).toBeVisible();
  await expect(dialog.getByText("住人 スズ、ナギ")).toBeVisible();
  expect(await called(page)).toEqual([]);

  await sample(dialog, "雨窓の休憩室").click();
  await expect(
    dialog.getByText(/スズ.*持続力未評価.*モデル未設定/),
  ).toBeVisible();
  await dialog
    .getByRole("button", { name: "新しい世界として追加する" })
    .click();
  const open = dialog.getByRole("button", { name: "「雨窓の休憩室」を開く" });
  await expect(open).toBeVisible();
  expect((await called(page)).map(({ command }) => command)).toEqual([
    "preview_world_set_import",
    "accept_world_set",
  ]);
  expect((await called(page))[0].args).toMatchObject({
    scope: null,
    sampleId: "rain-window",
  });

  await open.click();
  await expect(
    preparation.getByText("雨窓の休憩室 / 窓辺の談話室を登録済み"),
  ).toBeVisible();
  await expect(
    preparation.getByText("接続先とモデルは未登録です。"),
  ).toBeVisible();
  expect(
    (await called(page))
      .map(({ command }) => command)
      .filter((command) => command !== "cancel_world_set_preview"),
  ).toEqual([
    "preview_world_set_import",
    "accept_world_set",
    "select_observation_scope",
  ]);
});

test("settings cancels and previews a second sample without changing the current world", async ({
  page,
}) => {
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=world-sets");
  await page.getByRole("button", { name: "箱庭", exact: true }).click();
  const entry = page.getByRole("button", { name: title, exact: true });
  await expect(entry).toHaveCount(0);
  await settings(page).click();
  await transfer(page).click();
  await entry.click();
  const dialog = page.getByRole("dialog", { name: title });
  await sample(dialog, "雨窓の休憩室").click();
  await dialog.getByRole("button", { name: "サンプル一覧へ戻る" }).click();
  await expect
    .poll(async () => (await called(page)).map(({ command }) => command))
    .toContain("cancel_world_set_preview");

  await sample(dialog, "灯籠坂の見回り").click();
  await expect(dialog.getByText("灯籠小屋")).toBeVisible();
  await expect(dialog.getByText(/トワ.*持続力未評価/)).toBeVisible();
  await dialog
    .getByRole("button", { name: "新しい世界として追加する" })
    .click();
  await expect(dialog).toBeHidden();
  const world = page.getByRole("combobox", { name: "対象の世界" });
  await expect(world).toHaveValue("11111111-1111-4111-8111-111111111111");

  await entry.click();
  await sample(dialog, "灯籠坂の見回り").click();
  await expect(dialog.getByText(/取り込み済みです/)).toBeVisible();
  await expect(
    dialog.getByRole("button", { name: "別の世界として追加する" }),
  ).toBeVisible();
  await dialog
    .getByRole("button", { name: "取り込み済みの世界を開く" })
    .click();
  await expect(world).toHaveValue("new-world-1");
  const commands = (await called(page)).map(({ command }) => command);
  expect(commands.filter((name) => name === "accept_world_set")).toHaveLength(
    1,
  );
  expect(
    commands.filter((name) => name === "select_observation_scope"),
  ).toHaveLength(1);
  expect(
    commands.every((name) =>
      [
        "preview_world_set_import",
        "cancel_world_set_preview",
        "accept_world_set",
        "select_observation_scope",
      ].includes(name),
    ),
  ).toBe(true);
});

test("an imported resident completes setup and starts only after explicit confirmation", async ({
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
    "/ui/tests/fixtures/resource-ui.html?scene=world-sets&sampleStart=empty&samplePreparation",
  );
  const button = (area, name) =>
    area.getByRole("button", { name, exact: true });
  const guide = page.getByRole("region", { name: "観察をはじめる準備" });
  const modal = (name) => page.getByRole("dialog", { name, exact: true });
  const writes = async () =>
    (await called(page)).filter(
      ({ command }) =>
        !["cancel_world_set_preview", "world_usage_chart"].includes(command),
    );
  const commands = async () => (await writes()).map(({ command }) => command);
  const added = [
    "preview_world_set_import",
    "accept_world_set",
    "select_observation_scope",
  ];

  await button(guide, title).click();
  await button(page, title).click();
  await sample(modal(title), "雨窓の休憩室").click();
  await button(modal(title), "新しい世界として追加する").click();
  await button(modal(title), "「雨窓の休憩室」を開く").click();
  await expect(
    guide.getByText("雨窓の休憩室 / 窓辺の談話室を登録済み"),
  ).toBeVisible();
  expect(await commands()).toEqual(added);
  const [{ args: addedScope }] = (await writes()).filter(
    ({ command }) => command === "select_observation_scope",
  );
  const { worldId, placeId } = addedScope.destination;

  await button(guide, "使うモデルを選ぶ").first().click();
  const residentSettings = modal("スズの設定");
  const assignment = residentSettings.getByLabel("会話に使うモデル");
  await expect(assignment).toHaveValue("");
  await expect(
    assignment.locator('option[value="sample-test-profile"]'),
  ).toHaveText("サンプル試験接続 · サンプル試験モデル");
  await assignment.selectOption("sample-test-profile");
  expect(await commands()).toEqual(added);
  await button(residentSettings, "住人の設定を保存").click();
  await expect(guide).toBeVisible();
  const modelSaved = [...added, "apply_change"];
  expect(await commands()).toEqual(modelSaved);
  const { args: setModel } = (await writes()).at(-1);
  expect(setModel.value).toMatchObject({
    kind: "Agent",
    value: { worldId, name: "スズ", modelProfileId: "sample-test-profile" },
  });
  const { id: agentId } = setModel.value.value;

  await button(guide, "世界の上限設定").click();
  const budget = modal("世界の上限設定");
  await budget.getByLabel("期間ごとのトークン上限").fill("40000");
  await button(budget, "世界の上限を保存").click();
  await expect(guide.getByText("世界の予算を設定済み。")).toBeVisible();
  const budgetSaved = [...modelSaved, "save_world_tokens"];
  expect(await commands()).toEqual(budgetSaved);
  expect((await writes()).at(-1).args).toMatchObject({
    worldId,
    revision: 0,
    value: { mode: "Capped", limit: "40000" },
  });

  await button(guide, "持続力を評価").click();
  const stamina = modal("スズの持続力を評価");
  await expect(stamina.getByText(/sample-test\.invalid/)).toBeVisible();
  expect(await commands()).toEqual(budgetSaved);
  await button(stamina, "1回だけ評価する").click();
  await button(guide, "記憶特性を評価").click();
  const memory = modal("スズの記憶特性を評価");
  await expect(memory.getByText(/sample-test\.invalid/)).toBeVisible();
  const staminaAssessed = [...budgetSaved, "assess_stamina"];
  expect(await commands()).toEqual(staminaAssessed);
  expect((await writes()).at(-1).args).toMatchObject({ agentId });
  await button(memory, "送信先を確認して評価する").click();

  await button(guide, "場に招く").click();
  const invitation = page.getByRole("dialog").filter({ visible: true });
  const memoryAssessed = [...staminaAssessed, "assess_memory_traits"];
  expect(await commands()).toEqual(memoryAssessed);
  expect((await writes()).at(-1).args).toMatchObject({
    agentId,
    consent: { assessmentRevision: "sample-test-memory-revision" },
  });
  await button(invitation, "招待する").click();
  await expect(
    guide.getByText(/スズ · 参加中.*持続力評価済み.*記憶特性評価済み/),
  ).toBeVisible();
  await expect(guide.getByText(/ナギ · 招待待ち/)).toBeVisible();
  const invited = [...memoryAssessed, "apply_change"];
  expect(await commands()).toEqual(invited);
  expect((await writes()).at(-1).args.value).toMatchObject({
    kind: "Member",
    value: { agentId, present: true },
  });

  await button(guide, "観察画面へ").click();
  await expect(button(page, "観察を始める")).toBeEnabled();
  expect(await commands()).toEqual(invited);
  await button(page, "観察を始める").click();
  await expect(button(page, "一時停止")).toBeVisible();
  expect(await commands()).toEqual([...invited, "simulation_control"]);
  expect((await writes()).at(-1).args).toMatchObject({
    action: "Start",
    operationContext: {
      ...addedScope.operationContext,
      epoch: String(Number(addedScope.operationContext.epoch) + 1),
    },
  });
  expect(await page.evaluate(() => window.samplePreparationStart)).toEqual({
    worldId,
    placeId,
    agentIds: [agentId],
  });
  expect(external).toEqual([]);
});

test("a resident model default applies to manual registration after sample import", async ({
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
    "/ui/tests/fixtures/resource-ui.html?scene=world-sets&sampleDefault",
  );
  const button = (area, name) =>
    area.getByRole("button", { name, exact: true });
  const modal = (name) => page.getByRole("dialog", { name, exact: true });
  const snapshot = () =>
    page.evaluate(() => window.readSampleDefaultSnapshot());
  const defaultProfile = "sample-test-profile";
  const individualProfile = "sample-override-profile";
  const world = page.getByRole("combobox", { name: "対象の世界" });

  await settings(page).click();
  await transfer(page).click();
  const before = await snapshot();
  expect(before.settings.defaultResidentModelProfileId).toBe(defaultProfile);
  expect(before.catalog.agents[0].modelProfileId).toBe(individualProfile);
  await button(page, title).click();
  await sample(modal(title), "雨窓の休憩室").click();
  await button(modal(title), "新しい世界として追加する").click();
  const open = button(page, "「雨窓の休憩室」を開く");
  await expect(open).toBeVisible();
  await expect(world).toHaveValue(before.catalog.world.id);
  const added = await snapshot();
  expect(added.catalog).toEqual(before.catalog);
  expect(added.settings).toEqual(before.settings);
  expect(added.accountingExecutions).toEqual(before.accountingExecutions);
  expect(added.lifecycle).toBe("Stopped");
  expect(added.runIntent).toBe(false);

  await open.click();
  await expect(world).toHaveValue("new-world-1");
  const imported = await snapshot();
  expect(
    imported.catalog.agents.map(({ modelProfileId }) => modelProfileId),
  ).toEqual([null, null]);
  expect(imported.catalog.profiles).toEqual(before.catalog.profiles);
  expect(imported.settings.defaultResidentModelProfileId).toBe(defaultProfile);
  expect(imported.settings.worldTokens).toBeNull();
  expect(imported.lifecycle).toBe("Stopped");
  expect(imported.runIntent).toBe(false);
  await button(page, "住人").click();
  const suzu = page.locator("article").filter({
    has: page.getByRole("heading", { name: "スズ", exact: true }),
  });
  await button(suzu, "設定を見る").click();
  const importedSettings = modal("スズの設定");
  await expect(importedSettings.getByLabel("会話に使うモデル")).toHaveValue("");
  await importedSettings.getByRole("button", { name: "閉じる" }).click();

  const registration = modal("新しい住人を登録");
  for (const [name, profile] of [
    ["既定の手動登録", defaultProfile],
    ["個別の手動登録", individualProfile],
  ]) {
    await button(page, "新しい住人を登録").click();
    const model = registration.getByLabel("会話に使うモデル");
    await expect(model).toHaveValue(defaultProfile);
    for (const evaluation of [/持続力/, /記憶特性/]) {
      await expect(
        registration.getByRole("checkbox", { name: evaluation }),
      ).not.toBeChecked();
    }
    if (profile !== defaultProfile) await model.selectOption(profile);
    await registration.getByLabel("住人の名前").fill(name);
    await button(registration, "住人を登録確定").click();
    await expect(registration).toBeHidden();
  }
  const saved = await snapshot();
  expect(
    saved.catalog.agents.map(({ modelProfileId }) => modelProfileId),
  ).toEqual([null, null, defaultProfile, individualProfile]);
  expect(saved.accountingExecutions).toEqual(before.accountingExecutions);
  expect(saved.settings.worldTokens).toBeNull();
  expect(saved.lifecycle).toBe("Stopped");
  expect(saved.runIntent).toBe(false);

  const calls = (await called(page)).filter(
    ({ command }) => command !== "cancel_world_set_preview",
  );
  expect(calls.map(({ command }) => command)).toEqual([
    "preview_world_set_import",
    "accept_world_set",
    "select_observation_scope",
    "register_resident",
    "register_resident",
  ]);
  expect(
    calls
      .slice(-2)
      .map(({ args }) => [
        args.value.worldId,
        args.value.modelProfileId,
        args.assessWhenReady,
        args.assessMemoryTraits,
      ]),
  ).toEqual([
    ["new-world-1", defaultProfile, false, false],
    ["new-world-1", individualProfile, false, false],
  ]);
  expect(external).toEqual([]);
});
