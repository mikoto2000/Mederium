import { expect, test } from "@playwright/test";

const title = "サンプルワールドを選ぶ";
const sample = (dialog, name) =>
  dialog.getByRole("button", { name: `「${name}」の内容を確認` });
const called = (page) => page.evaluate(() => window.worldSetCalls);

test("first preparation adds a local sample and waits for explicit selection", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=world-sets&sampleStart=empty",
  );
  const preparation = page.getByRole("region", { name: "観察をはじめる準備" });
  await preparation.getByRole("button", { name: title }).click();
  const dialog = page.getByRole("dialog", { name: title });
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

test("garden cancels and previews a second sample without changing the current world", async ({
  page,
}) => {
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=world-sets");
  await page.getByRole("button", { name: "箱庭", exact: true }).click();
  const entry = page.getByRole("button", { name: title, exact: true });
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
  const world = page.getByRole("combobox", { name: "世界を選択" });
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
  await assignment.selectOption({ label: "サンプル試験モデル" });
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
