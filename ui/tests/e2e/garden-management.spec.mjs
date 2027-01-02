import { expect, test } from "@playwright/test";

test("箱庭のツリーで観察先を切り替えずに別世界と場なし世界を見る", async ({
  page,
}) => {
  await page.setViewportSize({ width: 500, height: 832 });
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=garden-additions");
  await tab(page, "箱庭").click();
  const tree = page.getByRole("complementary", { name: "世界と場" });
  await tree
    .getByRole("button", { name: /^長い世界の名前.*（2）/ })
    .press("Enter");
  await expect(page.locator(".garden-detail h3")).toContainText("長い世界");
  await expect(page.getByRole("combobox", { name: "世界を選択" })).toHaveCount(
    0,
  );
  await page.getByRole("button", { name: "利用量", exact: true }).click();
  await page.getByRole("button", { name: "箱庭", exact: true }).click();
  await expect(
    tree.getByRole("button", { name: /^長い世界の名前.*（2）/ }),
  ).toHaveAttribute("aria-current", "true");
  await tree.getByRole("button", { name: /^LongWorld/ }).click();
  await expect(page.locator(".garden-detail")).toContainText("場 0 件");
  expect(
    await page.evaluate(() =>
      window.gardenAdditions.calls.filter(
        ({ command }) => command === "select_observation_scope",
      ),
    ),
  ).toEqual([]);
});

const nativeFixture =
  "/ui/tests/fixtures/resource-ui.html?scene=garden-additions-management";
const writes = (page) =>
  page.evaluate(() =>
    window.gardenManagement.calls.filter(({ command }) =>
      [
        "edit_garden_definition",
        "save_garden_vigor",
        "correct_garden_world",
        "select_observation_scope",
        "simulation_control",
        "apply_change",
      ].includes(command),
    ),
  );
const garden = (page) => page.getByRole("complementary", { name: "世界と場" });
const tab = (page, name) =>
  page
    .getByRole("navigation", { name: "画面の切り替え" })
    .getByRole("button", { name, exact: true });
const worldB = (page) =>
  garden(page).getByRole("button", { name: /^長い世界の名前.*（2）/ });
const placeA2 = (page) =>
  garden(page).getByRole("button", { name: "庭（2）", exact: true });

test.beforeEach(async ({ context, baseURL }) => {
  await context.route("**/*", (route) => {
    return new URL(route.request().url()).origin === baseURL
      ? route.continue()
      : route.abort();
  });
});

test("処理中に別世界と同じ世界の別場の設定を各IDで受け付ける", async ({
  page,
}) => {
  await page.goto(nativeFixture);
  await tab(page, "箱庭").click();
  await worldB(page).click();
  const original = await page.evaluate(() =>
    window.gardenManagement.observations(),
  );
  await page.evaluate(() =>
    Object.assign(window.gardenManagement.snapshot, {
      busy: true,
      runIntent: true,
      lifecycle: "Running",
      turnTiming: { kind: "processing" },
    }),
  );
  await expect(
    page.getByRole("button", { name: "世界の活気", exact: true }),
  ).toBeDisabled();
  await expect(
    page.getByRole("button", { name: "誤記を訂正する" }),
  ).toBeDisabled();
  await page.getByRole("button", { name: "世界の設定", exact: true }).click();
  const world = page.getByRole("dialog", { name: "世界の設定" });
  await expect(world.getByLabel("世界の背景")).toHaveAttribute("readonly", "");
  await world.getByLabel("世界の名前").fill("更新した世界B");
  await world.getByLabel("会話の間隔（秒）").fill("90");
  await world.getByRole("button", { name: "世界の設定を保存" }).click();
  await expect(world).toBeHidden();
  await expect(
    page.getByText("この設定は安全な処理の区切りで反映されます。"),
  ).toBeVisible();

  await placeA2(page).click();
  await expect(
    page.getByRole("button", { name: "この場を観察する" }),
  ).toBeDisabled();
  await page.getByRole("button", { name: "場の設定", exact: true }).click();
  const place = page.getByRole("dialog", { name: "場の設定" });
  await place.getByLabel("場の名前").fill("更新した別の場");
  await place.getByLabel("場の様子").fill("新しいPLACE");
  await place.getByRole("button", { name: "場を保存" }).click();
  await expect(place).toBeHidden();

  expect(await writes(page)).toEqual([
    {
      command: "edit_garden_definition",
      args: expect.objectContaining({
        target: { worldId: "world-b", placeId: undefined },
        versions: { acceptedRevision: 7, appliedRevision: 7 },
        edit: { kind: "World", name: "更新した世界B", intervalSeconds: 90 },
      }),
    },
    {
      command: "edit_garden_definition",
      args: expect.objectContaining({
        target: { worldId: original[0], placeId: "other-a" },
        versions: { acceptedRevision: 3, appliedRevision: 3 },
        edit: {
          kind: "Place",
          name: "更新した別の場",
          markdown: "新しいPLACE",
        },
      }),
    },
  ]);
  expect(
    await page.evaluate(() => window.gardenManagement.observations()),
  ).toEqual(original);
  await page.evaluate(() => window.gardenManagement.finish());
  await expect(page.locator(".registered-definition")).toHaveText(
    "新しいPLACE",
  );
  await expect(
    garden(page).getByRole("button", { name: "更新した世界B", exact: true }),
  ).toBeVisible();
  expect(
    await page.evaluate(() => window.gardenManagement.observations()),
  ).toEqual(original);
});

test("応答が逆順でも現在の選択だけを表示し、住人・利用量・観察を正しい対象で開く", async ({
  page,
}) => {
  await page.goto(nativeFixture);
  await tab(page, "箱庭").click();
  await expect(page.getByRole("heading", { name: "世界の背景" })).toBeVisible();
  const original = await page.evaluate(() => {
    window.gardenManagement.holdRead("world-b");
    return window.gardenManagement.observations();
  });
  await worldB(page).click();
  await expect(page.getByText("箱庭の詳細を読み込んでいます…")).toBeVisible();
  await placeA2(page).click();
  await expect(page.getByText("別の場の住人", { exact: true })).toBeVisible();
  await page.evaluate(() => window.gardenManagement.release());
  await expect(
    page.getByRole("heading", { name: "場の定義 — PLACE" }),
  ).toBeVisible();
  await page.getByRole("button", { name: "住人を見る", exact: true }).click();
  const scoped = page.getByRole("region", { name: "選んだ対象の住人" });
  await expect(scoped.getByRole("article")).toHaveCount(1);
  const card = scoped.getByRole("article");
  await expect(
    card.getByRole("heading", { name: "別の場の住人" }),
  ).toBeVisible();
  await expect(
    card
      .getByText("使用モデルを確認できません", { exact: true })
      .filter({ visible: true }),
  ).toBeVisible();
  await expect(card.getByRole("button", { name: "削除" })).toHaveCount(0);
  await expect(
    page.getByRole("button", { name: "お手入れ", exact: true }),
  ).toHaveCount(0);

  await tab(page, "箱庭").click();
  await expect(placeA2(page)).toHaveAttribute("aria-current", "true");
  await worldB(page).click();
  await page.getByRole("button", { name: "利用量を見る", exact: true }).click();
  await expect(
    page.getByRole("combobox", { name: "利用記録を探す世界" }),
  ).toHaveValue("world-b");
  expect(await writes(page)).toEqual([]);
  expect(
    await page.evaluate(() => window.gardenManagement.observations()),
  ).toEqual(original);

  await tab(page, "箱庭").click();
  const bRow = garden(page)
    .locator(".tree-row")
    .filter({
      has: page.getByRole("button", { name: /^長い世界の名前.*（2）/ }),
    });
  await bRow.getByRole("button", { name: "場の一覧を開く" }).click();
  await garden(page)
    .getByRole("button", { name: "Bの場", exact: true })
    .click();
  await page.getByRole("button", { name: "この場を観察する" }).click();
  await expect(tab(page, "観察")).toHaveAttribute("aria-current", "page");
  expect(await writes(page)).toEqual([
    {
      command: "select_observation_scope",
      args: expect.objectContaining({
        destination: {
          worldId: "world-b",
          worldRevision: 7,
          placeId: "place-b",
          placeRevision: 1,
        },
      }),
    },
  ]);
});

test("設定の版変更と対象の消滅を検出し、保存後の読取失敗では読取だけをやり直す", async ({
  page,
}) => {
  await page.goto(nativeFixture);
  await tab(page, "箱庭").click();
  await placeA2(page).click();
  await page.getByRole("button", { name: "場の設定", exact: true }).click();
  const place = page.getByRole("dialog", { name: "場の設定" });
  await place.getByLabel("場の名前").fill("仮の名前");
  await page.evaluate(() => {
    const place =
      window.gardenManagement.snapshot.observationWorlds[0].places[1];
    place.revision++;
    place.name = "別の変更";
  });
  await expect(place.getByRole("button", { name: "場を保存" })).toBeDisabled();
  await expect(
    place.getByText("設定が変わりました。閉じてから開き直してください。"),
  ).toBeVisible();
  expect(await writes(page)).toEqual([]);
  await page.evaluate(() =>
    window.gardenManagement.snapshot.observationWorlds[0].places.pop(),
  );
  await expect(place).toBeHidden();
  await expect(
    page.getByText("対象が見つかりません。箱庭一覧から選び直してください。"),
  ).toBeVisible();

  await worldB(page).click();
  await page.getByRole("button", { name: "世界の設定", exact: true }).click();
  const world = page.getByRole("dialog", { name: "世界の設定" });
  await world.getByLabel("世界の名前").fill("受付後に読取を再試行");
  await page.evaluate(() => {
    window.gardenManagement.failSnapshot = true;
  });
  await world.getByRole("button", { name: "世界の設定を保存" }).click();
  await expect(world.getByRole("alert")).toContainText("操作は受け付けました");
  await world.getByRole("button", { name: "状態を読み込み直す" }).click();
  await expect(world).toBeHidden();
  await expect(page.locator(".garden-detail h3")).toHaveText(
    "受付後に読取を再試行",
  );
  expect(await writes(page)).toHaveLength(1);
});

test("別世界の活気とWORLDの訂正は表示した世界にだけ保存する", async ({
  page,
}) => {
  await page.goto(nativeFixture);
  await tab(page, "箱庭").click();
  await worldB(page).click();
  const original = await page.evaluate(() =>
    window.gardenManagement.observations(),
  );
  await page.getByRole("button", { name: "世界の活気", exact: true }).click();
  const vigor = page.getByRole("dialog", { name: "世界の活気" });
  await vigor.getByRole("combobox").selectOption("Lively");
  await vigor.getByRole("button", { name: "活気を保存" }).click();
  await expect(vigor).toBeHidden();

  await page
    .getByRole("button", { name: "誤記を訂正する", exact: true })
    .click();
  const correction = page.getByRole("dialog", { name: "世界の背景の誤記訂正" });
  await correction.getByLabel("訂正後の本文").fill("訂正したWORLD");
  await correction.getByRole("button", { name: "差分を確認する" }).click();
  const submit = correction.getByRole("button", { name: "訂正を確定する" });
  await expect(submit).toBeDisabled();
  await correction
    .getByRole("checkbox", { name: "注意事項を理解しました。" })
    .check();
  await submit.click();
  await expect(correction).toBeHidden();
  await expect(page.locator(".registered-definition")).toHaveText(
    "訂正したWORLD",
  );
  expect(await writes(page)).toEqual([
    {
      command: "save_garden_vigor",
      args: expect.objectContaining({
        worldId: "world-b",
        revision: 0,
        value: "Lively",
      }),
    },
    {
      command: "correct_garden_world",
      args: expect.objectContaining({
        worldId: "world-b",
        versions: { acceptedRevision: 7, appliedRevision: 7 },
        markdown: "訂正したWORLD",
      }),
    },
  ]);
  expect(
    await page.evaluate(() => window.gardenManagement.observations()),
  ).toEqual(original);
});

test("箱庭の初期管理世界の枝を開き、観察先の枝は独立して保持する", async ({
  page,
}) => {
  await page.goto(nativeFixture + "&garden-first-world");
  const original = await page.evaluate(() =>
    window.gardenManagement.observations(),
  );
  await tab(page, "箱庭").press("Enter");
  const tree = garden(page);
  const managementWorld = tree.getByRole("button", {
    name: /^長い世界の名前.*（1）/,
  });
  await expect(managementWorld).toHaveAttribute("aria-current", "true");
  await expect(
    tree.getByRole("button", { name: "Bの場", exact: true }),
  ).toBeVisible({ timeout: 2500 });
  await expect(placeA2(page)).toHaveCount(0);
  await tab(page, "観察").press("Enter");
  const observation = page.getByRole("region", { name: "世界と場" });
  await expect(observation.locator('[aria-current="location"]')).toHaveText(
    "庭（1）",
  );
  expect(
    await page.evaluate(() => window.gardenManagement.observations()),
  ).toEqual(original);
  expect(await writes(page)).toEqual([]);
});

test("箱庭の利用量から観察先と別世界それぞれの精算待ちと未確定を確認できる", async ({
  page,
}) => {
  await page.goto(nativeFixture);
  await tab(page, "箱庭").click();
  const observed = await page.evaluate(() => {
    const fixture = window.gardenManagement;
    const [a, b] = fixture.snapshot.observationWorlds;
    fixture.snapshot.accountingExecutions = [a, b].flatMap((owner, index) =>
      ["PendingSettlement", "Unknown"].map((status) => ({
        executionId: `${owner.id}-${status}`,
        worldId: owner.id,
        worldName: `所有世界${index === 0 ? "A" : "B"}`,
        connectionName: "合成の共通接続",
        modelId: "fixture",
        modelName: "合成モデル",
        scope: "World",
        status,
        input: status === "Unknown" ? null : "10",
        output: status === "Unknown" ? null : "5",
        total: status === "Unknown" ? null : "15",
        usageRevision: 3,
      })),
    );
    fixture.snapshot.settings.worldTokens = {
      ...fixture.snapshot.settings.worldTokens,
      worldId: a.id,
      admissionBlocked: true,
    };
    Object.assign(fixture.snapshot, {
      lifecycle: "Running",
      runIntent: true,
      busy: false,
    });
    document.dispatchEvent(new Event("visibilitychange"));
    return fixture.observations();
  });
  const heading = page.getByText("未確定・精算待ちの明細", { exact: true });
  for (const [owner, id, world] of [
    [
      "A",
      observed[0],
      garden(page).getByRole("button", { name: /^長い世界の名前.*（1）$/ }),
    ],
    ["B", "world-b", worldB(page)],
  ]) {
    await world.click();
    await page
      .getByRole("button", { name: "利用量を見る", exact: true })
      .click();
    await expect(page.getByLabel("利用記録を探す世界")).toHaveValue(id);
    await expect(
      page.getByText(
        /確定した利用の計上処理を確認するまで、新しい会話を待機します。/,
      ),
    ).toBeVisible();
    await heading.click();
    await expect(page.getByLabel("明細を表示する世界")).toHaveValue(id);
    const table = page.getByRole("table", { name: "確認が必要な利用" });
    await expect(
      table.getByRole("row").filter({ hasText: `所有世界${owner}` }),
    ).toHaveCount(2);
    await expect(
      table
        .getByRole("row")
        .filter({ hasText: `所有世界${owner === "A" ? "B" : "A"}` }),
    ).toHaveCount(0);
    if (owner === "B") {
      await expect(
        page.getByText(/世界「長い世界の名前.*（1）」の案内。/),
      ).toBeVisible();
      await expect(
        page.getByText("表示中の世界に確定済みで精算待ちの利用があります。"),
      ).toBeVisible();
    }
    await expect(
      table.getByRole("button", { name: "保存済み実績で精算" }),
    ).toBeDisabled();
    await table.getByRole("button", { name: "利用実績を確認" }).click();
    const dialog = page.getByRole("dialog", { name: "利用実績を確認" });
    await expect(dialog).toContainText(`所有世界${owner}`);
    await expect(dialog).toContainText(id);
    await expect(
      dialog.getByRole("button", { name: "この実績を承認" }),
    ).toHaveCount(0);
    await dialog
      .getByRole("button", { name: "利用実績を確認を閉じる" })
      .click();
    await tab(page, "箱庭").click();
  }
  expect(
    await page.evaluate(() => window.gardenManagement.observations()),
  ).toEqual(observed);
  expect(
    await page.evaluate(() =>
      window.gardenManagement.calls.filter(({ command }) =>
        [
          "query_usage_review",
          "select_observation_scope",
          "simulation_control",
          "repair_known_usage",
          "review_usage",
          "approve_usage",
        ].includes(command),
      ),
    ),
  ).toEqual([
    { command: "query_usage_review", args: { worldId: observed[0], page: 0 } },
    { command: "query_usage_review", args: { worldId: "world-b", page: 0 } },
  ]);
});

test("箱庭の世界と場で住人を絞り込み、全住人一覧では未所属の住人を管理できる", async ({
  page,
}) => {
  await page.goto(nativeFixture + "&garden-membership");
  await tab(page, "箱庭").click();
  const observed = await page.evaluate(() => {
    const { snapshot, observations } = window.gardenManagement;
    const resident = snapshot.managedResidents.find(
      ({ definition }) => definition.id === "resident-b",
    );
    resident.assessmentState = "Assessed";
    resident.definition.modelProfileId =
      snapshot.catalog.profiles[0]?.id ?? "missing-model";
    document.dispatchEvent(new Event("visibilitychange"));
    return observations();
  });
  await worldB(page).click();
  const detail = page.locator(".garden-detail");
  await expect(detail).toContainText("場 1 件　住人 2 人");
  await detail.getByRole("button", { name: "住人を見る" }).click();
  const scoped = page.getByRole("region", { name: "選んだ対象の住人" });
  await expect(scoped.getByRole("article")).toHaveCount(2);
  const otherResident = scoped.getByRole("article").filter({
    has: page.getByRole("heading", { name: "別の世界の住人", exact: true }),
  });
  await expect(otherResident).toHaveCount(1);
  await expect(otherResident).toHaveAttribute("data-resident-id", "resident-b");
  await expect(
    otherResident.getByRole("img", { name: /元気を確認できません/ }),
  ).toBeVisible();
  await expect(
    otherResident.getByText("在席中", { exact: true }),
  ).toBeVisible();
  await expect(
    otherResident.getByText("準備状況を確認できません", { exact: true }),
  ).toBeVisible();
  await expect(
    otherResident.getByRole("button", { name: "削除", exact: true }),
  ).toBeVisible();
  await expect(
    otherResident.getByRole("button", { name: "設定を見る" }),
  ).toBeVisible();
  await otherResident.getByRole("button", { name: "設定を見る" }).click();
  const readOnly = page.getByRole("dialog", { name: "別の世界の住人の設定" });
  await expect(readOnly.getByRole("button", { name: /保存/ })).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(
    otherResident.getByRole("button", { name: "設定を見る" }),
  ).toBeFocused();
  await expect(scoped).toContainText("場未配置の住人B");
  await expect(scoped).toContainText("場未配置");
  await expect(page.getByText("世界未所属の住人", { exact: true })).toHaveCount(
    0,
  );
  await expect(page.getByText("別の場の住人", { exact: true })).toHaveCount(0);
  await expect(
    page.getByRole("button", { name: /^(場に招く|場から退出|お手入れ)$/ }),
  ).toHaveCount(0);
  await expect(
    scoped.getByText(/招待や退出を行うには、対象の場を観察先に切り替え/),
  ).toHaveCount(0);

  const unplaced = scoped.getByRole("article").filter({
    has: page.getByRole("heading", { name: "場未配置の住人B", exact: true }),
  });
  const deleteButton = unplaced.getByRole("button", {
    name: "削除",
    exact: true,
  });
  await deleteButton.click();
  const deletion = page.getByRole("dialog", { name: "場未配置の住人Bの削除" });
  await expect(deletion.getByText("住人ID unplaced-b")).toBeVisible();
  await expect(
    deletion.getByRole("button", { name: "この住人を削除" }),
  ).toBeEnabled();
  await page.keyboard.press("Escape");
  await expect(deleteButton).toBeFocused();
  await unplaced.getByRole("button", { name: "所属・配置を変更" }).click();
  const placement = page.getByRole("dialog", {
    name: "場未配置の住人Bの所属・配置",
  });
  await expect(
    placement.getByRole("button", { name: "変更を確定" }),
  ).toBeDisabled();
  await placement.getByRole("button", { name: "Bの場", exact: true }).click();
  await expect(
    placement.getByRole("button", { name: "変更を確定" }),
  ).toBeEnabled();
  await page.keyboard.press("Escape");
  await expect(placement).toBeHidden();

  await scoped.getByRole("button", { name: "箱庭に戻る" }).click();
  const bRow = garden(page)
    .locator(".tree-row")
    .filter({
      has: page.getByRole("button", { name: /^長い世界の名前.*（2）/ }),
    });
  await bRow.getByRole("button", { name: "場の一覧を開く" }).click();
  await garden(page)
    .getByRole("button", { name: "Bの場", exact: true })
    .click();
  await detail.getByRole("button", { name: "住人を見る" }).click();
  await expect(scoped.getByRole("article")).toHaveCount(1);
  await expect(scoped.getByRole("article")).toContainText("別の世界の住人");
  await expect(page.getByText("場未配置の住人B", { exact: true })).toHaveCount(
    0,
  );
  await scoped.getByRole("button", { name: "住人一覧を開く" }).click();
  await expect(
    page.getByRole("heading", { name: "世界未所属の住人" }),
  ).toBeVisible();
  const unaffiliated = page
    .getByRole("article")
    .filter({ hasText: "世界未所属の住人" });
  for (const text of ["世界未所属", "場未配置", "未参加"]) {
    await expect(unaffiliated.getByText(text, { exact: true })).toBeVisible();
  }
  expect(
    await page.evaluate(() => window.gardenManagement.observations()),
  ).toEqual(observed);
  expect(await writes(page)).toEqual([]);
  expect(
    await page.evaluate(() =>
      window.gardenManagement.calls.filter(({ command }) =>
        [
          "change_resident_membership",
          "save_managed_resident",
          "register_resident",
          "delete_resident",
          "assess_stamina",
          "assess_memory_traits",
        ].includes(command),
      ),
    ),
  ).toEqual([]);
});

test("resident filters use world and place IDs and discard a removed selection", async ({
  page,
}) => {
  await page.goto(nativeFixture + "&garden-membership");
  await tab(page, "住人").click();
  const resident = (name) => page.getByRole("heading", { name, exact: true });
  await expect(resident("世界未所属の住人")).toBeVisible();
  await expect(resident("場未配置の住人B")).toBeVisible();
  const world = page.getByLabel("所属世界で絞り込む");
  const place = page.getByLabel("配置先の場で絞り込む");
  const original = await page.evaluate(() => {
    const { snapshot, observations } = window.gardenManagement;
    snapshot.runIntent = true;
    snapshot.lifecycle = "Running";
    snapshot.busy = true;
    return observations();
  });
  const labels = await world.locator("option").allTextContents();
  expect(new Set(labels).size).toBe(labels.length);
  await world.selectOption("world-b");
  await expect(resident("別の世界の住人")).toBeVisible();
  await expect(resident("場未配置の住人B")).toBeVisible();
  await expect(resident("世界未所属の住人")).toHaveCount(0);
  await world.selectOption(original[0]);
  const places = await place.locator("option").allTextContents();
  expect(new Set(places).size).toBe(places.length);
  await place.selectOption("other-a");
  await expect(resident("別の場の住人")).toBeVisible();
  await expect(
    page.getByRole("button", { name: "お手入れ", exact: true }),
  ).toHaveCount(0);
  await page.evaluate(() =>
    window.gardenManagement.snapshot.observationWorlds[0].places.pop(),
  );
  await expect(
    page.getByText(
      "絞り込み先が見つかりません。世界または場を選び直してください。",
    ),
  ).toBeVisible();
  await expect(resident("別の場の住人")).toHaveCount(0);
  await world.selectOption("");
  await expect(resident("世界未所属の住人")).toBeVisible();
  await expect(resident("別の世界の住人")).toBeVisible();
  expect(
    await page.evaluate(() => {
      const { calls, observations, snapshot } = window.gardenManagement;
      return { calls, scope: observations(), lifecycle: snapshot.lifecycle };
    }),
  ).toEqual({ calls: [], scope: original, lifecycle: "Running" });
});

test("the primary Residents tab returns to the full list after world and place links", async ({
  page,
}) => {
  await page.goto(nativeFixture + "&garden-membership");
  const scoped = page.getByRole("region", { name: "選んだ対象の住人" });
  const world = page.getByLabel("所属世界で絞り込む");
  const place = page.getByLabel("配置先の場で絞り込む");
  const all = page.locator(".resident-cards .resident-card-name");
  const names = [
    "別の場の住人",
    "別の世界の住人",
    "場未配置の住人B",
    "世界未所属の住人",
  ];
  const original = await page.evaluate(() =>
    window.gardenManagement.observations(),
  );

  for (const fromPlace of [false, true]) {
    await tab(page, "箱庭").click();
    await (fromPlace ? placeA2(page) : worldB(page)).click();
    await page
      .locator(".garden-detail")
      .getByRole("button", { name: "住人を見る" })
      .click();
    await expect(scoped).toContainText(fromPlace ? names[0] : names[1]);
    await expect(world).toHaveValue(fromPlace ? original[0] : "world-b");
    await expect(place).toHaveValue(fromPlace ? "other-a" : "");
    await expect(all).toHaveText(fromPlace ? [names[0]] : names.slice(1, 3));
    await tab(page, "住人").press("Enter");
    await expect(scoped).toHaveCount(0);
    await expect(world).toHaveValue("");
    await expect(place).toHaveCount(0);
    await expect(all).toHaveText(names);
  }

  await world.selectOption("world-b");
  await expect(all).toHaveText(names.slice(1, 3));
  await tab(page, "住人").click();
  await expect(world).toHaveValue("");
  await expect(all).toHaveText(names);
  expect(
    await page.evaluate(() => {
      const { calls, observations } = window.gardenManagement;
      return { calls, scope: observations() };
    }),
  ).toEqual({ calls: [], scope: original });
});

test("箱庭から開いた住人一覧で空・読取失敗・対象消失を区別する", async ({
  page,
}) => {
  await page.goto(nativeFixture + "&garden-membership");
  await tab(page, "箱庭").click();
  await garden(page)
    .getByRole("button", { name: /^LongWorld/ })
    .click();
  await page.getByRole("button", { name: "住人を見る" }).click();
  const scoped = page.getByRole("region", { name: "選んだ対象の住人" });
  await expect(scoped.getByRole("status")).toHaveText(
    "この対象に住人はいません。",
  );

  await scoped.getByRole("button", { name: "箱庭に戻る" }).click();
  await worldB(page).click();
  await page.getByRole("button", { name: "住人を見る" }).click();
  await expect(scoped.getByRole("article")).toHaveCount(2);
  await page.evaluate(() => {
    const fixture = window.gardenManagement;
    fixture.failDeletionRead = true;
    fixture.snapshot.operationContext.epoch = "73";
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await expect(scoped.getByRole("status")).toContainText(
    "住人を読み込めませんでした。",
  );
  await expect(scoped.getByRole("article")).toHaveCount(0);
  await page.evaluate(() => {
    window.gardenManagement.failDeletionRead = false;
  });
  await scoped.getByRole("button", { name: "詳細を読み直す" }).click();
  await expect(scoped.getByRole("article")).toHaveCount(2);
  await page.evaluate(() => {
    const { snapshot } = window.gardenManagement;
    snapshot.observationWorlds = snapshot.observationWorlds.filter(
      ({ id }) => id !== "world-b",
    );
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await expect(scoped.getByRole("status")).toHaveText(
    "対象が見つかりません。箱庭から選び直してください。",
  );
  await expect(scoped.getByRole("article")).toHaveCount(0);
  expect(await writes(page)).toEqual([]);
});
