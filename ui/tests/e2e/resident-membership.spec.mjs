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
  await expect(page.getByText("登録済みの住人はいません。")).toBeVisible();
  await button(page, "新しい住人を登録").click();
  const dialog = page.getByRole("dialog", { name: "新しい住人を登録" });
  await dialog.getByLabel("住人の名前").fill("登録試験");
  await dialog.getByLabel("住人の設定（SOUL）").fill("合成のSOUL");
  await expect(dialog.getByRole("checkbox")).toHaveCount(0);
  await dialog.getByRole("button", { name: /登録確定/ }).click();
  const card = page.getByRole("article");
  for (const text of ["世界未所属", "場未配置", "未参加"]) {
    await expect(card.getByText(text, { exact: true })).toBeVisible();
  }
  const [registered] = await calls(page);
  expect(registered.command).toBe("save_managed_resident");
  expect(registered.args.definition).not.toHaveProperty("worldId");
  await page.goto(fixture + "&withWorld");
  await residents(page);
  await expect(page.getByRole("heading", { name: "登録試験" })).toBeVisible();
  await button(page, "所属・配置を変更").click();
  const location = page.getByRole("dialog", { name: "登録試験の所属・配置" });
  await button(location, "庭の世界").click();
  await page.keyboard.press("Escape");
  expect(await calls(page)).toEqual([]);
  await button(page, "所属・配置を変更").click();
  await button(location, "庭の世界").click();
  await button(location, "変更を確定").click();
  for (const text of ["庭の世界", "場未配置", "未参加"]) {
    await expect(card.getByText(text, { exact: true })).toBeVisible();
  }
  await expect(button(page, "場に招く")).toHaveCount(0);
  await button(page, "所属・配置を変更").click();
  await button(location, "庭").click();
  await button(location, "変更を確定").click();
  for (const text of ["庭の世界", "庭", "在席中"]) {
    await expect(card.getByText(text, { exact: true })).toBeVisible();
  }
  await button(page, "所属・配置を変更").click();
  await button(location, "世界との所属を解除する").click();
  await button(location, "変更を確定").click();
  await expect(
    page.getByRole("article").getByText("世界未所属", { exact: true }),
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
    page.getByRole("article").getByText("世界未所属", { exact: true }),
  ).toBeVisible();
  expect(external).toEqual([]);
});

test("saving an unaffiliated namesake closes settings and focuses that resident's opener", async ({
  page,
}) => {
  await page.addInitScript(() => {
    localStorage.setItem(
      "fixture-resident-membership",
      JSON.stringify(
        ["unassigned-first", "unassigned-second"].map((id) => ({
          definition: {
            id,
            name: "同じ名前",
            markdown: "合成のSOUL",
            modelProfileId: null,
            worldId: null,
            revision: 1,
          },
          worldId: null,
          placeId: null,
          present: false,
          assessmentState: "Pending",
        })),
      ),
    );
  });
  await page.goto(fixture);
  await residents(page);
  const cards = page.getByRole("article");
  const target = cards.filter({
    has: page.getByRole("heading", { name: "同じ名前（2）", exact: true }),
  });
  const opener = button(target, "設定を見る");
  await opener.click();
  const dialog = page.getByRole("dialog");
  await expect(dialog).toHaveAccessibleName("同じ名前（2）の設定");
  await dialog.getByLabel("住人の名前").fill("設定を保存した住人");
  await button(dialog, "住人の設定を保存").click();
  await expect(
    cards.getByRole("heading", { name: "設定を保存した住人", exact: true }),
  ).toBeVisible();
  expect(await calls(page)).toEqual([
    {
      command: "save_managed_resident",
      args: expect.objectContaining({
        definition: expect.objectContaining({
          id: "unassigned-second",
          name: "設定を保存した住人",
          revision: 1,
        }),
      }),
    },
  ]);
  const definitions = await page.evaluate(() =>
    window.residentMembershipFixture.snapshot.managedResidents.map(
      ({ definition }) => [definition.id, definition.name, definition.revision],
    ),
  );
  expect(definitions).toEqual([
    ["unassigned-first", "同じ名前", 1],
    ["unassigned-second", "設定を保存した住人", 2],
  ]);
  await expect(dialog).toBeHidden();
  await expect(
    button(
      cards.filter({
        has: page.getByRole("heading", {
          name: "設定を保存した住人",
          exact: true,
        }),
      }),
      "設定を見る",
    ),
  ).toBeFocused();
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
    page.getByRole("article").getByText("世界未所属", { exact: true }),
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
  await button(dialog, placeName).click();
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

const treeFixture = fixture + "&withWorld&withTree";
const worldId = "11111111-1111-4111-8111-111111111111";
const placeId = "22222222-2222-4222-8222-222222222222";
const treeWorld = "庭の世界";
const treePlace = "庭";

function fakeResident(
  id,
  name,
  {
    world = worldId,
    place = placeId,
    present = false,
    assessmentState = "Pending",
  } = {},
) {
  return {
    definition: {
      id,
      name,
      worldId: world,
      revision: 1,
      markdown: null,
      modelProfileId: null,
    },
    worldId: world,
    placeId: place,
    present,
    assessmentState,
  };
}

async function seedTree(page, entries) {
  await page.addInitScript((residents) => {
    if (localStorage.getItem("fixture-resident-membership") === null)
      localStorage.setItem(
        "fixture-resident-membership",
        JSON.stringify(residents),
      );
  }, entries);
  await page.goto(treeFixture);
}

const treeFixtureState = (page) =>
  page.evaluate(() => window.residentMembershipFixture.snapshot);
const membershipFor = (page, name) => {
  const card = page
    .locator(".resident-cards")
    .getByRole("article")
    .filter({
      has: page.getByRole("heading", { name, exact: true }),
    });
  return {
    opener: button(card, "所属・配置を変更"),
    dialog: page.getByRole("dialog", {
      name: name + "の所属・配置",
      exact: true,
    }),
  };
};

test("the three trees show scoped rosters, independent browsing and keyboard disclosure", async ({
  page,
}) => {
  await page.setViewportSize({ width: 640, height: 900 });
  await seedTree(page, [
    fakeResident("moving", "移動する住人", { present: true }),
    fakeResident("waiting", "同名の住人", { assessmentState: "Assessed" }),
    fakeResident("waiting-2", "同名の住人"),
    fakeResident("foreign-a", "別世界の住人", {
      world: "other-world",
      place: "other-place",
    }),
    fakeResident("mismatch", "親世界が異なる住人", {
      world: "other-world",
      place: placeId,
    }),
    ...Array.from({ length: 9 }, (_, index) =>
      fakeResident("extra-" + index, "待機住人" + index),
    ),
  ]);
  await page.evaluate(() => {
    document.documentElement.style.zoom = "2";
  });
  const observation = page.getByRole("region", {
    name: "世界と場",
    exact: true,
  });
  await button(observation, "世界と場を開く").click();
  await expect(
    observation.getByRole("img", { name: "移動する住人" }),
  ).toBeVisible();
  await expect(
    observation.getByRole("img", { name: /同名の住人/ }),
  ).toHaveCount(0);
  await button(page, "箱庭").click();
  const garden = page.getByRole("complementary", { name: "世界と場" });
  const gardenOverflow = garden.getByRole("button", {
    name: /庭（1）の配置済み住人を全員表示/,
  });
  await gardenOverflow.press("Enter");
  const gardenRoster = garden.getByRole("region", {
    name: "庭（1）の配置済み住人一覧",
  });
  await expect(gardenRoster).toContainText("同名の住人（1）");
  await expect(gardenRoster).toContainText("同名の住人（2）");
  await expect(gardenRoster).toContainText("持続力評価済み");
  await expect(gardenRoster).toContainText("配置済み・未参加");
  await expect(gardenRoster).toContainText("在席");
  await expect(gardenRoster).not.toContainText("親世界が異なる住人");
  await expect(gardenRoster).not.toContainText("別世界の住人");
  await page.keyboard.press("Escape");
  await expect(gardenRoster).toBeHidden();
  await expect(garden.getByText("配置済み0人")).toBeVisible();
  await button(garden, treeWorld + "（2）").click();
  await expect(page.locator(".garden-detail h3")).toContainText("（2）");
  await residents(page);
  const { opener, dialog } = membershipFor(page, "移動する住人");
  await opener.click();
  const branch = button(dialog, "場の一覧を開く — " + treeWorld + "（2）");
  await branch.press("Space");
  await button(dialog, treePlace).click();
  await expect(dialog.getByText(/変更候補.*庭の世界（2） ／ 庭/)).toBeVisible();
  await expect(button(dialog, "変更を確定")).toBeEnabled();
  const overflow = dialog.getByRole("button", {
    name: /庭（1）の配置済み住人を全員表示/,
  });
  await overflow.press("Enter");
  await expect(
    dialog.getByRole("region", { name: "庭（1）の配置済み住人一覧" }),
  ).toContainText("準備状況不明");
  await page.keyboard.press("Escape");
  await expect(dialog).toBeVisible();
  await expect(overflow).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(opener).toBeFocused();
  await residents(page);
  await opener.click();
  await expect(
    button(dialog, "場の一覧を閉じる — " + treeWorld + "（2）"),
  ).toBeVisible();
  await page.keyboard.press("Escape");
  await button(page, "観察").click();
  await expect(observation.locator('[aria-current="location"]')).toHaveText(
    "庭（1）",
  );
  expect((await treeFixtureState(page)).catalog.place.id).toBe(placeId);
  expect(await calls(page)).toEqual([]);
});

test("placement previews same-world moves, departure and removal using the exact IDs", async ({
  page,
}) => {
  await seedTree(page, [
    fakeResident("moving", "移動する住人", { present: true }),
  ]);
  await residents(page);
  const { opener, dialog } = membershipFor(page, "移動する住人");
  await opener.click();
  const confirm = button(dialog, "変更を確定");
  await button(dialog, "庭（1）").click();
  await expect(confirm).toBeDisabled();
  await button(dialog, "庭（2）").click();
  await expect(dialog.getByText(/変更候補.*庭（2）/)).toBeVisible();
  await expect(dialog.getByText(/現在の場から退出/)).toBeVisible();
  expect(await calls(page)).toEqual([]);
  await confirm.click();
  await expect(dialog).toBeHidden();
  const movedCard = page.getByRole("article").filter({
    has: page.getByRole("heading", { name: "移動する住人", exact: true }),
  });
  await expect(movedCard.getByText("庭（2）", { exact: true })).toBeVisible();
  await expect(movedCard.getByText("在席中", { exact: true })).toBeVisible();
  await opener.click();
  await button(dialog, treeWorld + "（1）").click();
  await expect(dialog.getByText(/変更候補.*場未配置/)).toBeVisible();
  await confirm.click();
  await expect(dialog).toBeHidden();
  expect(await calls(page)).toMatchObject([
    {
      command: "change_resident_membership",
      args: {
        id: "moving",
        revision: 1,
        operationContext: expect.any(Object),
        change: {
          kind: "Place",
          destination: {
            worldId,
            worldRevision: 1,
            placeId: "second-place",
            placeRevision: 3,
          },
        },
      },
    },
    {
      command: "change_resident_membership",
      args: { id: "moving", revision: 2, change: { kind: "Unplace" } },
    },
  ]);
  expect(await treeFixtureState(page)).toMatchObject({
    catalog: { place: { id: placeId } },
    managedResidents: [{ worldId, placeId: null, present: false }],
  });
});

test("placement blocks a removed or changed destination and an active lifecycle", async ({
  page,
}) => {
  await seedTree(page, [fakeResident("moving", "移動する住人")]);
  await residents(page);
  const { opener, dialog } = membershipFor(page, "移動する住人");
  const choose = () => button(dialog, "庭（2）").click();
  const confirm = button(dialog, "変更を確定");
  await opener.click();
  await choose();
  await page.evaluate(
    () =>
      window.residentMembershipFixture.snapshot.observationWorlds[0].places[1]
        .revision++,
  );
  await expect(confirm).toBeDisabled();
  await page.keyboard.press("Escape");
  await opener.click();
  await choose();
  await page.evaluate(() =>
    window.residentMembershipFixture.snapshot.observationWorlds[0].places.pop(),
  );
  await expect(confirm).toBeDisabled();
  await page.evaluate(() => {
    window.residentMembershipFixture.snapshot.lifecycle = "Running";
  });
  await expect(
    dialog.getByText(/観察を停止すると所属・配置を変更/),
  ).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(opener).toBeDisabled();
  expect(await calls(page)).toEqual([]);
});

test("a delayed membership save is sent once and readback recovery only retries the snapshot", async ({
  page,
}) => {
  await seedTree(page, [fakeResident("moving", "移動する住人")]);
  await residents(page);
  const { opener, dialog } = membershipFor(page, "移動する住人");
  await opener.click();
  await button(dialog, "庭（2）").click();
  await page.evaluate(() => {
    const fixture = window.residentMembershipFixture;
    fixture.holdChange();
    fixture.failReadAfterChange = true;
  });
  const confirm = button(dialog, "変更を確定");
  await confirm.click();
  await expect.poll(() => calls(page)).toHaveLength(1);
  await expect(confirm).toBeDisabled();
  await page.evaluate(() => window.residentMembershipFixture.release());
  await expect(dialog.getByText(/操作は受け付けました/)).toBeVisible();
  await button(dialog, "状態を読み込み直す").click();
  await expect(dialog).toBeHidden();
  expect(await calls(page)).toHaveLength(1);
  expect(await treeFixtureState(page)).toMatchObject({
    managedResidents: [{ placeId: "second-place", present: true }],
  });
});

test("garden roster distinguishes missing or unreadable data from zero and updates without writes", async ({
  page,
}) => {
  await seedTree(page, [fakeResident("waiting", "待機中の住人")]);
  await button(page, "箱庭").click();
  const garden = page.getByRole("complementary", { name: "世界と場" });
  const more = garden.getByRole("button", {
    name: /庭（1）の配置済み住人を全員表示/,
  });
  const roster = garden.getByRole("region", {
    name: "庭（1）の配置済み住人一覧",
  });
  await more.press("Enter");
  await expect(roster).toContainText("持続力未評価");
  await page.evaluate(() => {
    window.residentMembershipFixture.snapshot.managedResidents[0].assessmentState =
      "Assessed";
  });
  await expect(roster).toContainText("持続力評価済み");
  await page.evaluate(() => {
    window.residentMembershipFixture.failRead = true;
  });
  await expect(garden.getByText("配置済み住人を確認できません")).toHaveCount(2);
  await expect(button(garden, "庭（1）")).toBeFocused();
  await expect(garden.getByText("配置済み0人")).toBeVisible();
  await page.evaluate(() => {
    delete window.residentMembershipFixture.snapshot.managedResidents;
  });
  await expect(garden.getByText("配置済み住人を確認できません")).toHaveCount(2);
  await expect(garden.getByText("配置済み0人")).toHaveCount(0);
  expect(await calls(page)).toEqual([]);
});

for (const width of [390, 500]) {
  for (const surface of ["garden", "membership"]) {
    test(`the ${surface} roster stays inside ${width}×900 at 200% and scrolls to its last resident`, async ({
      page,
      baseURL,
    }) => {
      await page.route("**/*", (route) =>
        new URL(route.request().url()).origin === baseURL
          ? route.continue()
          : route.abort(),
      );
      await page.setViewportSize({ width, height: 900 });
      const lastName = "一覧の最後の住人";
      await seedTree(page, [
        fakeResident("moving", "移動する住人"),
        ...Array.from({ length: 24 }, (_, index) =>
          fakeResident("extra-" + index, "配置済み住人" + index),
        ),
        fakeResident("last", lastName),
      ]);
      await page.evaluate(() => {
        document.documentElement.style.zoom = "2";
      });

      const { opener, dialog } = membershipFor(page, "移動する住人");
      let view;
      if (surface === "garden") {
        await button(page, "箱庭").click();
        view = page.getByRole("complementary", { name: "世界と場" });
      } else {
        await residents(page);
        await opener.click();
        view = dialog;
      }

      const badge = view.getByRole("button", {
        name: /庭（1）の配置済み住人を全員表示/,
      });
      await badge.press("Enter");
      const panel = view.getByRole("region", {
        name: "庭（1）の配置済み住人一覧",
      });
      await expect(panel).toBeVisible();
      const outsideViewport = () =>
        panel.evaluate((element) => {
          const { left, right, top, bottom } = element.getBoundingClientRect();
          const viewport = window.visualViewport;
          return {
            left: Math.max(0, Math.round((viewport?.offsetLeft ?? 0) - left)),
            right: Math.max(
              0,
              Math.round(
                right -
                  ((viewport?.offsetLeft ?? 0) +
                    (viewport?.width ?? innerWidth)),
              ),
            ),
            top: Math.max(0, Math.round((viewport?.offsetTop ?? 0) - top)),
            bottom: Math.max(
              0,
              Math.round(
                bottom -
                  ((viewport?.offsetTop ?? 0) +
                    (viewport?.height ?? innerHeight)),
              ),
            ),
          };
        });
      const inside = { left: 0, right: 0, top: 0, bottom: 0 };
      await expect.poll(outsideViewport).toEqual(inside);
      expect(
        await panel.evaluate(
          (element) => element.scrollHeight - element.clientHeight,
        ),
      ).toBeGreaterThan(0);
      await page.keyboard.press("Tab");
      await expect(panel).toBeFocused();
      await page.keyboard.press("End");
      const last = panel.getByRole("listitem").last();
      await expect(last).toContainText(lastName);
      await expect(last).toBeInViewport({ ratio: 0.95 });
      await expect.poll(outsideViewport).toEqual(inside);
      await page.keyboard.press("Escape");
      await expect(badge).toBeFocused();
      await expect(panel).toBeHidden();
      expect(await calls(page)).toEqual([]);
    });
  }
}
