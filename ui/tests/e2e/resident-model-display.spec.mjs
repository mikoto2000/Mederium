import { expect, test } from "@playwright/test";

const fixture = "/ui/tests/fixtures/resource-ui.html";
const button = (scope, name) =>
  scope.getByRole("button", { name, exact: true });
const east = "66666666-6666-4666-8666-666666666666";
const west = "88888888-8888-4888-8888-888888888888";
const missing = "unavailable-profile";

test.beforeEach(async ({ context, baseURL }) => {
  await context.route("**/*", (route) => {
    const { origin } = new URL(route.request().url());
    if (origin === baseURL) return route.continue();
    return route.abort().then(() => expect(origin).toBe(baseURL));
  });
});

test("form initial value shows saved and selected models and writes only on confirmation", async ({
  page,
}) => {
  await page.setViewportSize({ width: 500, height: 650 });
  await page.goto(`${fixture}?scene=default-resident-model`);
  const read = () =>
    page.evaluate(() => {
      const { snapshot, calls } = window.residentDefaultFixture;
      return {
        calls: calls.filter(({ command }) => command !== "snapshot"),
        revision: snapshot.settings.defaultResidentModelRevision,
        defaultId: snapshot.settings.defaultResidentModelProfileId,
        agents: snapshot.catalog.agents,
        residents: snapshot.residents,
        executions: snapshot.accountingExecutions,
        timeline: snapshot.timeline,
      };
    });
  const before = await read();
  await button(page, "設定").click();
  await expect(
    page.getByRole("heading", { name: "新規登録フォームの初期値" }),
  ).toBeVisible();
  const currentValue = (value) =>
    page
      .getByText(`現在の初期値：${value}`, { exact: true })
      .filter({ visible: true });
  await expect(currentValue("未設定")).toBeVisible();
  const opener = button(page, "登録時の既定モデルを変更");
  const dialog = page.getByRole("dialog", {
    name: "新規登録フォームの初期値を変更",
  });
  const select = dialog.getByRole("combobox");
  const save = button(dialog, "既定モデルを保存");
  await opener.press("Enter");
  await expect(select).toBeFocused();
  await select.selectOption(east);
  await expect(dialog.getByText("現在の初期値：未設定")).toBeVisible();
  await expect(
    dialog.getByText("選択中：東 · selected-fixture-model"),
  ).toBeVisible();
  await expect(
    dialog.getByText(/次回以降に開く手動登録フォーム/),
  ).toBeVisible();
  await expect(dialog.getByText(/既存住人の更新：0件/)).toBeVisible();
  expect(
    await dialog.evaluate(
      (element) => element.scrollWidth <= element.clientWidth,
    ),
  ).toBe(true);
  await page.keyboard.press("Escape");
  await expect(opener).toBeFocused();
  expect(await read()).toEqual(before);

  await opener.press("Space");
  await select.selectOption(east);
  await page.evaluate(() => {
    const { snapshot } = window.residentDefaultFixture;
    snapshot.settings.defaultResidentModelRevision++;
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await expect(dialog.getByRole("alert")).toContainText("設定が更新されました");
  await expect(save).toBeDisabled();
  expect((await read()).calls).toEqual([]);
  await page.keyboard.press("Escape");

  await opener.press("Enter");
  await select.selectOption(east);
  await page.evaluate(() => window.residentDefaultFixture.holdNextSave());
  await save.press("Enter");
  await expect.poll(async () => (await read()).calls.length).toBe(1);
  await expect(save).toBeDisabled();
  await dialog.locator("form").evaluate((form) => form.requestSubmit());
  expect((await read()).calls).toHaveLength(1);
  expect((await read()).defaultId).toBe(null);
  await page.evaluate(() => window.residentDefaultFixture.releaseSave());
  await expect(dialog).toBeHidden();
  await expect(currentValue("東 · selected-fixture-model")).toBeVisible();
  await opener.press("Enter");
  await select.selectOption("");
  await expect(dialog.getByText("選択中：未設定")).toBeVisible();
  await save.press("Enter");
  await expect(dialog).toBeHidden();
  expect(await read()).toMatchObject({
    ...before,
    revision: before.revision + 3,
    calls: [
      {
        command: "save_default_resident_model",
        args: { profileId: east, revision: before.revision + 1 },
      },
      {
        command: "save_default_resident_model",
        args: { profileId: null, revision: before.revision + 2 },
      },
    ],
  });

  await page.evaluate(() => {
    const { snapshot } = window.residentDefaultFixture;
    snapshot.lifecycle = "Running";
    snapshot.runIntent = true;
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await opener.press("Enter");
  await expect(
    dialog.getByText("会話を停止してから設定を保存してください。"),
  ).toBeVisible();
  await select.selectOption(west);
  await expect(save).toBeDisabled();
  await page.keyboard.press("Escape");
  expect((await read()).calls).toHaveLength(2);
});

test("duplicate model registrations on the same connection keep distinct labels and saved IDs", async ({
  page,
}) => {
  await page.setViewportSize({ width: 500, height: 650 });
  await page.goto(`${fixture}?scene=default-resident-model`);
  const duplicate = "66666666-8888-4888-8888-888888888888";
  const before = await page.evaluate(
    ({ east, duplicate }) => {
      const { snapshot } = window.residentDefaultFixture;
      const [first, second] = snapshot.catalog.profiles;
      Object.assign(first, { maxOutput: 256, contextLimit: 8192 });
      Object.assign(second, {
        id: duplicate,
        connectionId: first.connectionId,
        maxOutput: 512,
        contextLimit: 8192,
      });
      const [alice] = snapshot.catalog.agents;
      alice.modelProfileId = east;
      snapshot.settings.defaultResidentModelProfileId = east;
      snapshot.lifecycle = "Stopped";
      document.dispatchEvent(new Event("visibilitychange"));
      return {
        alice: structuredClone(alice),
        revision: snapshot.settings.defaultResidentModelRevision,
      };
    },
    { east, duplicate },
  );
  const writes = () =>
    page.evaluate(() =>
      window.residentDefaultFixture.calls.filter(
        ({ command }) => command !== "snapshot",
      ),
    );
  const label = (id) => `東 · selected-fixture-model（登録ID ${id}）`;
  const options = async (select) => {
    await expect(select.locator(`option[value="${east}"]`)).toHaveText(
      label(east),
    );
    await expect(select.locator(`option[value="${duplicate}"]`)).toHaveText(
      label(duplicate),
    );
  };
  await button(page, "設定").click();
  const opener = button(page, "登録時の既定モデルを変更");
  await opener.click();
  const settings = page.getByRole("dialog", {
    name: "新規登録フォームの初期値を変更",
  });
  const initial = settings.getByRole("combobox");
  await options(initial);
  await initial.selectOption(duplicate);
  await expect(
    settings.getByText(`現在の初期値：${label(east)}`, { exact: true }),
  ).toBeVisible();
  await expect(
    settings.getByText(`選択中：${label(duplicate)}`, { exact: true }),
  ).toBeVisible();
  await page.keyboard.press("Escape");
  expect(await writes()).toEqual([]);

  await opener.click();
  await initial.selectOption(duplicate);
  await button(settings, "既定モデルを保存").click();
  await expect(settings).toBeHidden();
  await button(page, "住人").click();
  const card = (name) =>
    page.getByRole("article").filter({
      has: page.getByRole("heading", { name, exact: true }),
    });
  const assigned = (scope, id) =>
    scope
      .getByText(`個別設定済み：${label(id)}`, { exact: true })
      .filter({ visible: true });
  await expect(assigned(card("アリス"), east)).toBeVisible();
  await button(card("アリス"), "設定を見る").click();
  const details = page.getByRole("dialog", { name: "アリスの設定" });
  await expect(assigned(details, east)).toBeVisible();
  await expect(details.getByLabel("会話に使うモデル")).toHaveValue(east);
  await page.keyboard.press("Escape");

  await button(page, "新しい住人を登録").click();
  const registration = page.getByRole("dialog", { name: "新しい住人を登録" });
  const registrationModel = registration.getByLabel("会話に使うモデル");
  await expect(registrationModel).toHaveValue(duplicate);
  await expect(registrationModel.locator("option:checked")).toHaveText(
    `${label(duplicate)}（このフォームの初期値）`,
  );
  await expect(registrationModel.locator(`option[value="${east}"]`)).toHaveText(
    label(east),
  );
  await registration.getByLabel("住人の名前").fill("別登録を使う住人");
  await button(registration, "住人を登録確定").click();
  await expect(registration).toBeHidden();
  await expect(assigned(card("別登録を使う住人"), duplicate)).toBeVisible();
  expect(await writes()).toMatchObject([
    {
      command: "save_default_resident_model",
      args: { profileId: duplicate, revision: before.revision },
    },
    {
      command: "register_resident",
      args: {
        value: { modelProfileId: duplicate },
        assessWhenReady: false,
        assessMemoryTraits: false,
      },
    },
  ]);
  expect(
    await page.evaluate(
      () => window.residentDefaultFixture.snapshot.catalog.agents[0],
    ),
  ).toEqual(before.alice);
});

test("preparation describes only known model checks for each unaffiliated resident without a world", async ({
  page,
}) => {
  await page.goto(`${fixture}?scene=default-resident-model`);
  await page.evaluate(
    ({ east, west }) => {
      const { snapshot } = window.residentDefaultFixture;
      const [alice] = snapshot.catalog.agents;
      snapshot.lifecycle = "Stopped";
      snapshot.observationPreparation = "Incomplete";
      snapshot.modelPreparation = [
        { profileId: east, status: "ModelContract" },
      ];
      snapshot.observationWorlds = [];
      Object.assign(snapshot.catalog, { world: null, place: null, agents: [] });
      snapshot.managedResidents = [
        { name: "未確認の住人", id: "known-check", modelProfileId: east },
        {
          name: "確認状況が不明な住人",
          id: "unknown-check",
          modelProfileId: west,
        },
      ].map((person) => ({
        definition: { ...alice, ...person, worldId: null },
        worldId: null,
        placeId: null,
        present: false,
        membershipRevision: null,
      }));
      document.dispatchEvent(new Event("visibilitychange"));
    },
    { east, west },
  );
  await button(page, "箱庭").click();
  const preparation = page.getByRole("region", { name: "観察をはじめる準備" });
  const known = preparation
    .getByRole("listitem")
    .filter({ hasText: /^未確認の住人 ·/ });
  const unknown = preparation
    .getByRole("listitem")
    .filter({ hasText: /^確認状況が不明な住人 ·/ });
  await expect(known).toContainText(
    "個別設定済み：東 · selected-fixture-model",
  );
  await expect(known).toContainText("モデルの能力と上限を確認してください。");
  await expect(unknown).toContainText(
    "個別設定済み：西 · selected-fixture-model",
  );
  await expect(unknown).toContainText("モデルの確認状況は不明です。");
  await expect(known.getByRole("button")).toHaveCount(0);
  await expect(unknown.getByRole("button")).toHaveCount(0);
  expect(
    await page.evaluate(() =>
      window.residentDefaultFixture.calls.filter(
        ({ command }) => command !== "snapshot",
      ),
    ),
  ).toEqual([]);
});

test("resident list, details and preparation distinguish saved model facts across scopes", async ({
  page,
}) => {
  await page.setViewportSize({ width: 500, height: 650 });
  await page.goto(`${fixture}?scene=default-resident-model`);
  const refresh = () =>
    page.evaluate(() => document.dispatchEvent(new Event("visibilitychange")));
  await page.evaluate(
    ({ east, missing }) => {
      const { snapshot } = window.residentDefaultFixture;
      const [alice] = snapshot.catalog.agents;
      alice.modelProfileId = east;
      snapshot.lifecycle = "Stopped";
      snapshot.observationPreparation = "Incomplete";
      snapshot.settings.defaultResidentModelProfileId = east;
      snapshot.modelPreparation = [
        { profileId: east, status: "ModelContract" },
      ];
      snapshot.managedResidents = [
        {
          definition: alice,
          worldId: alice.worldId,
          placeId: snapshot.catalog.place.id,
          present: true,
          membershipRevision: 1,
        },
        {
          definition: {
            ...alice,
            id: "unaffiliated",
            name: "未所属の住人",
            worldId: null,
            modelProfileId: null,
          },
          worldId: null,
          placeId: null,
          present: false,
          membershipRevision: null,
        },
        {
          definition: {
            ...alice,
            id: "other-world",
            name: "別世界の住人",
            worldId: "other-world-id",
            markdown: null,
            modelProfileId: missing,
          },
          worldId: "other-world-id",
          placeId: null,
          present: false,
          membershipRevision: null,
        },
      ];
      snapshot.setupResidents = [
        { agentId: alice.id, status: "ResidentAssessmentMissing" },
      ];
    },
    { east, missing },
  );
  await refresh();
  await button(page, "住人").click();
  const card = page.getByRole("article").filter({
    has: page.getByRole("heading", { name: "アリス", exact: true }),
  });
  const other = page
    .getByRole("heading", { name: "別世界の住人", exact: true })
    .locator("..");
  const unassigned = page
    .getByRole("heading", { name: "未所属の住人", exact: true })
    .locator("..");
  await expect(
    card
      .getByText(/個別設定済み：東 · selected-fixture-model/)
      .filter({ visible: true }),
  ).toBeVisible();
  await expect(
    card
      .getByText("モデルの能力と上限を確認してください。")
      .filter({ visible: true }),
  ).toBeVisible();
  await expect(other.getByText(/参照先なし/)).toBeVisible();
  await expect(button(other, "設定を見る")).toHaveCount(0);
  await expect(
    unassigned.getByText(/モデル未設定/).filter({ visible: true }),
  ).toBeVisible();
  await button(unassigned, "設定を見る").press("Enter");
  const unassignedSettings = page.getByRole("dialog", {
    name: "未所属の住人の設定",
  });
  await expect(unassignedSettings.getByText(/モデル未設定/)).toBeVisible();
  await unassignedSettings.getByLabel("会話に使うモデル").selectOption(west);
  await expect(unassignedSettings.getByText(/モデル未設定/)).toBeVisible();
  await button(unassignedSettings, "未所属の住人の設定を閉じる").click();
  await expect(unassignedSettings).toBeHidden();

  await button(card, "設定を見る").press("Enter");
  const detail = page.getByRole("dialog", { name: "アリスの設定" });
  await expect(
    detail.getByText(/個別設定済み：東 · selected-fixture-model/),
  ).toBeVisible();
  await page.evaluate((profileId) => {
    const { snapshot } = window.residentDefaultFixture;
    const [alice] = snapshot.catalog.agents;
    snapshot.editingCatalog = {
      ...snapshot.catalog,
      agents: [
        { ...alice, revision: alice.revision + 1, modelProfileId: profileId },
      ],
    };
  }, west);
  await refresh();
  await expect(detail.getByText(/設定の反映待ち/)).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(
    card.getByText(/設定の反映待ち/).filter({ visible: true }),
  ).toBeVisible();

  await button(page, "観察").click();
  await button(page, "観察をはじめる準備").click();
  const preparation = page.getByRole("region", { name: "観察をはじめる準備" });
  const row = (name) =>
    preparation
      .getByRole("listitem")
      .filter({ hasText: new RegExp(`^${name} ·`) });
  await expect(row("アリス")).toContainText("設定の反映待ち");
  await expect(row("未所属の住人")).toContainText("モデル未設定");
  await page.evaluate(() =>
    window.residentDefaultFixture.setReadUnavailable(true),
  );
  await expect(row("アリス")).toContainText("最新の状態を取得できません");
  await expect(row("未所属の住人")).toContainText("最新の状態を取得できません");
  await page.evaluate(() =>
    window.residentDefaultFixture.setReadUnavailable(false),
  );
  await expect(row("アリス")).toContainText("設定の反映待ち");
  await expect(row("未所属の住人")).toContainText("モデル未設定");
  expect(
    await page.evaluate(() =>
      window.residentDefaultFixture.calls.filter(
        ({ command }) => command !== "snapshot",
      ),
    ),
  ).toEqual([]);
});
