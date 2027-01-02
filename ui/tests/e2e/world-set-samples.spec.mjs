import { expect, test } from "@playwright/test";

const title = "サンプルワールドを選ぶ";
const fixture = "/ui/tests/fixtures/resource-ui.html?scene=world-sets";
const button = (parent, name) =>
  parent.getByRole("button", { name, exact: true });
const calls = (page) => page.evaluate(() => window.worldSetCalls);
const transfer = (page) =>
  button(
    page.getByRole("navigation", { name: "設定の目次" }),
    "インポート・エクスポート",
  );

async function openSettings(page) {
  await button(page, "設定").click();
  await transfer(page).click();
}

async function confirmSample(dialog, name) {
  await button(dialog, `「${name}」の内容を確認`).click();
  await button(dialog, "取り込み内容を確認").click();
  await button(dialog, "取り込みを確定").click();
}

test("first preparation returns from read-only sample results without selecting a place", async ({
  page,
  context,
  baseURL,
}) => {
  const external = [];
  const preparationKeyWarnings = [];
  page.on("console", (message) => {
    const text = message.text();
    if (
      text.includes('unique "key" prop') &&
      text.includes("ResourcePreparation")
    ) {
      preparationKeyWarnings.push(text);
    }
  });
  await context.route("**/*", (route) => {
    const { origin } = new URL(route.request().url());
    if (origin === baseURL) return route.continue();
    external.push(origin);
    return route.abort();
  });
  await page.setViewportSize({ width: 500, height: 832 });
  await page.goto(fixture + "&sampleStart=empty");
  const nav = page.getByRole("navigation", { name: "画面の切り替え" });
  const navigationBox = await nav.boundingBox();
  await expect(page.locator(".layout > header")).toHaveCount(0);
  await expect(nav.locator("select")).toHaveCount(0);
  await button(page, "観察をはじめる準備").click();
  const preparation = page.getByRole("region", { name: "観察をはじめる準備" });
  await button(preparation, title).click();
  const dialog = page.getByRole("dialog", { name: title });
  await button(page, title).click();
  await button(dialog, "「雨窓の休憩室」の内容を確認").click();
  const definitions = dialog.getByRole("checkbox");
  await expect(definitions).toHaveCount(6);
  for (const check of await definitions.all())
    await expect(check).toBeChecked();
  await button(dialog, "取り込み内容を確認").click();
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "preview_world_set_import",
    "review_world_set_import",
  ]);
  await button(dialog, "取り込みを確定").click();
  const result = dialog.getByRole("region", { name: "取り込み結果" });
  await expect(result.getByRole("button")).toHaveCount(0);
  const importedNotice = page.getByText("ワールドセットを取り込みました。", {
    exact: true,
  });
  await expect(
    dialog
      .getByRole("status")
      .filter({ hasText: "ワールドセットを取り込みました。" }),
  ).toBeVisible();
  await expect(
    result.getByText("「窓辺の談話室」（「雨窓の休憩室」）"),
  ).toBeVisible();
  await expect(
    result.getByRole("heading", { name: "世界 1 件" }),
  ).toBeVisible();
  await expect(result.getByRole("heading", { name: "場 2 件" })).toBeVisible();
  await expect(
    result.getByRole("heading", { name: "住人 3 件" }),
  ).toBeVisible();
  await button(dialog, "取り込み結果を閉じる").press("Enter");
  await expect(
    preparation.getByRole("heading", { name: "観察をはじめる準備" }),
  ).toBeFocused();
  await expect(
    page.getByText(/箱庭で場を選び、「この場を観察する」/),
  ).toBeVisible();
  await expect(button(preparation, "箱庭を開く")).toBeVisible();
  expect((await inspect(page)).catalog).toMatchObject({
    world: null,
    place: null,
  });
  await expect(importedNotice).toHaveCount(0);
  await expect(button(nav, "観察")).toBeDisabled();
  await button(nav, "住人").click();
  await expect(page.locator(".resident-cards h3")).toHaveCount(3);
  await expect(importedNotice).toHaveCount(0);
  expect(await nav.boundingBox()).toEqual(navigationBox);

  await button(nav, "利用量").click();
  await expect(page.getByLabel("利用記録を探す世界")).toHaveValue(
    (await inspect(page)).observationWorlds[0].id,
  );
  await expect(button(nav, "観察")).toBeDisabled();
  expect(await nav.boundingBox()).toEqual(navigationBox);
  expect((await inspect(page)).catalog).toMatchObject({
    world: null,
    place: null,
  });
  expect(external).toEqual([]);
  expect(preparationKeyWarnings).toEqual([]);
  expect(
    (await calls(page))
      .map(({ command }) => command)
      .filter((name) => name !== "cancel_world_set_preview"),
  ).toEqual([
    "preview_world_set_import",
    "review_world_set_import",
    "accept_world_set",
  ]);
});

test("closing a guided sample result returns without selecting an observation target", async ({
  page,
}) => {
  await page.goto(fixture + "&sampleStart=empty");
  const label = "観察をはじめる準備";
  await button(page, label).click();
  const guide = page.getByRole("region", { name: label });
  await button(guide, title).click();
  await button(page, title).click();
  const dialog = page.getByRole("dialog", { name: title });
  await confirmSample(dialog, "雨窓の休憩室");
  await expect(
    dialog.getByRole("region", { name: "取り込み結果" }),
  ).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(guide.getByRole("heading", { level: 2 })).toBeFocused();
  await expect(guide).toContainText("箱庭で観察する場を確認してください");
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "preview_world_set_import",
    "review_world_set_import",
    "accept_world_set",
    "cancel_world_set_preview",
  ]);

  await openSettings(page);
  await button(page, title).click();
  await page.keyboard.press("Escape");
  await expect(transfer(page)).toHaveAttribute("aria-current", "location");
  await expect(button(page, "準備に戻る")).toHaveCount(0);
  await expect(guide).toHaveCount(0);
});

test("returning to a sample after cancellation and replay keeps the current observation", async ({
  page,
}) => {
  await page.goto(fixture);
  await openSettings(page);
  const before = await inspect(page);
  const dialog = page.getByRole("dialog", { name: title });
  const result = dialog.getByRole("region", { name: "取り込み結果" });
  const close = button(dialog, "取り込み結果を閉じる");
  const commands = async (name) =>
    (await calls(page)).filter(({ command }) => command === name);
  await button(page, title).click();
  await button(dialog, "「雨窓の休憩室」の内容を確認").click();
  await button(dialog, "サンプル一覧へ戻る").click();
  await confirmSample(dialog, "灯籠坂の見回り");
  await expect(result.getByText("今回取り込んだ内容です。")).toBeVisible();
  await expect(dialog.getByRole("status")).toHaveText(
    "ワールドセットを取り込みました。",
  );
  await close.press("Escape");
  await expect(dialog).toBeHidden();
  await expect(
    page
      .getByRole("status")
      .filter({ hasText: "ワールドセットを取り込みました。" }),
  ).toHaveCount(0);
  await expect(button(page, title)).toBeFocused();
  const first = await inspect(page);
  expect(first.catalog).toEqual(before.catalog);

  async function reviewAgain() {
    await button(page, title).click();
    await button(dialog, "「灯籠坂の見回り」の内容を確認").click();
    await button(dialog, "取り込み内容を確認").click();
  }
  await reviewAgain();
  await expect(
    dialog.getByText("この内容は以前に取り込み済みです。"),
  ).toBeVisible();
  await expect(dialog.getByText(/世界・場・住人は増えません/)).toBeVisible();
  const previous = button(dialog, "前回の取り込み結果を見る");
  await expect(previous).toHaveClass("primary");
  await previous.click();
  await expect(result.getByText(/前回取り込んだ内容です/)).toBeVisible();
  await expect(result.getByText(/世界未所属・場未配置・未参加/)).toHaveCount(0);
  await expect(dialog.getByRole("status")).toHaveText(
    "前回の取り込み結果を表示しました。",
  );
  await close.click();
  await expect(
    page
      .getByRole("status")
      .filter({ hasText: "前回の取り込み結果を表示しました。" }),
  ).toHaveCount(0);
  expect(await inspect(page)).toEqual(first);

  await reviewAgain();
  const copy = button(dialog, "もう一組取り込む");
  await expect(copy).not.toHaveClass("primary");
  await copy.click();
  const copyHeading = dialog.getByRole("heading", {
    name: "もう一組取り込む内容の確認",
  });
  await expect(copyHeading).toBeVisible();
  await expect(
    dialog.getByText(/世界・場・住人を別の一組として新しく取り込みます/),
  ).toBeVisible();
  expect(await inspect(page)).toEqual(first);
  expect(await commands("accept_world_set")).toHaveLength(2);
  await button(dialog, "選び直す").click();
  await button(dialog, "取り込み内容を確認").click();
  await expect(previous).toBeVisible();
  await copy.click();
  await expect(copyHeading).toBeVisible();
  await button(dialog, "サンプルワールドの選択を閉じる").click();
  expect(await inspect(page)).toEqual(first);
  expect(await commands("accept_world_set")).toHaveLength(2);

  await reviewAgain();
  await copy.click();
  await expect(copyHeading).toBeVisible();
  await button(dialog, "取り込みを確定").evaluate((element) => {
    element.click();
    element.click();
  });
  await expect(result.getByText("今回取り込んだ内容です。")).toBeVisible();
  await close.click();
  const after = await inspect(page);
  expect(after.catalog).toEqual(before.catalog);
  expect(after.observationWorlds).toHaveLength(
    first.observationWorlds.length + 1,
  );
  expect(new Set(after.observationWorlds.map(({ id }) => id)).size).toBe(
    after.observationWorlds.length,
  );
  expect(await commands("accept_world_set")).toHaveLength(3);
  expect(
    [...new Set((await calls(page)).map(({ command }) => command))].sort(),
  ).toEqual([
    "accept_world_set",
    "cancel_world_set_preview",
    "preview_world_set_import",
    "review_world_set_import",
  ]);
});
test("previous bundled sample results show the older receipt instead of the current sample contents", async ({
  page,
}) => {
  await page.goto(fixture + "&legacySampleReceipt");
  await openSettings(page);
  const before = await inspect(page);
  const dialog = page.getByRole("dialog", { name: title });
  await button(page, title).click();
  await button(dialog, "「雨窓の休憩室」の内容を確認").click();
  await button(dialog, "取り込み内容を確認").click();
  await button(dialog, "前回の取り込み結果を見る").click();
  const result = dialog.getByRole("region", { name: "取り込み結果" });
  await expect(
    result.getByRole("heading", { name: "世界 1 件" }),
  ).toBeVisible();
  await expect(result.getByRole("heading", { name: "場 1 件" })).toBeVisible();
  await expect(
    result.getByRole("heading", { name: "住人 0 件" }),
  ).toBeVisible();
  await expect(
    result.getByText(
      `「${before.catalog.place.name}」（「${before.catalog.world.name}」）`,
      { exact: true },
    ),
  ).toBeVisible();
  await expect(result.getByText(/雨窓の休憩室/)).toHaveCount(0);
  await button(dialog, "取り込み結果を閉じる").click();
  expect(await inspect(page)).toEqual(before);
});

function inspect(page) {
  return page.evaluate(() => window.readWorldSetSnapshot());
}

function localOnly(context, baseURL) {
  const external = [];
  return context
    .route("**/*", (route) => {
      const { origin } = new URL(route.request().url());
      if (origin === baseURL) return route.continue();
      external.push(origin);
      return route.abort();
    })
    .then(() => external);
}

test("v3 sample residents reach explicit observation after separate membership and assessment approvals", async ({
  page,
  context,
  baseURL,
}) => {
  const external = await localOnly(context, baseURL);
  await page.goto(fixture + "&sampleStart=empty&samplePreparation");
  await button(page, "観察をはじめる準備").click();
  const guide = page.getByRole("region", { name: "観察をはじめる準備" });
  const modal = (name) => page.getByRole("dialog", { name, exact: true });
  const types = async () =>
    (await calls(page))
      .map(({ command }) => command)
      .filter(
        (name) =>
          !["cancel_world_set_preview", "world_usage_chart"].includes(name),
      );

  await button(guide, title).click();
  await button(page, title).click();
  await confirmSample(modal(title), "雨窓の休憩室");
  await button(modal(title), "取り込み結果を閉じる").click();
  await expect(guide).toBeVisible();
  await button(page, "箱庭").click();
  const tree = page.getByRole("complementary", { name: "世界と場" });
  await button(tree, "窓辺の談話室").click();
  await button(page, "この場を観察する").click();
  await button(page, "観察をはじめる準備").click();
  await expect(
    guide.getByText("雨窓の休憩室 / 窓辺の談話室を登録済み"),
  ).toBeVisible();
  const opened = await inspect(page);
  const worldId = opened.catalog.world.id;
  const placeId = opened.catalog.place.id;
  const agentId = opened.managedResidents.find(
    (item) => item.definition.name === "スズ",
  ).definition.id;
  expect(opened.managedResidents).toHaveLength(3);
  expect(
    opened.managedResidents.every(
      ({ worldId, placeId, present, definition }) =>
        worldId === null &&
        placeId === null &&
        !present &&
        definition.modelProfileId === null,
    ),
  ).toBe(true);
  expect(opened.settings.worldTokens).toBeNull();
  const openedCommands = [
    "preview_world_set_import",
    "review_world_set_import",
    "accept_world_set",
    "select_observation_scope",
  ];
  expect(await types()).toEqual(openedCommands);

  await button(guide, "所属を設定する").first().click();
  const membership = modal("スズの所属・配置");
  await button(membership, opened.catalog.world.name).click();
  await button(membership, "変更を確定").click();
  await expect(guide.getByText(/スズ · 場未配置/)).toBeVisible();
  await button(guide, "場に配置する").click();
  await button(membership, opened.catalog.place.name).click();
  await button(membership, "変更を確定").click();
  await expect(guide.getByText(/スズ · 招待待ち/)).toBeVisible();
  expect(await types()).toEqual([
    ...openedCommands,
    "change_resident_membership",
    "change_resident_membership",
  ]);

  await button(
    guide.getByRole("listitem").filter({ hasText: /スズ · 招待待ち/ }),
    "使うモデルを選ぶ",
  ).click();
  const residentSettings = modal("スズの設定");
  const assignment = residentSettings.getByLabel("会話に使うモデル");
  await expect(assignment).toHaveValue("");
  await expect(residentSettings.getByText(/モデル未設定/)).toBeVisible();
  await assignment.selectOption("sample-test-profile");
  await expect(residentSettings.getByText(/モデル未設定/)).toBeVisible();
  await button(residentSettings, "住人の設定を保存").click();
  await expect(guide).toBeVisible();
  const configured = [
    ...openedCommands,
    "change_resident_membership",
    "change_resident_membership",
    "apply_change",
  ];
  expect(await types()).toEqual(configured);
  await expect(
    guide.getByRole("listitem").filter({ hasText: /^スズ · 招待待ち/ }),
  ).toContainText("個別設定済み");
  expect(
    (await calls(page)).filter(({ command }) => command === "apply_change"),
  ).toMatchObject([
    {
      args: {
        value: {
          kind: "Agent",
          value: { id: agentId, modelProfileId: "sample-test-profile" },
        },
      },
    },
  ]);
  expect((await inspect(page)).settings.worldTokens).toBeNull();

  await button(
    guide.getByRole("listitem").filter({ hasText: /スズ · 招待待ち/ }),
    "持続力を評価",
  ).click();
  const stamina = modal("スズの持続力を評価");
  await expect(stamina.getByText(/sample-test\.invalid/)).toBeVisible();
  expect(await types()).toEqual(configured);
  await button(stamina, "1回だけ評価する").click();
  await button(
    guide.getByRole("listitem").filter({ hasText: /スズ · 招待待ち/ }),
    "記憶特性を評価",
  ).click();
  const memory = modal("スズの記憶特性を評価");
  await expect(memory.getByText(/sample-test\.invalid/)).toBeVisible();
  expect(await types()).toEqual([...configured, "assess_stamina"]);
  await button(memory, "送信先を確認して評価する").click();

  await button(
    guide.getByRole("listitem").filter({ hasText: /スズ · 招待待ち/ }),
    "場に招く",
  ).click();
  const invitation = modal("スズを場に招く");
  const assessed = [...configured, "assess_stamina", "assess_memory_traits"];
  expect(await types()).toEqual(assessed);
  await expect(invitation.getByText(/招く場.*窓辺の談話室/)).toBeVisible();
  await button(invitation, "招待する").click();
  await expect(
    guide.getByText(/スズ · 参加中.*持続力評価済み.*記憶特性評価済み/),
  ).toBeVisible();
  const invited = [...assessed, "apply_change"];
  expect(await types()).toEqual(invited);
  expect((await inspect(page)).lifecycle).toBe("Stopped");
  await button(guide, "観察画面へ").click();
  expect(await types()).toEqual(invited);
  await button(page, "観察を始める").click();
  await expect(button(page, "一時停止")).toBeVisible();
  expect(await types()).toEqual([...invited, "simulation_control"]);
  expect(await page.evaluate(() => window.samplePreparationStart)).toEqual({
    worldId,
    placeId,
    agentIds: [agentId],
  });
  const history = await calls(page);
  expect(
    history.find(({ command }) => command === "assess_memory_traits").args,
  ).toMatchObject({
    agentId,
    consent: { assessmentRevision: "sample-test-memory-revision" },
  });
  expect(
    history.filter(({ command }) => command === "apply_change").at(-1).args
      .value,
  ).toMatchObject({ kind: "Member", value: { agentId, present: true } });
  expect(external).toEqual([]);
});

test("v3 samples stay unassigned while manual resident registration applies or overrides the default model", async ({
  page,
  context,
  baseURL,
}) => {
  const external = await localOnly(context, baseURL);
  await page.goto(fixture + "&sampleDefault");
  await openSettings(page);
  const before = await inspect(page);
  const defaultProfile = "sample-test-profile";
  const override = "sample-override-profile";
  expect(before.settings.defaultResidentModelProfileId).toBe(defaultProfile);
  expect(before.catalog.agents[0].modelProfileId).toBe(override);
  await button(page, title).click();
  const sample = page.getByRole("dialog", { name: title });
  await confirmSample(sample, "雨窓の休憩室");
  await expect(
    sample.getByRole("region", { name: "取り込み結果" }),
  ).toBeVisible();
  const accepted = await inspect(page);
  expect(accepted.catalog).toEqual(before.catalog);
  expect(accepted.settings).toEqual(before.settings);
  const imported = accepted.managedResidents.filter(
    ({ definition }) =>
      !before.catalog.agents.some(({ id }) => id === definition.id),
  );
  expect(imported).toHaveLength(3);
  for (const entry of imported)
    expect(entry).toMatchObject({
      definition: { modelProfileId: null },
      worldId: null,
      placeId: null,
      present: false,
    });

  await button(sample, "取り込み結果を閉じる").click();
  await button(page, "住人").click();
  const suzu = page
    .getByRole("heading", { name: "スズ", exact: true })
    .locator("..");
  await button(suzu, "設定を見る").click();
  const importedSettings = page.getByRole("dialog", {
    name: "スズの設定",
    exact: true,
  });
  await expect(importedSettings.getByLabel("会話に使うモデル")).toHaveValue("");
  await expect(
    importedSettings.getByText(
      "既定のモデルを使う：サンプル試験接続 · サンプル試験モデル",
    ),
  ).toBeVisible();
  await expect(
    importedSettings.getByText(
      "既定のモデルの送信先: サンプル試験接続 · https://sample-test.invalid/v1 / モデル: サンプル試験モデル（既定のモデルを使う）",
    ),
  ).toBeVisible();
  await page.keyboard.press("Escape");

  const registration = page.getByRole("dialog", {
    name: "新しい住人を登録",
    exact: true,
  });
  for (const [name, profile] of [
    ["既定で登録", null],
    ["上書きして登録", override],
  ]) {
    await button(page, "新しい住人を登録").click();
    const model = registration.getByLabel("会話に使うモデル");
    await expect(model).toHaveValue("");
    if (profile !== null) await model.selectOption(profile);
    await registration.getByLabel("住人の名前").fill(name);
    await button(registration, "住人を登録確定").click();
    await expect(registration).toBeHidden();
  }
  const saved = await inspect(page);
  expect(
    saved.managedResidents.map(({ definition }) => definition.modelProfileId),
  ).toEqual([null, null, null, null, override]);
  expect(
    saved.managedResidents.every(
      ({ worldId, placeId, present }) =>
        worldId === null && placeId === null && !present,
    ),
  ).toBe(true);
  expect(saved.settings.defaultResidentModelProfileId).toBe(defaultProfile);
  expect(saved.settings.worldTokens).toEqual(before.settings.worldTokens);
  expect(saved.accountingExecutions).toEqual(before.accountingExecutions);
  expect(saved.lifecycle).toBe("Stopped");
  const operations = (await calls(page)).filter(
    ({ command }) => command !== "cancel_world_set_preview",
  );
  expect(operations.map(({ command }) => command)).toEqual([
    "preview_world_set_import",
    "review_world_set_import",
    "accept_world_set",
    "save_managed_resident",
    "save_managed_resident",
  ]);
  expect(
    operations.slice(-2).map(({ args }) => args.definition.modelProfileId),
  ).toEqual([null, override]);
  expect(external).toEqual([]);
});
