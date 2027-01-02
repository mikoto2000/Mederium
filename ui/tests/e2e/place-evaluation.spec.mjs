import { expect, test } from "@playwright/test";

const button = (root, name) => root.getByRole("button", { name, exact: true });
const status = (root) => root.getByRole("region", { name: "この場の評価状況" });
const row = (root, name) => root.getByRole("article", { name, exact: true });
const calls = (page) => page.evaluate(() => window.placeEvaluation.calls);

async function update(page, change) {
  await page.evaluate(change);
  await page.evaluate(() =>
    document.dispatchEvent(new Event("visibilitychange")),
  );
}

test.beforeEach(async ({ context, baseURL, page }) => {
  await context.route("**/*", (route) =>
    new URL(route.request().url()).origin === baseURL
      ? route.continue()
      : route.abort(),
  );
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=place-evaluation");
});

test("both normal entry points show the two independent evaluations for the applied place", async ({
  page,
}) => {
  const open = button(page, "この場の評価状況");
  await open.click();
  const observation = page.getByRole("dialog", { name: "観察の準備を確認" });
  const guide = status(observation);
  await expect(guide).toContainText("庭の世界");
  await expect(guide).not.toContainText(
    /別の場の住人|未配置の住人|未所属の住人|他世界/,
  );
  const states = [
    ["同名（1）", "参加中", "評価済み", "評価済み"],
    ["同名（2）", "配置済み・未参加", "評価済み", "未評価"],
    ["記憶のみ済み", "配置済み・未参加", "未評価", "評価済み"],
    ["両方これから", "配置済み・未参加", "未評価", "未評価"],
  ];
  async function expectRows(region) {
    for (const [name, participation, stamina, memory] of states) {
      const resident = row(region, name);
      await expect(resident).toContainText(participation);
      await expect(
        resident.getByText(`持続力：${stamina}`, { exact: true }),
      ).toBeVisible();
      await expect(
        resident.getByText(`記憶特性：${memory}`, { exact: true }),
      ).toBeVisible();
    }
  }
  await expectRows(guide);
  await expect(row(guide, "状態が不明")).toContainText(
    "持続力：確認できません",
  );
  await expect(row(guide, "状態が不明")).toContainText(
    "記憶特性：確認できません",
  );
  await expect(row(guide, "状態が不明")).toContainText("参照先なし");
  await expect(row(guide, "両方これから")).toContainText(
    "既定のモデルを使う：架空の評価接続 · 評価モデル",
  );
  await expect(row(guide, "設定を変更中")).toContainText("反映待ち");
  await expect(row(guide, "実行中の住人")).toContainText("持続力：評価中");
  await expect(row(guide, "前回は失敗")).toContainText("評価は失敗で確定");
  await expect(row(guide, "前回は失敗")).toContainText("暫定容量を使用中");
  await expect(row(guide, "前の結果を保持")).toContainText(
    "記憶特性：評価済み",
  );
  await expect(row(guide, "前の結果を保持")).toContainText("利用実績が未確定");
  await expect(row(guide, "精算を確認する住人")).toContainText("精算待ち");
  await expect(row(guide, "精算済みの住人")).toContainText(
    "精算済み・今回の容量は未確定",
  );
  await expect(row(guide, "前の世界で中断")).toContainText(
    "前の世界で持続力評価の通信が中断",
  );
  await expect(guide).not.toContainText(
    /FIXTURE_PRIVATE|older-unknown|pending-settlement/,
  );
  await page.keyboard.press("Escape");
  await expect(open).toBeFocused();
  await button(page, "観察をはじめる準備").click();
  const wizard = page.getByRole("region", { name: "観察をはじめる準備" });
  await expectRows(status(wizard));
  await expect(status(wizard)).not.toContainText(
    /別の場の住人|未配置の住人|未所属の住人|他世界/,
  );
  await expect(wizard.getByText(/未配置の住人 · 場未配置/)).toBeVisible();
  await expect(wizard.getByText(/未所属の住人 · 世界未所属/)).toBeVisible();
  await expect(
    wizard.getByText(/別の場の住人 · 別の場に配置済み/),
  ).toBeVisible();
  await button(page, "観察").click();
  await expect(open).toBeVisible();
  expect(await calls(page)).toEqual([]);
});

test("missing reads, a failed refresh, a confirmed empty place and no selected place differ", async ({
  page,
}) => {
  await update(page, () => {
    window.placeEvaluation.snapshot.startPreparation = ["ParticipantsUnready"];
  });
  await button(page, "準備を確認").click();
  const guide = status(page.getByRole("dialog"));
  await expect(row(guide, "同名（1）")).toBeVisible();
  await update(page, () => {
    window.placeEvaluation.failRead = true;
  });
  await expect(guide).toContainText("最新の評価状況を取得できません");
  await expect(guide.getByRole("article")).toHaveCount(0);
  await update(page, () => {
    window.placeEvaluation.failRead = false;
    delete window.placeEvaluation.snapshot.managedResidents;
  });
  await expect(guide).toContainText("配置された住人を確認できません");
  await update(page, () => {
    window.placeEvaluation.snapshot.managedResidents = [];
  });
  await expect(guide).toContainText("この場に配置された住人はいません");
  await update(page, () => {
    window.placeEvaluation.snapshot.catalog.place = null;
  });
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await button(page, "準備を確認").click();
  await expect(status(page)).toContainText("観察する場を選んでください");
  expect(await calls(page)).toEqual([]);
});

test("evaluation and preparation open the saved resident and connection settings without a write", async ({
  page,
}) => {
  const open = button(page, "この場の評価状況");
  await open.click();
  await button(row(status(page), "同名（2）"), "住人の設定を確認").click();
  const resident = page.getByRole("dialog", {
    name: "同名（2）の設定",
    exact: true,
  });
  await expect(resident).toContainText(
    "個別設定済み：架空の評価接続 · 評価モデル",
  );
  await expect(resident.getByLabel("会話に使うモデル")).toHaveValue(
    "evaluation-profile",
  );
  await button(resident, "同名（2）の設定を閉じる").click();
  await expect(open).toBeVisible();

  await update(page, () => {
    const { snapshot } = window.placeEvaluation;
    snapshot.catalog.profiles = [];
    snapshot.editingCatalog.profiles = [];
  });
  await button(page, "観察をはじめる準備").click();
  const guide = page.getByRole("region", { name: "観察をはじめる準備" });
  await button(guide, "接続先を編集").click();
  const editor = page.getByRole("dialog", {
    name: "架空の評価接続の設定",
    exact: true,
  });
  await expect(editor.getByLabel("送信先のAPI URL")).toHaveValue(
    "https://fixture.invalid/v1",
  );
  await editor.getByLabel("接続名").fill("保存していない接続名");
  await button(editor, "架空の評価接続の設定を閉じる").click();
  await expect(
    guide.getByRole("heading", { name: "観察をはじめる準備" }),
  ).toBeFocused();
  await expect(guide).not.toContainText("保存していない接続名");
  expect(await calls(page)).toEqual([]);
});

test("the evaluation guide can review the saved route without approving it", async ({
  page,
}) => {
  await update(page, () => {
    const { snapshot } = window.placeEvaluation;
    const [connection] = snapshot.catalog.connections;
    connection.url = "http://evaluation.fixture.invalid/v1";
    connection.authMode = "bearer";
    snapshot.connectionDiscovery = [
      {
        connectionId: connection.id,
        connectionRevision: connection.revision,
        approvalRevision: null,
      },
    ];
    snapshot.modelPreparation[0].status = "ApproveRoute";
  });
  const open = button(page, "この場の評価状況");
  await open.click();
  await button(row(status(page), "同名（2）"), "送信先を承認").click();
  const approval = page.getByRole("dialog", {
    name: "送信先を承認",
    exact: true,
  });
  await expect(approval).toBeVisible();
  expect(await calls(page)).toEqual([]);
  await button(approval, "現在の経路を確認").click();
  await expect(
    approval.getByText("HTTP（暗号化なし）", { exact: true }),
  ).toBeVisible();
  await expect(
    approval.getByText("APIキー認証", { exact: true }),
  ).toBeVisible();
  const keyConsent = approval.getByRole("checkbox", {
    name: "この接続専用の制限付きAPIキーを平文で送信することに同意する",
  });
  const approvePlaintext = approval.getByRole("button", {
    name: "平文送信を承認",
  });
  await expect(
    approval.getByRole("combobox", { name: "平文送信" }),
  ).toHaveCount(0);
  await expect(keyConsent).not.toBeChecked();
  await expect(approvePlaintext).toBeDisabled();
  await expect(keyConsent).toHaveAccessibleDescription(/本文.*APIキー/);
  await keyConsent.check();
  await expect(approvePlaintext).toBeEnabled();
  await button(approval, "送信先を承認を閉じる").click();
  await expect(open).toBeVisible();
  await expect(approval).toHaveCount(0);
  expect(await calls(page)).toEqual([
    {
      command: "review_connection_route",
      args: {
        connectionId: "evaluation-connection",
        connectionRevision: 1,
        networkInterface: null,
      },
    },
  ]);
});

test("individual confirmation, cancellation and a read-only retry keep their original IPC boundaries", async ({
  page,
}) => {
  await button(page, "この場の評価状況").click();
  const openStamina = () =>
    button(row(status(page), "記憶のみ済み"), "持続力の評価を確認").click();
  await openStamina();
  let dialog = page.getByRole("dialog", { name: "記憶のみ済みの持続力を評価" });
  await expect(dialog).toContainText(/架空の評価接続/);
  await expect(dialog).toContainText(/本人の設定（SOUL）.*料金/);
  await expect(dialog).not.toContainText("FIXTURE_PRIVATE_SOUL");
  await page.keyboard.press("Escape");
  await expect(button(page, "この場の評価状況")).toBeVisible();
  expect(await calls(page)).toEqual([]);
  await button(page, "この場の評価状況").click();
  await openStamina();
  await page.evaluate(() => {
    window.placeEvaluation.failAfterAssessment = true;
  });
  await button(dialog, "1回だけ評価する").click();
  const retry = button(dialog, "状態を読み込み直す");
  await expect(retry).toBeVisible();
  await page.evaluate(() => {
    window.placeEvaluation.failRead = false;
  });
  await retry.click();
  await button(page, "この場の評価状況").click();
  await expect(row(status(page), "記憶のみ済み")).toContainText(
    "持続力：評価済み",
  );

  await button(row(status(page), "同名（2）"), "記憶特性の評価を確認").click();
  dialog = page.getByRole("dialog", { name: "同名（2）の記憶特性を評価" });
  await expect(dialog).toContainText(/本人の設定（SOUL）.*料金/);
  await button(dialog, "送信先を確認して評価する").click();
  await button(page, "この場の評価状況").click();
  await expect(row(status(page), "同名（2）")).toContainText(
    "記憶特性：評価済み",
  );
  await button(
    row(status(page), "前の結果を保持"),
    "記憶特性評価の復旧へ",
  ).click();
  await expect(
    page.getByRole("dialog", { name: "利用実績を確認" }),
  ).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(button(page, "この場の評価状況")).toBeVisible();

  expect(
    (await calls(page)).map(({ command, args }) => [
      command,
      args.agentId,
      args.consent?.assessmentRevision,
    ]),
  ).toEqual([
    ["assess_stamina", "memory", undefined],
    ["assess_memory_traits", "stamina", "revision-stamina"],
  ]);
});

test("keyboard can open and close the narrow view and reach the existing stop request", async ({
  page,
}) => {
  await page.setViewportSize({ width: 390, height: 710 });
  const open = button(page, "この場の評価状況");
  await open.focus();
  await page.keyboard.press("Enter");
  const summary = page.getByRole("dialog", { name: "観察の準備を確認" });
  await expect(status(summary)).toBeVisible();
  expect(
    await summary.evaluate((node) => node.scrollWidth <= node.clientWidth + 2),
  ).toBe(true);
  await page.keyboard.press("Escape");
  await expect(open).toBeFocused();
  await page.keyboard.press("Enter");
  await button(
    row(status(summary), "記憶のみ済み"),
    "持続力の評価を確認",
  ).click();
  const dialog = page.getByRole("dialog", {
    name: "記憶のみ済みの持続力を評価",
  });
  await page.evaluate(() => {
    window.placeEvaluation.holdStamina = true;
  });
  await button(dialog, "1回だけ評価する").click();
  const stop = button(dialog, "処理の停止を要求");
  await expect(stop).toBeEnabled();
  await expect.poll(async () => (await calls(page)).length).toBe(1);
  for (
    let tabs = 0;
    tabs < 4 &&
    !(await stop.evaluate((node) => node === document.activeElement));
    tabs++
  ) {
    await page.keyboard.press("Tab");
  }
  await expect(stop).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(dialog.getByRole("status")).toContainText("停止を要求しました");
  await expect(button(dialog, "1回だけ評価する")).toBeDisabled();
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  await expect(page.getByText(/停止を要求しました/)).toHaveCount(0);
  await open.click();
  await expect(row(status(summary), "記憶のみ済み")).toContainText(
    "利用実績が未確定",
  );
  expect(
    (await calls(page)).map(({ command, args }) => [command, args.action]),
  ).toEqual([
    ["assess_stamina", undefined],
    ["simulation_control", "Stop"],
  ]);
});

for (const fromObservation of [true, false]) {
  test(`unlisted evaluation usage stays unconfirmed and returns to ${fromObservation ? "observation" : "preparation"}`, async ({
    page,
  }) => {
    const name = fromObservation ? "前の結果を保持" : "精算を確認する住人";
    await page.evaluate((fromObservation) => {
      const fixture = window.placeEvaluation;
      const { snapshot } = fixture;
      fixture.usageReviewRecords = snapshot.accountingExecutions;
      // The latest snapshot is narrower than the paged usage review.
      snapshot.accountingExecutions = [];
      snapshot.catalog.world.name = "明細確認の庭";
      for (const resident of snapshot.residents)
        resident.assessmentExecutionId = null;
      if (!fromObservation) {
        const target = snapshot.residents.find(({ id }) => id === "settlement");
        delete target.memoryAssessmentExecutionId;
        snapshot.accountingExecutions = [
          {
            ...fixture.usageReviewRecords.find(
              ({ executionId }) => executionId === "pending-settlement",
            ),
            executionId: "unrelated-pending",
          },
        ];
      }
      document.dispatchEvent(new Event("visibilitychange"));
    }, fromObservation);

    const entry = button(
      page,
      fromObservation ? "この場の評価状況" : "観察をはじめる準備",
    );
    await entry.click();
    await expect(status(page)).toContainText("明細確認の庭");
    await button(
      row(status(page), name),
      fromObservation ? "記憶特性評価の復旧へ" : "記憶特性評価の精算へ",
    ).click();
    const recovery = page.getByRole("region", { name: "復旧" });
    await expect(recovery).toContainText(
      "対象の利用実績の明細を確認できません",
    );
    await expect(recovery).not.toContainText("復旧が必要な処理はありません");
    await expect(page.getByRole("dialog")).toHaveCount(0);

    const back = button(page, fromObservation ? "観察に戻る" : "準備に戻る");
    await expect(back).toBeVisible();
    await button(recovery, "利用量で未確定の明細を確認").click();
    await expect(back).toBeVisible();
    await page.getByText("未確定・精算待ちの明細", { exact: true }).click();
    const table = page.getByRole("table", { name: "確認が必要な利用" });
    await expect(
      table.getByText("架空の評価接続", { exact: false }).first(),
    ).toBeVisible();
    await expect(page.getByRole("dialog")).toHaveCount(0);
    const countReads = () =>
      page.evaluate(() => window.placeEvaluation.usageReviewReads.length);
    const before = await countReads();
    await button(page, "明細を更新").click();
    await expect.poll(countReads).toBeGreaterThan(before);
    await back.click();
    if (fromObservation) await expect(entry).toBeVisible();
    else await expect(status(page)).toBeVisible();
    expect(await calls(page)).toEqual([]);
  });
}

test("browsing a different garden place leaves the evaluation scope until explicit selection", async ({
  page,
}) => {
  await button(page, "箱庭").click();
  const tree = page.getByRole("complementary", { name: "世界と場" });
  await button(tree, "別の場").click();
  const observePlace = button(page, "この場を観察する");
  await expect(observePlace).toBeEnabled();
  await button(page, "観察をはじめる準備").click();
  await expect(row(status(page), "同名（1）")).toBeVisible();
  await expect(row(status(page), "別の場の住人")).toHaveCount(0);
  expect(await calls(page)).toEqual([]);

  await button(page, "箱庭").click();
  await button(tree, "別の場").click();
  await observePlace.click();
  await button(page, "この場の評価状況").click();
  await expect(row(status(page), "別の場の住人")).toBeVisible();
  await expect(status(page).getByRole("article")).toHaveCount(1);
  await expect(row(status(page), "同名（1）")).toHaveCount(0);
  await page.keyboard.press("Escape");
  expect(
    (await calls(page)).map(({ command, args }) => [
      command,
      args.destination.worldId,
      args.destination.placeId,
    ]),
  ).toEqual([
    [
      "select_observation_scope",
      "11111111-1111-4111-8111-111111111111",
      "other-place",
    ],
  ]);
});

test("garden tree browsing and resident placement previews keep evaluation on the observed place", async ({
  page,
}) => {
  await page.setViewportSize({ width: 390, height: 710 });
  const original = await page.evaluate(() => {
    const { world, place } = window.placeEvaluation.snapshot.catalog;
    return [world.id, place.id];
  });
  const navigation = page.getByRole("navigation", { name: "画面の切り替え" });
  await button(navigation, "箱庭").click();
  const garden = page.getByRole("complementary", { name: "世界と場" });
  await button(garden, "別の場").click();
  await garden
    .getByRole("button", { name: /別の場の配置済み住人を全員表示/ })
    .press("Enter");
  const roster = garden.getByRole("region", {
    name: "別の場の配置済み住人一覧",
  });
  await expect(roster).toContainText("別の場の住人");
  await expect(roster).not.toContainText("記憶のみ済み");
  await page.keyboard.press("Escape");
  await expect(roster).toBeHidden();

  await button(page.locator(".garden-detail"), "住人を見る").click();
  const scoped = page.getByRole("region", { name: "選んだ対象の住人" });
  await expect(scoped).toContainText("別の場の住人");
  const cards = page.locator(".resident-cards");
  await expect(
    cards.getByRole("heading", { name: "未所属の住人" }),
  ).toHaveCount(0);
  await button(navigation, "住人").click();
  await expect(scoped).toHaveCount(0);
  await expect(
    cards.getByRole("heading", { name: "未所属の住人" }),
  ).toBeVisible();

  const resident = cards.getByRole("article").filter({
    has: page.getByRole("heading", { name: "別の場の住人", exact: true }),
  });
  await button(resident, "所属・配置を変更").click();
  const placement = page.getByRole("dialog", {
    name: "別の場の住人の所属・配置",
  });
  await button(placement, "空の場").click();
  await expect(button(placement, "変更を確定")).toBeEnabled();
  await page.keyboard.press("Escape");
  await expect(placement).toBeHidden();

  await button(navigation, "観察").click();
  const open = button(page, "この場の評価状況");
  await open.click();
  const summary = page.getByRole("dialog", { name: "観察の準備を確認" });
  await expect(row(status(summary), "記憶のみ済み")).toBeVisible();
  await expect(row(status(summary), "別の場の住人")).toHaveCount(0);
  await button(
    row(status(summary), "記憶のみ済み"),
    "持続力の評価を確認",
  ).click();
  const assessment = page.getByRole("dialog", {
    name: "記憶のみ済みの持続力を評価",
  });
  await expect(assessment).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(assessment).toBeHidden();
  await expect(open).toBeVisible();
  expect(await calls(page)).toEqual([]);
  expect(
    await page.evaluate(() => {
      const { world, place } = window.placeEvaluation.snapshot.catalog;
      return [world.id, place.id];
    }),
  ).toEqual(original);
});
