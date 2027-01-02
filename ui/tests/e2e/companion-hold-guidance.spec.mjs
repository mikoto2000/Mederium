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
      await page.waitForFunction(() => !!window.companionFixture);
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

async function openNormalCompanion({ page, context, baseURL }) {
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
      fixture.snapshot.editingCatalog = structuredClone(
        fixture.snapshot.editingCatalog,
      );
      const originalCatalog = structuredClone(fixture.snapshot.catalog);
      const world = fixture.worlds[0];
      fixture.snapshot.observationWorlds = fixture.worlds.map(
        ({ id, name, places }) => ({
          id,
          name,
          revision: 1,
          selectedPlaceId: places[0]?.id ?? null,
          places: places.map(({ id: placeId, name: placeName }) => ({
            id: placeId,
            name: placeName,
            worldId: id,
            revision: 1,
          })),
        }),
      );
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
      window.issue346ApproveError = "Conflict";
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
          if (command === "snapshot") {
            window.issue346CatalogRevisions = [
              fixture.snapshot.catalog,
              fixture.snapshot.editingCatalog,
            ].map(
              ({ profiles }) =>
                profiles.find(({ id }) => id === profileId)?.revision ?? null,
            );
            return structuredClone(fixture.snapshot);
          }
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
              if (window.issue346DelayReview) {
                await new Promise(
                  (resolve) => (window.issue346ReleaseReview = resolve),
                );
              }
              if (window.issue346Error) throw window.issue346Error;
              return {
                id: "fixture-review",
                target: args.target,
                purpose: "Chat",
                connectionName: "西",
                destination: "https://west.example.invalid/v1",
                model: "selected-fixture-model",
                maximumTokens: 100,
                outputLimit: 10,
                inputKinds: ["質問"],
                events: [],
                missingTurns: 0,
                remainingTurns: 0,
              };
            case "approve":
              window.issue346Commands.push("approve");
              throw window.issue346ApproveError;
            default:
              window.issue346Commands.push(args.action);
              throw "UnexpectedFakeAction";
          }
        },
      };
      window.issue346Revise = (side = "both", revision = 2) => {
        const { catalog, editingCatalog } = fixture.snapshot;
        const catalogs =
          side === "applied"
            ? [catalog]
            : side === "editing"
              ? [editingCatalog]
              : [catalog, editingCatalog];
        for (const current of catalogs) {
          const connection = current.connections.find(
            ({ id }) => id === connectionId,
          );
          Object.assign(connection, {
            revision,
            name: "改訂した西",
            url: "https://revised.example.invalid/v1",
          });
          const profile = current.profiles.find(({ id }) => id === profileId);
          Object.assign(profile, { revision, modelId: "revised-model" });
        }
        document.dispatchEvent(new Event("visibilitychange"));
      };
      window.issue346RestoreCatalog = () => {
        fixture.snapshot.catalog = structuredClone(originalCatalog);
        fixture.snapshot.editingCatalog = structuredClone(originalCatalog);
        document.dispatchEvent(new Event("visibilitychange"));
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
  return { companion, external, errors, page };
}

test("normal entry shows confirmed guidance and never opens an obsolete model", async ({
  page,
  context,
  baseURL,
}) => {
  const { companion, external, errors } = await openNormalCompanion({
    page,
    context,
    baseURL,
  });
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
    [
      "AccountingReviewRequired",
      "観察仲間の利用実績は「利用量を振り返る」で確認できます。",
    ],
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

test("hold guidance appears when both catalogs catch up without another review", async ({
  page,
  context,
  baseURL,
}) => {
  const { companion, external, errors } = await openNormalCompanion({
    page,
    context,
    baseURL,
  });
  const question = companion.getByLabel("観察仲間に話す");
  const target = companion.getByLabel("観察仲間の現在の対象");
  const review = companion.getByRole("button", {
    name: "返答の送信内容を確認",
  });
  const opener = companion.getByRole("button", { name: "モデルの応答確認へ" });
  const status = companion.getByRole("status");
  const readRevisions = () =>
    page.evaluate(() => window.issue346CatalogRevisions);
  await question.fill("新しい版で拒否された下書き");
  const selected = await target.innerText();
  await expect.poll(readRevisions).toEqual([1, 1]);
  await page.evaluate(() => {
    const guidance = window.issue346Error.guidance;
    guidance.profileRevision = 2;
    guidance.connectionRevision = 2;
  });
  await review.click();
  await expect(status).toHaveText("保留に対応する登録版の反映を待っています。");
  await expect(opener).toHaveCount(0);
  await expect(companion).not.toContainText(
    /west\.example|selected-fixture-model|リクエストを受け付けませんでした/,
  );

  await page.evaluate(() => window.issue346Revise("editing"));
  await expect.poll(readRevisions).toEqual([1, 2]);
  await expect(status).toHaveText("保留に対応する登録版の反映を待っています。");
  await expect(opener).toHaveCount(0);
  await expect(companion).not.toContainText(/revised\.example|revised-model/);

  await page.evaluate(() => window.issue346Revise("applied"));
  await expect.poll(readRevisions).toEqual([2, 2]);
  await expect(opener).toBeEnabled();
  await expect(companion.getByRole("alert")).toContainText(
    "リクエストを受け付けませんでした",
  );
  await expect(
    companion.getByText("revised-model", { exact: true }),
  ).toBeVisible();
  await expect(
    companion
      .getByText("https://revised.example.invalid/v1", { exact: true })
      .filter({ visible: true }),
  ).toBeVisible();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await opener.click();
  const dialog = page.getByRole("dialog", {
    name: /改訂した西 \/ revised-model/,
  });
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText("https://revised.example.invalid/v1");
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
  await expect(opener).toBeFocused();
  await expect(question).toHaveValue("新しい版で拒否された下書き");
  await expect(target).toHaveText(selected);
  expect(await page.evaluate(() => window.issue346Commands)).toEqual([
    "review",
  ]);
  expect(external).toEqual([]);
  expect(errors).toEqual([]);
});

test("a hold for an already superseded registration stays invalid", async ({
  page,
  context,
  baseURL,
}) => {
  const { companion, external, errors } = await openNormalCompanion({
    page,
    context,
    baseURL,
  });
  const question = companion.getByLabel("観察仲間に話す");
  await question.fill("旧版の拒否より先にカタログが更新された下書き");
  const readRevisions = () =>
    page.evaluate(() => window.issue346CatalogRevisions);
  await page.evaluate(() => window.issue346Revise("both"));
  await expect.poll(readRevisions).toEqual([2, 2]);
  await companion.getByRole("button", { name: "返答の送信内容を確認" }).click();
  const notice = companion.getByRole("status");
  const opener = companion.getByRole("button", { name: "モデルの応答確認へ" });
  await expect(notice).toContainText(
    "対象の登録が変更されたか、削除されました",
  );
  await expect(opener).toHaveCount(0);
  await expect(companion).not.toContainText(
    /revised\.example|revised-model|リクエストを受け付けませんでした/,
  );

  await page.evaluate(() => window.issue346RestoreCatalog());
  await expect.poll(readRevisions).toEqual([1, 1]);
  await expect(notice).toContainText(
    "対象の登録が変更されたか、削除されました",
  );
  await expect(opener).toHaveCount(0);
  await expect(question).toHaveValue(
    "旧版の拒否より先にカタログが更新された下書き",
  );
  expect(await page.evaluate(() => window.issue346Commands)).toEqual([
    "review",
  ]);
  expect(external).toEqual([]);
  expect(errors).toEqual([]);
});

for (const change of ["revise", "retire"]) {
  test(
    "hold guidance and open response dialog invalidate on " + change,
    async ({ page, context, baseURL }) => {
      const { companion, external, errors } = await openNormalCompanion({
        page,
        context,
        baseURL,
      });
      await companion
        .getByRole("button", { name: "観察日誌", exact: true })
        .click();
      await companion
        .getByRole("button", { name: "この出来事について話す" })
        .click();
      const question = companion.getByLabel("観察仲間に話す");
      await question.fill("版が変わっても残る下書き");
      const origin = companion.getByText(/下書きの出典 · .*ターン 8/);
      const scope = companion.getByLabel("観察仲間の現在の対象");
      const selected = await scope.innerText();
      await companion
        .getByRole("button", { name: "返答の送信内容を確認" })
        .click();
      const open = companion.getByRole("button", {
        name: "モデルの応答確認へ",
      });
      await expect(companion.getByRole("alert")).toContainText(
        "リクエストを受け付けませんでした",
      );
      await open.click();
      const dialog = page.getByRole("dialog");
      await expect(dialog).toContainText("https://west.example.invalid/v1");
      await page.evaluate((change) => {
        if (change === "revise") window.issue346Revise();
        else window.issue346Retire();
      }, change);
      const invalid = "対象の登録が変更されたか、削除されました";
      await expect(dialog.getByRole("status")).toContainText(invalid);
      await expect(dialog.getByRole("status")).toBeFocused();
      await expect(dialog).not.toContainText(
        /revised\.example|revised-model|改訂した西/,
      );
      await expect(
        dialog.getByRole("button", { name: "今回の内容と上限を確認" }),
      ).toBeDisabled();
      await page.keyboard.press("Escape");
      await expect(dialog).toBeHidden();
      await expect(companion.getByRole("status")).toContainText(invalid);
      await expect(companion.getByRole("status")).toBeFocused();
      await expect(open).toHaveCount(0);
      await page.evaluate(() => window.issue346RestoreCatalog());
      await expect
        .poll(() => page.evaluate(() => window.issue346CatalogRevisions))
        .toEqual([1, 1]);
      await expect(companion.getByRole("status")).toContainText(invalid);
      await expect(open).toHaveCount(0);
      await expect(companion).not.toContainText(
        /リクエストを受け付けませんでした|revised\.example|revised-model|改訂した西/,
      );
      await expect(question).toHaveValue("版が変わっても残る下書き");
      await expect(origin).toBeVisible();
      await expect(scope).toHaveText(selected);
      expect(await page.evaluate(() => window.issue346Commands)).toEqual([
        "review",
      ]);
      expect(external).toEqual([]);
      expect(errors).toEqual([]);
    },
  );
}

for (const { change, whileHidden } of [
  { change: "revise", whileHidden: false },
  { change: "retire", whileHidden: false },
  { change: "revise", whileHidden: true },
]) {
  test(
    "obsolete hold stays invalid across tabs: " +
      change +
      (whileHidden ? " while hidden" : " before switching"),
    async ({ page, context, baseURL }) => {
      const { companion, external, errors } = await openNormalCompanion({
        page,
        context,
        baseURL,
      });
      const tabs = companion.getByRole("navigation", {
        name: "観察仲間の表示",
      });
      const diary = tabs.getByRole("button", { name: "観察日誌", exact: true });
      const chat = tabs.getByRole("button", { name: "チャット", exact: true });
      await diary.click();
      await companion
        .getByRole("button", { name: "この出来事について話す" })
        .click();

      const question = companion.getByLabel("観察仲間に話す");
      const source = companion.getByText(/下書きの出典 · .*ターン 8/);
      const scope = companion.getByLabel("観察仲間の現在の対象");
      const selected = await scope.innerText();
      await question.fill("タブを往復しても残る下書き");
      await companion
        .getByRole("button", { name: "返答の送信内容を確認" })
        .click();

      const reason = "リクエストを受け付けませんでした";
      const invalid = "対象の登録が変更されたか、削除されました";
      const notice = companion.getByRole("status").filter({ hasText: invalid });
      const open = companion.getByRole("button", {
        name: "モデルの応答確認へ",
      });
      await expect(companion.getByRole("alert")).toContainText(reason);
      await expect(open).toBeEnabled();

      if (whileHidden) await diary.click();
      await page.evaluate((change) => {
        if (change === "retire") window.issue346Retire();
        else window.issue346Revise();
      }, change);
      await expect
        .poll(() => page.evaluate(() => window.issue346CatalogRevisions))
        .toEqual(change === "retire" ? [null, null] : [2, 2]);
      if (!whileHidden) {
        await expect(notice).toBeVisible();
        await diary.click();
      }
      await expect(notice).toHaveCount(0);
      await expect(open).toHaveCount(0);

      if (change === "retire") {
        await chat.click();
        await expect(notice).toBeVisible();
        await expect(open).toHaveCount(0);
        await diary.click();
      }
      // Allow the committed catalog read to be observed while the diary is shown.
      await page.evaluate(
        () =>
          new Promise((resolve) =>
            requestAnimationFrame(() => requestAnimationFrame(resolve)),
          ),
      );
      await page.evaluate(() => window.issue346RestoreCatalog());
      await expect
        .poll(() => page.evaluate(() => window.issue346CatalogRevisions))
        .toEqual([1, 1]);
      await chat.click();

      await expect(notice).toBeVisible();
      await expect(
        companion.getByText("保留に対応する登録版の反映を待っています。"),
      ).not.toBeVisible();
      await expect(companion.getByText(reason)).not.toBeVisible();
      await expect(open).toHaveCount(0);
      await expect(page.getByRole("dialog")).toHaveCount(0);
      await expect(question).toHaveValue("タブを往復しても残る下書き");
      await expect(source).toBeVisible();
      await expect(scope).toHaveText(selected);
      expect(await page.evaluate(() => window.issue346Commands)).toEqual([
        "review",
      ]);
      expect(external).toEqual([]);
      expect(errors).toEqual([]);
    },
  );
}

test("budget or usage guidance is visible only for the rejected world, place and panel", async ({
  page,
  context,
  baseURL,
}) => {
  const { companion, external, errors } = await openNormalCompanion({
    page,
    context,
    baseURL,
  });
  const tree = companion.getByRole("navigation", {
    name: "観察仲間の世界と場",
  });
  const first = tree.getByRole("button", { name: /^窓辺の箱庭/ });
  const second = tree.getByRole("button", { name: /^遠い箱庭/ });
  const place = tree.getByRole("button", { name: /^同名の庭/ }).first();
  const chat = companion.getByRole("button", { name: "チャット", exact: true });
  const diary = companion.getByRole("button", {
    name: "観察日誌",
    exact: true,
  });
  const message = companion.getByRole("alert");
  const usage = companion.getByRole("button", { name: "観察仲間の利用量" });
  const prepare = companion.getByRole("button", {
    name: "返答の送信内容を確認",
  });
  await first.click();
  await companion.getByLabel("観察仲間に話す").fill("最初の世界の質問");
  await page.evaluate(() => {
    window.issue346Error = "BudgetInsufficient";
  });
  await prepare.click();
  await expect(message).toContainText("予算が足りません");
  await second.click();
  await expect(message).toHaveCount(0);
  await expect(usage).toHaveCount(0);

  await first.click();
  await companion.getByLabel("観察仲間に話す").fill("遅れて返る確認結果");
  await page.evaluate(() => {
    window.issue346Error = "AccountingReviewRequired";
    window.issue346DelayReview = true;
  });
  await prepare.click();
  await page.waitForFunction(() => !!window.issue346ReleaseReview);
  await second.click();
  await page.evaluate(() => window.issue346ReleaseReview());
  await expect(message).toHaveCount(0);
  await expect(usage).toHaveCount(0);
  await first.click();
  await expect(message).toContainText(
    "観察仲間の利用実績は「利用量を振り返る」で確認できます。",
  );
  await expect(usage).toBeVisible();
  await diary.click();
  await expect(message).toHaveCount(0);
  await chat.click();
  await expect(usage).toBeVisible();
  await place.click();
  await expect(message).toHaveCount(0);
  await expect(usage).toHaveCount(0);

  await second.click();
  await page.evaluate(() => {
    window.issue346DelayReview = false;
  });
  await companion.getByLabel("観察仲間に話す").fill("別の世界の確認");
  await prepare.click();
  await expect(message).toContainText(
    "観察仲間の利用実績は「利用量を振り返る」で確認できます。",
  );
  await usage.click();
  const review = page.getByRole("region", { name: "利用量を振り返る" });
  await expect(
    review.getByRole("heading", { name: "利用量を振り返る" }),
  ).toBeFocused();
  const world = review.getByLabel("利用記録を探す世界");
  await expect(world).toHaveValue("44444444-4444-4444-8444-444444444444");
  await expect(world.locator("option:checked")).toHaveText("遠い箱庭");
  await expect(review.getByLabel("用途", { exact: true })).toHaveValue(
    "Companion",
  );
  expect(await page.evaluate(() => window.issue346Commands)).toEqual([
    "review",
    "review",
    "review",
  ]);
  expect(external).toEqual([]);
  expect(errors).toEqual([]);
});

test("individual confirmation displays only a confirmed rejection reason returned by Fake IPC", async ({
  page,
  context,
  baseURL,
}) => {
  const { companion, external, errors } = await openNormalCompanion({
    page,
    context,
    baseURL,
  });
  await page.evaluate(() => {
    window.issue346Error = null;
  });
  const question = companion.getByLabel("観察仲間に話す");
  await question.fill("確認後の条件の対照");
  const prepare = companion.getByRole("button", {
    name: "返答の送信内容を確認",
  });
  const approval = companion.getByRole("button", { name: "承認して送信" });
  const failures = [
    [
      {
        code: "Conflict",
        guidance: { kind: "conditionsChanged" },
        raw: "private fixture text",
      },
      "確認した条件が変わりました",
    ],
    [
      { code: "GateClosed", guidance: { kind: "reviewExpired" } },
      "確認の有効期限が切れました",
    ],
    ["Conflict", "処理を進められませんでした"],
    ["GateClosed", "処理を進められませんでした"],
  ];
  for (const [error, text] of failures) {
    await page.evaluate((value) => {
      window.issue346ApproveError = value;
    }, error);
    await prepare.click();
    await approval.click();
    await expect(companion.getByRole("alert")).toContainText(text);
    await expect(
      companion.getByRole("button", { name: "モデルの応答確認へ" }),
    ).toHaveCount(0);
    await expect(companion).not.toContainText("private fixture text");
    await expect(question).toHaveValue("確認後の条件の対照");
  }
  expect(await page.evaluate(() => window.issue346Commands)).toEqual(
    failures.flatMap(() => ["review", "approve"]),
  );
  expect(external).toEqual([]);
  expect(errors).toEqual([]);
});
