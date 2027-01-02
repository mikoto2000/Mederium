import { join } from "node:path";
import { expect, test } from "@playwright/test";

const worldA = "companion-world-a";
const worldB = "companion-world-b";
const placeA = "companion-place-a";
const placeB = "companion-place-b";
const modelId = "66666666-6666-4666-8666-666666666666";
const targetA = { worldId: worldA, placeId: placeA };
const targetB = { worldId: worldA, placeId: placeB };
const wholeWorld = { worldId: worldA, placeId: null };
const reportButton = "経過を報告してもらう";
const chatButton = "返答の送信内容を確認";

async function openFixture({ page, context, baseURL }) {
  const external = [];
  await context.route("**/*", (route) => {
    if (new URL(route.request().url()).origin === baseURL)
      return route.continue();
    external.push(route.request().url());
    return route.abort();
  });
  // Vite serves the fixture's inline module separately from its HTML.
  await page.route(
    (url) =>
      url.origin === baseURL &&
      url.pathname === "/ui/tests/fixtures/resource-ui.html" &&
      url.searchParams.has("html-proxy"),
    async (route) => {
      const response = await route.fetch();
      const fixture = await response.text();
      const constructor = "new TauriResourceAdapter(nativeCall)";
      expect(fixture.split(constructor)).toHaveLength(2);
      await route.fulfill({
        response,
        body: fixture.replace(
          constructor,
          "new TauriResourceAdapter((command, args) => " +
            "window.issue315Call(nativeCall, command, args))",
        ),
      });
    },
  );
  await page.addInitScript((modelProfileId) => {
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
    window.issue315ResourceCommands = [];
    window.issue315Call = (call, command, args) => {
      if (command !== "observation_companion")
        window.issue315ResourceCommands.push(command);
      return call(command, args);
    };
  }, modelId);
  await page.setViewportSize({ width: 320, height: 835 });
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=companion&persistCompanion",
  );
  await page.evaluate(
    ({ worldA, worldB, placeA, placeB }) => {
      const node = (id, name) => ({ id, name, publicTurns: 0, unread: 0 });
      const worlds = [
        {
          ...node(worldA, "庭園"),
          places: [
            node(placeA, "庭"),
            node(placeB, "庭"),
            node("companion-place-reserved", "庭（1）"),
          ],
        },
        {
          ...node(worldB, "庭園"),
          places: [node("other-place", "別世界の場")],
        },
        { ...node("companion-world-reserved", "庭園（1）"), places: [] },
      ];
      const state = {
        worlds,
        candidates: {},
        events: {},
        diaries: {},
        holdNext: null,
        release: null,
      };
      window.issue315State = state;
      window.companionFixture.setTree(() =>
        worlds.map((world) => ({
          ...world,
          unread: world.places.reduce(
            (total, place) => total + place.unread,
            0,
          ),
          publicTurns: world.places.reduce(
            (total, place) => total + place.publicTurns,
            0,
          ),
          places: structuredClone(world.places),
        })),
      );
      const callOriginal = window.issue315Call;
      window.issue315Call = async (call, command, args) => {
        if (command !== "observation_companion")
          return callOriginal(call, command, args);
        const { action, target, source } = args;
        const key = target?.placeId ?? target?.worldId;
        const { calls } = window.companionFixture;
        if (action === "diaryCandidate") {
          calls.push(args);
          const world = worlds.find(({ id }) => id === target.worldId);
          const candidate = {
            coverage: structuredClone(state.candidates[key] ?? []),
            missingTurns: 0,
            remainingTurns: 0,
            confirmedPositions: world.places
              .filter((place) => !target.placeId || place.id === target.placeId)
              .map((place) => ({
                placeId: place.id,
                through: 0,
                waitingForPublicTurn: false,
              })),
          };
          if (state.holdNext === key) {
            state.holdNext = null;
            await new Promise((resolve) => (state.release = resolve));
          }
          return candidate;
        }
        if (action === "review") {
          const review = await call(command, args);
          return {
            ...review,
            events: structuredClone(state.events[key] ?? []),
          };
        }
        if (action === "history" && args.diary && state.diaries[key]) {
          calls.push(args);
          return structuredClone(state.diaries[key]);
        }
        if (action === "source" && state.events[key]) {
          calls.push(args);
          const known = state.events[key].find(
            (event) => JSON.stringify(event) === JSON.stringify(source),
          );
          if (!known) return null;
          return {
            event: {
              kind: "ActivityChanged",
              source: known,
              text: "合成の公開記録",
              speaker: null,
            },
            nearby: [],
          };
        }
        return call(command, args);
      };
    },
    { worldA, worldB, placeA, placeB },
  );

  const nav = page.getByRole("navigation", { name: "画面の切り替え" });
  await nav
    .getByRole("button", { name: "観察仲間", exact: true })
    .press("Enter");
  const companion = page.getByRole("region", { name: "観察仲間", exact: true });
  return {
    companion,
    tree: companion.getByRole("navigation", { name: "観察仲間の世界と場" }),
    current: companion.getByLabel("観察仲間の現在の対象"),
    diary: companion.getByRole("button", { name: "観察日誌", exact: true }),
    chat: companion.getByRole("button", { name: "チャット", exact: true }),
    review: companion.getByRole("region", { name: "観察仲間の送信確認" }),
    candidate: companion.getByRole("region", { name: "未確認区間の候補" }),
    calls: () => page.evaluate(() => window.companionFixture.calls),
    async expectReadOnly({ reviewCount = 0, cancelCount = 0 } = {}) {
      const { calls, commands } = await page.evaluate(() => ({
        calls: window.companionFixture.calls.map(({ action }) => action),
        commands: window.issue315ResourceCommands,
      }));
      expect(calls.filter((action) => action === "review")).toHaveLength(
        reviewCount,
      );
      expect(calls.filter((action) => action === "cancel")).toHaveLength(
        cancelCount,
      );
      expect(
        calls.filter(
          (action) =>
            ![
              "tree",
              "profile",
              "history",
              "diaryCandidate",
              "source",
              "review",
              "cancel",
              "approval",
            ].includes(action),
        ),
      ).toEqual([]);
      expect(commands.filter((command) => command !== "snapshot")).toEqual([]);
      expect(external).toEqual([]);
      expect(
        await page.evaluate(() => document.documentElement.scrollWidth),
      ).toBeLessThanOrEqual(320);
    },
  };
}

const sourceA = { ...targetA, position: 2, eventId: "public-turn-a2" };

async function seedDiary(page) {
  await page.evaluate(
    ({ source, target }) => {
      const state = window.issue315State;
      const [place] = state.worlds[0].places;
      place.publicTurns = 2;
      place.unread = 1;
      state.events[place.id] = [source];
      state.diaries[place.id] = [
        {
          cursor: "1",
          entry: {
            operationId: "saved-diary-a",
            target,
            savedMs: 1798192800000,
            speaker: "監視文鳥",
            question: null,
            claims: [
              { kind: "Observed", text: "観測済みの日誌", sources: [source] },
            ],
            coverage: [{ placeId: place.id, position: 2 }],
            missingTurns: 0,
            remainingTurns: 0,
          },
        },
      ];
    },
    { source: sourceA, target: targetA },
  );
  await page.clock.runFor(3_000);
}

test("uses the same namesake labels for selection, frozen confirmation and sources", async ({
  page,
  context,
  baseURL,
}) => {
  await page.clock.install();
  const screen = await openFixture({ page, context, baseURL });
  const { companion, tree, current, diary, review } = screen;
  await expect(current).toHaveText("庭園（2） / 世界全体");
  await seedDiary(page);
  await expect(
    tree.getByRole("button", { name: "庭園（1）、未確認 0 ターン" }),
  ).toBeVisible();
  await expect(
    tree.getByRole("button", { name: "庭（1）、未確認 0 ターン" }),
  ).toBeVisible();
  await tree
    .getByRole("button", { name: "庭（2）、未確認 1 ターン" })
    .press("Enter");
  await expect(current).toHaveText("庭園（2） / 庭（2）");
  await diary.press("Space");
  await companion
    .getByRole("button", { name: "出典 · 庭（2） ターン 2" })
    .press("Enter");
  const source = companion.getByRole("region", { name: "元の公開記録" });
  await expect(source.getByRole("heading")).toHaveText("庭（2） · ターン 2");
  await expect(source).toContainText("合成の公開記録");
  await source.getByRole("button", { name: "公開記録を閉じる" }).press("Enter");

  await companion.getByRole("button", { name: reportButton }).press("Enter");
  await expect(review).toBeVisible();
  await expect(review.getByRole("heading")).toBeFocused();
  await review.getByText("送信する公開記録の範囲", { exact: true }).click();
  await expect(review.getByRole("listitem")).toHaveText(
    "庭園（2） / 庭（2） · ターン 2",
  );
  const before = await review.innerText();
  await tree
    .getByRole("button", { name: "庭（3）、未確認 0 ターン" })
    .press("Enter");
  await expect(current).toHaveText("庭園（2） / 庭（3）");
  await expect(review).toHaveText(before, { useInnerText: true });
  const visual = process.env.MEDERIUM_315_VISUAL_DIR;
  if (visual) {
    await review.evaluate((element) =>
      element.scrollIntoView({ block: "center" }),
    );
    await page.screenshot({
      path: join(visual, "namesakes-320.png"),
      animations: "disabled",
    });
  }
  await review
    .getByRole("button", { name: "送信確認を取り消す" })
    .press("Enter");
  await expect(review).toHaveCount(0);
  const calls = await screen.calls();
  expect(calls.filter(({ action }) => action === "source")).toEqual([
    { action: "source", target: targetA, source: sourceA },
  ]);
  expect(calls.filter(({ action }) => action === "review")).toEqual([
    {
      action: "review",
      target: targetA,
      request: { mode: "diary", from: null, through: null },
      modelProfileId: modelId,
    },
  ]);
  expect(calls.filter(({ action }) => action === "cancel")).toEqual([
    { action: "cancel", reviewId: "approved-fixture" },
  ]);
  await screen.expectReadOnly({ reviewCount: 1, cancelCount: 1 });
});

for (const [kind, chatMessage, diaryMessage] of [
  [
    "ModelContextExceeded",
    "質問と資料が登録モデルの入力枠に収まりません。質問を短くして、送信内容を確認し直してください。",
    "日誌の候補が登録モデルの入力枠に収まりません。設定でモデルの文脈容量を確認してください。",
  ],
  [
    "RequestBodyTooLarge",
    "返答に使う公開記録がアプリの資料上限を超えています。質問の下書きは残っています。",
    "日誌の候補になった公開記録がアプリの資料上限を超えています。",
  ],
]) {
  test(
    "explains " + kind + " separately for chat and diary with the draft intact",
    async ({ page, context, baseURL }) => {
      await page.clock.install();
      const screen = await openFixture({ page, context, baseURL });
      const { companion, tree, diary, chat, review } = screen;
      await seedDiary(page);
      await tree
        .getByRole("button", { name: "庭（2）、未確認 1 ターン" })
        .press("Enter");
      await diary.press("Space");
      await companion
        .getByRole("button", { name: "この出来事について話す" })
        .press("Enter");
      const draft = companion.getByLabel("観察仲間に話す");
      const question =
        "この日誌の出来事について、質問の下書きを保持してください。";
      await draft.fill(question);
      await expect(
        companion.getByText("下書きの出典 · 庭（2） ターン 2"),
      ).toBeVisible();
      await page.evaluate(
        (error) => window.companionFixture.setReviewError(error),
        kind,
      );
      const alert = companion.getByRole("alert");
      await companion.getByRole("button", { name: chatButton }).press("Enter");
      await expect(alert).toHaveText(chatMessage);
      await expect(draft).toHaveValue(question);
      await expect(review).toHaveCount(0);
      await diary.press("Space");
      await companion
        .getByRole("button", { name: reportButton })
        .press("Enter");
      await expect(alert).toHaveText(diaryMessage);
      await expect(review).toHaveCount(0);
      await expect(
        companion.getByRole("spinbutton", { name: "開始" }),
      ).toHaveCount(0);
      const visual = process.env.MEDERIUM_315_VISUAL_DIR;
      if (visual && kind === "RequestBodyTooLarge") {
        await alert.evaluate((element) =>
          element.scrollIntoView({ block: "center" }),
        );
        await page.screenshot({
          path: join(visual, "diary-limit-320.png"),
          animations: "disabled",
        });
      }
      await chat.press("Space");
      await expect(draft).toHaveValue(question);
      await expect(
        companion.getByText("下書きの出典 · 庭（2） ターン 2"),
      ).toBeVisible();
      expect(
        (await screen.calls())
          .filter(({ action }) => action === "review")
          .map(({ target, request }) => ({ target, request })),
      ).toEqual([
        {
          target: targetA,
          request: {
            mode: "chat",
            question,
            search: { keyword: "", from: null, through: null },
            source: sourceA,
          },
        },
        {
          target: targetA,
          request: { mode: "diary", from: null, through: null },
        },
      ]);
      await screen.expectReadOnly({ reviewCount: 2 });
    },
  );
}

test("refreshes diary candidates on in-scope count changes and keeps the open review frozen", async ({
  page,
  context,
  baseURL,
}) => {
  await page.clock.install();
  const screen = await openFixture({ page, context, baseURL });
  const { companion, tree, diary, chat, review, candidate } = screen;
  await page.clock.pauseAt(
    new Date(await page.evaluate(() => Date.now() + 1_000)),
  );
  const reads = async () =>
    (await screen.calls())
      .filter(({ action }) => action === "diaryCandidate")
      .map(({ target }) => target);
  await diary.press("Space");
  await expect(candidate).toContainText(
    "報告候補になる未確認の公開記録はありません。",
  );
  expect(await reads()).toEqual([wholeWorld]);
  await page.clock.runFor(3_000);
  expect(await reads()).toEqual([wholeWorld]);

  await page.evaluate(
    ({ placeA, source }) => {
      const state = window.issue315State;
      const [world, other] = state.worlds;
      Object.assign(other.places[0], { publicTurns: 1, unread: 1 });
      state.candidates[world.id] = [{ placeId: placeA, position: 2 }];
      state.events[world.id] = [source];
    },
    { placeA, source: sourceA },
  );
  await page.clock.runFor(3_000);
  await expect(
    tree.getByRole("button", { name: "別世界の場、未確認 1 ターン" }),
  ).toBeVisible();
  expect(await reads()).toEqual([wholeWorld]);

  await page.evaluate(() => {
    const [place] = window.issue315State.worlds[0].places;
    Object.assign(place, { publicTurns: 2, unread: 1 });
  });
  await page.clock.runFor(3_000);
  await expect(candidate.getByText("未確認区間の候補 1 ターン")).toBeVisible();
  expect(await reads()).toEqual([wholeWorld, wholeWorld]);
  await companion.getByRole("button", { name: reportButton }).press("Enter");
  await expect(review).toBeVisible();
  await review.getByText("送信する公開記録の範囲", { exact: true }).click();
  await expect(review.getByRole("listitem")).toHaveText(
    "庭園（2） / 庭（2） · ターン 2",
  );
  const before = await review.innerText();

  await page.evaluate(
    ({ placeA, placeB }) => {
      const state = window.issue315State;
      const world = state.worlds[0];
      Object.assign(world.places[0], { publicTurns: 1, unread: 0 });
      Object.assign(world.places[1], { publicTurns: 1, unread: 1 });
      state.candidates[world.id] = [{ placeId: placeB, position: 3 }];
      state.candidates[placeA] = [{ placeId: placeA, position: 90 }];
      state.candidates[placeB] = [{ placeId: placeB, position: 3 }];
      state.holdNext = placeA;
    },
    { placeA, placeB },
  );
  await page.clock.runFor(3_000);
  // The world totals still match. Only the per-place counts changed.
  await expect.poll(reads).toEqual([wholeWorld, wholeWorld, wholeWorld]);
  await candidate.getByText("未確認区間の候補 1 ターン").click();
  await expect(candidate.getByRole("listitem")).toHaveText(
    "庭（3） · ターン 3",
  );
  await expect(review).toHaveText(before, { useInnerText: true });

  await tree
    .getByRole("button", { name: "庭（2）、未確認 0 ターン" })
    .press("Enter");
  await expect
    .poll(() => page.evaluate(() => !!window.issue315State.release))
    .toBe(true);
  await tree
    .getByRole("button", { name: "庭（3）、未確認 1 ターン" })
    .press("Enter");
  await candidate.getByText("未確認区間の候補 1 ターン").click();
  await expect(candidate.getByRole("listitem")).toHaveText(
    "庭（3） · ターン 3",
  );
  await page.evaluate(() => window.issue315State.release());
  await page.clock.runFor(1);
  await expect(candidate.getByRole("listitem")).toHaveText(
    "庭（3） · ターン 3",
  );
  const afterSwitch = [wholeWorld, wholeWorld, wholeWorld, targetA, targetB];
  expect(await reads()).toEqual(afterSwitch);

  await page.evaluate(() => {
    const state = window.issue315State;
    state.worlds[0].places[0].unread = 1;
    state.worlds[0].places[2].name = "名前だけ変更";
  });
  await page.clock.runFor(3_000);
  await expect(
    tree.getByRole("button", { name: "名前だけ変更、未確認 0 ターン" }),
  ).toBeVisible();
  expect(await reads()).toEqual(afterSwitch);
  // No candidate reads while chat is showing, even when its place changes.
  await chat.press("Space");
  await page.evaluate(
    ({ placeB }) => {
      const state = window.issue315State;
      state.worlds[0].places[1].publicTurns = 2;
      state.candidates[placeB] = [{ placeId: placeB, position: 4 }];
    },
    { placeB },
  );
  await page.clock.runFor(3_000);
  expect(await reads()).toEqual(afterSwitch);
  await diary.press("Space");
  await candidate.getByText("未確認区間の候補 1 ターン").click();
  await expect(candidate.getByRole("listitem")).toHaveText(
    "庭（2） · ターン 4",
  );
  const afterReopen = [...afterSwitch, targetB];
  expect(await reads()).toEqual(afterReopen);

  // A change to just the selected place's public count also refreshes.
  await page.evaluate(
    ({ placeB }) => {
      const state = window.issue315State;
      state.worlds[0].places[1].publicTurns = 3;
      state.candidates[placeB] = [{ placeId: placeB, position: 5 }];
    },
    { placeB },
  );
  await page.clock.runFor(3_000);
  await expect.poll(reads).toEqual([...afterReopen, targetB]);
  await candidate.getByText("未確認区間の候補 1 ターン").click();
  await expect(candidate.getByRole("listitem")).toHaveText(
    "庭（2） · ターン 5",
  );
  // The confirmation keeps its original labels as well as its original public turn.
  await expect(review).toHaveText(before, { useInnerText: true });
  await review
    .getByRole("button", { name: "送信確認を取り消す" })
    .press("Enter");
  await expect(review).toHaveCount(0);
  await screen.expectReadOnly({ reviewCount: 1, cancelCount: 1 });
});

test("pre-approved companion sends in one action without a review card", async ({
  page,
  context,
  baseURL,
}) => {
  await page.clock.install();
  const screen = await openFixture({ page, context, baseURL });
  const { companion, tree, diary, review } = screen;
  await seedDiary(page);
  const before = await page.evaluate(() =>
    window.companionFixture.getApproval(),
  );
  expect(before).toBeNull();
  await page.evaluate(() =>
    window.companionFixture.setApproval({
      id: "companion-approval-fixture",
      approved: true,
      active: true,
      modelProfileId: "66666666-6666-4666-8666-666666666666",
      connectionName: "合成接続",
      destination: "http://127.0.0.1:1/v1",
      model: "検証モデル",
      costPossible: true,
      approvedMs: 1,
    }),
  );
  // Reload the companion screen so it reads the standing approval.
  const nav = page.getByRole("navigation", { name: "画面の切り替え" });
  await nav.getByRole("button", { name: "観察", exact: true }).press("Enter");
  await nav
    .getByRole("button", { name: "観察仲間", exact: true })
    .press("Enter");
  await tree
    .getByRole("button", { name: "庭（2）、未確認 1 ターン" })
    .press("Enter");
  await diary.press("Space");
  await companion.getByRole("button", { name: reportButton }).press("Enter");
  // No review card is shown: the frozen review is approved immediately.
  await expect(review).toHaveCount(0);
  await expect
    .poll(() => page.evaluate(() => window.companionFixture.ready()))
    .toBe(true);
  const actions = (await screen.calls()).map(({ action }) => action);
  expect(actions.filter((action) => action === "send")).toHaveLength(1);
  expect(actions.filter((action) => action === "review")).toHaveLength(1);
  expect(actions.filter((action) => action === "approve")).toHaveLength(1);
  expect(actions.filter((action) => action === "cancel")).toHaveLength(0);
  await page.evaluate(() => window.companionFixture.release());
  await page.clock.runFor(1);
});

test("settings shows pre-approval, revoke, and load failure distinctly", async ({
  page,
  context,
  baseURL,
}) => {
  await page.clock.install();
  await openFixture({ page, context, baseURL });
  // A failed approval read must not be shown as "no approval".
  await page.evaluate(() => window.companionFixture.failApprovalRead(true));
  const nav = page.getByRole("navigation", { name: "画面の切り替え" });
  await nav.getByRole("button", { name: "設定", exact: true }).press("Enter");
  await page
    .getByRole("navigation", { name: "設定の目次" })
    .getByRole("button", { name: "観察仲間", exact: true })
    .press("Enter");
  const settings = page.locator("#settings-companion");
  await expect(settings).toContainText("状態を読み込めませんでした");
  await expect(settings).not.toContainText("事前承認はありません");
  await page.evaluate(() => window.companionFixture.failApprovalRead(false));
  await settings
    .getByRole("button", { name: "事前承認を再読み込みする" })
    .press("Enter");
  await expect(settings).toContainText("事前承認はありません");
  // The explanation must list the sent materials, destination and budget.
  await expect(
    settings.getByRole("region", { name: "観察仲間の事前承認" }),
  ).toContainText("同じ対象の直近チャット");
  await expect(
    settings.getByRole("region", { name: "観察仲間の事前承認" }),
  ).toContainText("観察仲間専用の予算");
  await expect(
    settings.getByRole("region", { name: "観察仲間の事前承認" }),
  ).toContainText("https://east.example.invalid/v1");
  await settings
    .getByRole("button", { name: "上記の送信先で事前承認する" })
    .press("Enter");
  await expect(settings).toContainText("事前承認済みです");
  // A catalog change starts an approval re-read. While it is in flight the
  // previous "pre-approved" state must not stay beside the new destination.
  await page.evaluate(() => window.companionFixture.failApprovalRead(true));
  await page.evaluate(() => {
    const catalog = window.companionFixture.snapshot.editingCatalog;
    catalog.connections[0].revision += 1;
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await expect(settings).toContainText("状態を読み込めませんでした");
  await expect(settings).not.toContainText("事前承認済みです");
  // The revoke button stays reachable even when the state cannot be read.
  await expect(
    settings.getByRole("button", { name: "事前承認を取り消す" }),
  ).toBeVisible();
  await page.evaluate(() => window.companionFixture.failApprovalRead(false));
  await settings
    .getByRole("button", { name: "事前承認を再読み込みする" })
    .press("Enter");
  await expect(settings).toContainText("事前承認済みです");
  await settings
    .getByRole("button", { name: "事前承認を取り消す" })
    .press("Enter");
  await expect(settings).toContainText("事前承認はありません");
  await expect(settings).toContainText("実行中の処理は取り消されず");
});

test("changing the saved model only re-reads the pre-approval with a loading state", async ({
  page,
  context,
  baseURL,
}) => {
  await page.clock.install();
  await openFixture({ page, context, baseURL });
  const nav = page.getByRole("navigation", { name: "画面の切り替え" });
  await nav.getByRole("button", { name: "設定", exact: true }).press("Enter");
  await page
    .getByRole("navigation", { name: "設定の目次" })
    .getByRole("button", { name: "観察仲間", exact: true })
    .press("Enter");
  const settings = page.locator("#settings-companion");
  await settings
    .getByRole("button", { name: "上記の送信先で事前承認する" })
    .press("Enter");
  await expect(settings).toContainText("事前承認済みです");
  const model = settings.getByLabel("観察仲間が使う登録済みモデル");
  await model.selectOption("88888888-8888-4888-8888-888888888888");
  // Hold the approval re-read so the in-flight state is observable.
  await page.evaluate(() => window.companionFixture.holdApprovalRead());
  await settings
    .getByRole("button", { name: "プロフィールを保存" })
    .press("Enter");
  await expect(
    page.locator(".success-toast").getByRole("status"),
  ).toContainText("プロフィールを保存しました。");
  await expect(settings).toContainText("事前承認を読み込んでいます…");
  await expect(settings).not.toContainText("事前承認済みです");
  await page.evaluate(() => window.companionFixture.releaseApprovalRead());
  // The saved model changed, so the old pre-approval no longer applies.
  await expect(settings).toContainText("事前承認は失効しました");
  await expect(settings).not.toContainText("事前承認済みです");
});
