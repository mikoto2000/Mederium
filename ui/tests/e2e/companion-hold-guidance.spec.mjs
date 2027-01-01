import { expect, test } from "@playwright/test";

const profileId = "88888888-8888-4888-8888-888888888888";
const connectionId = "77777777-7777-4777-8777-777777777777";
const cases = [
  { mode: "chat", approved: false, reason: "Transport" },
  { mode: "diary", approved: false, reason: null },
  { mode: "chat", approved: true, reason: "RecoveredUnknown" },
  { mode: "diary", approved: true, reason: "sensitive fixture detail" },
];

for (const { mode, approved, reason } of cases) {
  test(
    mode +
      (approved ? " / standing approval" : " / individual review") +
      " opens only the held model",
    async ({ page, context, baseURL }) => {
      const remote = [];
      await context.route("**/*", (route) => {
        if (new URL(route.request().url()).origin === baseURL)
          return route.continue();
        remote.push(route.request().url());
        return route.abort();
      });
      await page.addInitScript(
        ({ modelProfileId }) => {
          sessionStorage.setItem(
            "synthetic-companion-profile",
            JSON.stringify({
              name: "監視文鳥",
              soul: "合成プロフィール",
              memoryBytes: 8192,
              revision: 1,
              modelProfileId,
            }),
          );
        },
        { modelProfileId: profileId },
      );
      await page.setViewportSize({ width: approved ? 500 : 320, height: 850 });
      await page.goto(
        "/ui/tests/fixtures/resource-ui.html?scene=companion&persistCompanion",
      );
      await page.evaluate(
        ({ approved, reason, profileId, connectionId }) => {
          window.companionFixture.setApproval(
            approved ? { active: true, modelProfileId: profileId } : null,
          );
          window.companionFixture.setReviewError({
            code: "GateClosed",
            guidance: {
              kind: "connectionHold",
              reason,
              profileId,
              profileRevision: 1,
              connectionId,
              connectionRevision: 1,
            },
            raw: "sensitive fixture detail",
          });
        },
        { approved, reason, profileId, connectionId },
      );
      await page
        .getByRole("navigation", { name: "画面の切り替え" })
        .getByRole("button", { name: "観察仲間", exact: true })
        .click();
      const pane = page.getByRole("region", { name: "観察仲間", exact: true });
      const target = pane.getByLabel("観察仲間の現在の対象");
      await pane
        .getByRole("navigation", { name: "観察仲間の世界と場" })
        .getByRole("button", { name: /^同名の庭/ })
        .last()
        .click();
      const scope = await target.innerText();
      const question = pane.getByLabel("観察仲間に話す");
      if (mode === "chat") await question.fill("質問の下書き");
      else
        await pane
          .getByRole("button", { name: "観察日誌", exact: true })
          .click();
      const send = pane.getByRole("button", {
        name:
          mode === "diary"
            ? "経過を報告してもらう"
            : approved
              ? "返答を送信"
              : "返答の送信内容を確認",
        exact: true,
      });
      await send.click();
      await expect(pane.getByRole("alert")).toContainText(
        "この接続先は保留中です",
      );
      const expected =
        reason === "Transport"
          ? "通信に問題がありました"
          : reason === "RecoveredUnknown"
            ? "前回の通信が完了したか確認できません"
            : "保留理由を確認できません";
      await expect(pane.getByRole("alert")).toContainText(expected);
      await expect(pane).not.toContainText("sensitive fixture detail");
      const calls = () =>
        page.evaluate(() => ({
          companion: window.companionFixture.calls.filter(
            ({ action }) =>
              ![
                "tree",
                "profile",
                "history",
                "diaryCandidate",
                "source",
                "approval",
              ].includes(action),
          ),
          resource: window.companionFixture.resourceCalls,
        }));
      const before = await calls();
      const open = pane.getByRole("button", { name: "モデルの応答確認へ" });
      await open.press("Enter");
      const dialog = page.getByRole("dialog", {
        name: /西 \/ selected-fixture-model/,
      });
      await expect(dialog).toBeVisible();
      await expect(dialog.getByText(/固定の挨拶を1回/)).toBeVisible();
      await expect(
        dialog.getByRole("button", { name: "今回の内容と上限を確認" }),
      ).toBeVisible();
      await page.keyboard.press("Escape");
      await expect(dialog).toBeHidden();
      await expect(open).toBeFocused();
      await open.click();
      await dialog.getByRole("button", { name: /閉じる$/ }).click();
      await expect(open).toBeFocused();
      await expect(target).toHaveText(scope);
      await expect(send).toBeVisible();
      if (mode === "chat") await expect(question).toHaveValue("質問の下書き");
      expect(await calls()).toEqual(before);
      expect(remote).toEqual([]);
    },
  );
}

test("normal entry shows confirmed guidance and never opens an obsolete model", async ({
  page,
  context,
  baseURL,
}) => {
  const external = [];
  const errors = [];
  page.on("pageerror", (error) => errors.push(error.message));
  await context.route("**/*", (route) => {
    if (new URL(route.request().url()).origin === baseURL)
      return route.continue();
    external.push(route.request().url());
    return route.abort();
  });
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=companion");
  await page.waitForFunction(() => !!window.companionFixture);
  const fixture = await page.evaluate(() => ({
    snapshot: window.companionFixture.snapshot,
    worlds: window.companionFixture.worlds,
    profile: window.companionFixture.savedProfile(),
  }));
  await page.addInitScript(
    ({ fixture, profileId, connectionId }) => {
      fixture.profile.modelProfileId = profileId;
      const world = fixture.worlds[0];
      const source = {
        worldId: world.id,
        placeId: world.places[0].id,
        position: 8,
        eventId: "issue-346-public-source",
      };
      const diary = {
        cursor: "1",
        entry: {
          operationId: "issue-346-published-diary",
          target: { worldId: world.id, placeId: null },
          savedMs: 0,
          speaker: fixture.profile.name,
          question: null,
          claims: [
            { kind: "Observed", text: "合成の公開記録", sources: [source] },
          ],
          coverage: [],
          missingTurns: 0,
          remainingTurns: 0,
        },
      };
      window.issue346Commands = [];
      window.issue346Error = {
        code: "GateClosed",
        guidance: {
          kind: "connectionHold",
          profileId,
          connectionId,
          profileRevision: 1,
          connectionRevision: 1,
          reason: "ProviderRejected",
        },
      };
      window.__TAURI_INTERNALS__ = {
        transformCallback: () => 1,
        invoke: async (command, args) => {
          if (command === "snapshot") return structuredClone(fixture.snapshot);
          if (command === "plugin:event|listen") return 1;
          if (command === "plugin:event|unlisten") return;
          if (command !== "observation_companion") {
            window.issue346Commands.push(command);
            throw "UnexpectedFakeCommand";
          }
          switch (args.action) {
            case "tree":
              return fixture.worlds;
            case "profile":
              return fixture.profile;
            case "history":
              return args.diary && args.target.worldId === world.id
                ? [diary]
                : [];
            case "diaryCandidate":
              return {
                coverage: [],
                missingTurns: 0,
                remainingTurns: 0,
                confirmedPositions: [],
              };
            case "approval":
              return null;
            case "review":
              window.issue346Commands.push("review");
              throw window.issue346Error;
            default:
              window.issue346Commands.push(args.action);
              throw "UnexpectedFakeAction";
          }
        },
      };
      window.issue346Retire = () => {
        for (const catalog of [
          fixture.snapshot.catalog,
          fixture.snapshot.editingCatalog,
        ])
          catalog.profiles = catalog.profiles.filter(
            ({ id }) => id !== profileId,
          );
        document.dispatchEvent(new Event("visibilitychange"));
      };
    },
    { fixture, profileId, connectionId },
  );
  await page.setViewportSize({ width: 390, height: 850 });
  await page.goto("/");
  await page
    .getByRole("navigation", { name: "画面の切り替え" })
    .getByRole("button", { name: "観察仲間", exact: true })
    .click();
  const companion = page.getByRole("region", { name: "観察仲間", exact: true });
  await companion
    .getByRole("button", { name: "観察日誌", exact: true })
    .click();
  await companion
    .getByRole("button", { name: "この出来事について話す" })
    .click();
  const question = companion.getByLabel("観察仲間に話す");
  const source = companion.getByText(/下書きの出典 · .*ターン 8/);
  await question.fill("通常版からの下書き");
  await expect(source).toBeVisible();
  const submit = companion.getByRole("button", {
    name: "返答の送信内容を確認",
  });
  const opener = companion.getByRole("button", { name: "モデルの応答確認へ" });

  const failures = [
    [{ code: "Conflict", guidance: { kind: "busy" } }, "別の処理が進行中"],
    [
      { code: "Conflict", guidance: { kind: "conditionsChanged" } },
      "確認した条件が変わりました",
    ],
    ["BudgetInsufficient", "予算が足りません"],
    ["AccountingReviewRequired", "利用実績や予算期間"],
    ["GateClosed", "処理を進められませんでした"],
  ];
  for (const [error, expected] of failures) {
    await page.evaluate((value) => {
      window.issue346Error = value;
    }, error);
    await submit.click();
    await expect(companion.getByRole("alert")).toContainText(expected);
    await expect(opener).toHaveCount(0);
    await expect(question).toHaveValue("通常版からの下書き");
  }

  await page.evaluate(
    ({ profileId, connectionId }) => {
      window.issue346Error = {
        code: "GateClosed",
        guidance: {
          kind: "connectionHold",
          profileId,
          connectionId,
          profileRevision: 1,
          connectionRevision: 1,
          reason: "ProviderRejected",
        },
      };
    },
    { profileId, connectionId },
  );
  await submit.click();
  await expect(opener).toBeEnabled();
  await opener.click();
  const dialog = page.getByRole("dialog", {
    name: /西 \/ selected-fixture-model/,
  });
  await expect(dialog).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();

  await page.evaluate(() => window.issue346Retire());
  await expect(opener).toHaveCount(0);
  await expect(companion.getByRole("status")).toContainText("対象の登録が変更");
  await expect(question).toHaveValue("通常版からの下書き");
  await expect(source).toBeVisible();
  expect(await page.evaluate(() => window.issue346Commands)).toEqual(
    Array(failures.length + 1).fill("review"),
  );
  expect(external).toEqual([]);
  expect(errors).toEqual([]);
});
