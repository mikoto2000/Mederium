import { expect, test } from "@playwright/test";

const fixture = "/ui/tests/fixtures/resource-ui.html?scene=resident-membership";
const residents = (page) =>
  page
    .getByRole("navigation")
    .getByRole("button", { name: "住人", exact: true })
    .click();
const button = (page, name) => page.getByRole("button", { name, exact: true });
const calls = (page) =>
  page.evaluate(() => window.residentMembershipFixture.calls);

test("register while empty, reload, then assign and place in two confirmed operations", async ({
  page,
  baseURL,
}) => {
  const external = [];
  await page.route("**/*", (route) => {
    const origin = new URL(route.request().url()).origin;
    if (origin === baseURL) return route.continue();
    external.push(origin);
    return route.abort();
  });
  await page.goto(fixture);
  await residents(page);
  await button(page, "新しい住人を登録").click();
  const dialog = page.getByRole("dialog", { name: "新しい住人を登録" });
  await dialog.getByLabel("住人の名前").fill("登録試験");
  await dialog.getByLabel("住人の設定（SOUL）").fill("合成のSOUL");
  await expect(dialog.getByRole("checkbox")).toHaveCount(0);
  await dialog.getByRole("button", { name: /登録確定/ }).click();
  await expect(
    page.getByText("世界未所属 ／ 場未配置 ／ 未参加"),
  ).toBeVisible();
  const [registered] = await calls(page);
  expect(registered.command).toBe("save_managed_resident");
  expect(registered.args.definition).not.toHaveProperty("worldId");
  await page.goto(fixture + "&withWorld");
  await residents(page);
  await expect(page.getByRole("heading", { name: "登録試験" })).toBeVisible();
  await button(page, "所属・配置を変更").click();
  const location = page.getByRole("dialog", { name: "登録試験の所属・配置" });
  await location
    .getByLabel("変更内容")
    .selectOption({ label: "所属する世界を「庭の世界」にする" });
  await page.keyboard.press("Escape");
  expect(await calls(page)).toEqual([]);
  await button(page, "所属・配置を変更").click();
  await location
    .getByLabel("変更内容")
    .selectOption({ label: "所属する世界を「庭の世界」にする" });
  await button(location, "変更を確定").click();
  await expect(page.getByText("庭の世界 ／ 場未配置 ／ 未参加")).toBeVisible();
  await expect(button(page, "場に招く")).toBeDisabled();
  await button(page, "所属・配置を変更").click();
  await location
    .getByLabel("変更内容")
    .selectOption({ label: "「庭」に配置する" });
  await button(location, "変更を確定").click();
  await expect(page.getByText("庭の世界 ／ 庭 ／ 招待待ち")).toBeVisible();
  await button(page, "所属・配置を変更").click();
  await location
    .getByLabel("変更内容")
    .selectOption({ label: "世界との所属を解除する" });
  await button(location, "変更を確定").click();
  await expect(
    page.getByText("世界未所属 ／ 場未配置 ／ 未参加"),
  ).toBeVisible();
  const changes = await calls(page);
  expect(changes.map(({ command }) => command)).toEqual([
    "change_resident_membership",
    "change_resident_membership",
    "change_resident_membership",
  ]);
  expect(
    changes.map(({ args }) => [args.id, args.revision, args.change.kind]),
  ).toEqual([
    [registered.args.definition.id, 1, "World"],
    [registered.args.definition.id, 2, "Place"],
    [registered.args.definition.id, 3, "Unassign"],
  ]);
  await page.reload();
  await residents(page);
  await expect(page.getByRole("heading", { name: "登録試験" })).toBeVisible();
  await expect(
    page.getByText("世界未所属 ／ 場未配置 ／ 未参加"),
  ).toBeVisible();
  expect(external).toEqual([]);
});

test("world set imports a definition into empty storage as an unaffiliated resident", async ({
  page,
}) => {
  await page.goto(fixture);
  await button(page, "設定").click();
  await button(
    page.getByRole("navigation", { name: "設定の目次" }),
    "インポート・エクスポート",
  ).click();
  await button(page, "ワールドセットを取り込む").click();
  const dialog = page.getByRole("dialog", {
    name: "ワールドセットを取り込む",
  });
  await button(dialog, "取り込む ZIP ファイルを選ぶ").click();
  await dialog.getByRole("checkbox", { name: /ファイルの住人/ }).check();
  await button(dialog, "取り込み内容を確認").click();
  await expect(
    dialog.getByRole("heading", { name: "取り込み内容の確認" }),
  ).toBeVisible();
  await button(dialog, "取り込みを確定").click();
  await expect(
    dialog.getByRole("region", { name: "取り込み結果" }),
  ).toBeVisible();
  await page.keyboard.press("Escape");
  await residents(page);
  await expect(
    page.getByRole("heading", { name: "ファイルの住人" }),
  ).toBeVisible();
  await expect(
    page.getByText("世界未所属 ／ 場未配置 ／ 未参加"),
  ).toBeVisible();
  const [preview, review, accepted] = await calls(page);
  expect(preview).toMatchObject({
    command: "preview_world_set_import",
    args: { operationContext: expect.any(Object) },
  });
  expect(review).toMatchObject({
    command: "review_world_set_import",
    args: {
      selection: { definitions: ["resident-1"], memory: [] },
      additionalCopy: false,
    },
  });
  expect(accepted).toMatchObject({
    command: "accept_world_set",
    args: { previewId: "fixture-review" },
  });
});

test("preparation guides an unplaced resident to explicit placement", async ({
  page,
  baseURL,
}) => {
  await page.route("**/*", (route) =>
    new URL(route.request().url()).origin === baseURL
      ? route.continue()
      : route.abort(),
  );
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=onboarding-models&journey",
  );
  await page.waitForFunction(() => Boolean(window.onboardingSnapshot));
  const { residentName, placeName } = await page.evaluate(() => {
    const snapshot = window.onboardingSnapshot;
    const { world, place, profiles, agents } = snapshot.catalog;
    const [definition] = agents;
    definition.modelProfileId = profiles[0].id;
    snapshot.lifecycle = "Stopped";
    snapshot.runIntent = false;
    snapshot.modelPreparation = [
      { profileId: profiles[0].id, status: "Ready" },
    ];
    snapshot.setupResidents = [];
    snapshot.observationWorlds = [
      {
        ...world,
        selectedPlaceId: place.id,
        places: [{ ...place, participants: [] }],
      },
    ];
    snapshot.managedResidents = [
      {
        definition,
        worldId: world.id,
        placeId: null,
        present: false,
        assessmentState: "Assessed",
      },
    ];
    snapshot.residents = [
      {
        id: definition.id,
        placeId: null,
        assessmentState: "Assessed",
        memoryAssessmentState: "Assessed",
        gauge: { label: "評価済み", ratio: null },
      },
    ];
    document.dispatchEvent(new Event("visibilitychange"));
    return { residentName: definition.name, placeName: place.name };
  });
  await button(page, "観察をはじめる準備").click();
  const preparation = page.getByRole("region", { name: "観察をはじめる準備" });
  await expect(preparation.getByText(/場未配置/)).toBeVisible();
  await expect(button(preparation, "場に招く")).toHaveCount(0);
  await button(preparation, "場に配置する").click();
  const dialog = page.getByRole("dialog", {
    name: `${residentName}の所属・配置`,
  });
  await expect(dialog).toBeVisible();
  await dialog
    .getByLabel("変更内容")
    .selectOption({ label: `「${placeName}」に配置する` });
  await expect(button(dialog, "変更を確定")).toBeEnabled();
  await page.keyboard.press("Escape");
  expect(
    await page.evaluate(() =>
      window.onboardingCalls.map(({ command }) => command),
    ),
  ).not.toContain("change_resident_membership");
});

test("a new stamina assessment in the current world requires explicit confirmation", async ({
  page,
  baseURL,
}) => {
  await page.route("**/*", (route) =>
    new URL(route.request().url()).origin === baseURL
      ? route.continue()
      : route.abort(),
  );
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=onboarding-models&journey",
  );
  await page.waitForFunction(() => Boolean(window.onboardingSnapshot));
  const { id, name } = await page.evaluate(() => {
    const snapshot = window.onboardingSnapshot;
    const [agent] = snapshot.catalog.agents;
    snapshot.modelPreparation[1].status = "Ready";
    snapshot.residents[0].placeId = snapshot.catalog.place.id;
    snapshot.residents[0].assessmentExecutionId = null;
    document.dispatchEvent(new Event("visibilitychange"));
    return { id: agent.id, name: agent.name };
  });
  const assessmentCalls = () =>
    page.evaluate(() =>
      window.onboardingCalls.filter(
        ({ command }) => command === "assess_stamina",
      ),
    );
  await button(page, "観察をはじめる準備").click();
  const preparation = page.getByRole("region", { name: "観察をはじめる準備" });
  await expect(button(preparation, "持続力評価の復旧へ")).toHaveCount(0);
  await button(preparation, "持続力を評価").click();
  const dialog = page.getByRole("dialog", { name: `${name}の持続力を評価` });
  await expect(dialog).toBeVisible();
  await expect(
    dialog.getByText(/本人の設定（SOUL）を上記の接続先へ1回送ります/),
  ).toBeVisible();
  expect(await assessmentCalls()).toEqual([]);
  await button(dialog, "1回だけ評価する").click();
  await expect
    .poll(assessmentCalls)
    .toMatchObject([{ command: "assess_stamina", args: { agentId: id } }]);
});

test("preparation and the resident card explain a prior-world stamina interruption", async ({
  page,
  baseURL,
}) => {
  await page.route("**/*", (route) =>
    new URL(route.request().url()).origin === baseURL
      ? route.continue()
      : route.abort(),
  );
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=onboarding-models&journey",
  );
  await page.waitForFunction(() => Boolean(window.onboardingSnapshot));
  await page.evaluate(() => {
    const snapshot = window.onboardingSnapshot;
    snapshot.modelPreparation[1].status = "Ready";
    Object.assign(snapshot.residents[0], {
      placeId: null,
      canAssess: false,
      assessmentExecutionId: null,
      assessmentBlockReason: "InterruptedInPreviousWorld",
    });
    document.dispatchEvent(new Event("visibilitychange"));
  });
  const reason =
    /前の世界で持続力評価の通信が中断したため、移住先での新規評価は利用できません/;
  await button(page, "観察をはじめる準備").click();
  const preparation = page.getByRole("region", { name: "観察をはじめる準備" });
  await expect(preparation.getByText(reason)).toBeVisible();
  await expect(button(preparation, "持続力を評価")).toHaveCount(0);
  await expect(button(preparation, "持続力評価の復旧へ")).toHaveCount(0);
  await residents(page);
  await expect(page.getByText(reason)).toBeVisible();
  await expect(button(page, "準備を進める")).toHaveCount(0);
  await expect(button(page, "持続力評価の復旧へ")).toHaveCount(0);
  expect(await page.evaluate(() => window.onboardingCalls)).toEqual([]);
});
