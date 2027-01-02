import { expect, test } from "@playwright/test";

async function open(page, context, baseURL, query = "") {
  await context.route("**/*", (route) =>
    new URL(route.request().url()).origin === baseURL
      ? route.continue()
      : route.abort(),
  );
  await page.goto(
    `/ui/tests/fixtures/resource-ui.html?scene=onboarding-discovery${query}`,
  );
  await page.waitForFunction(() => Boolean(window.onboardingSnapshot));
  await page
    .getByRole("button", { name: "観察をはじめる準備", exact: true })
    .click();
  return page.getByRole("region", { name: "観察をはじめる準備" });
}

const calls = (page) => page.evaluate(() => window.onboardingCalls);
const registration = (page) =>
  page.getByRole("dialog", { name: "モデルを登録" });
const getList = (dialog) =>
  dialog.getByRole("button", { name: "モデル一覧を取得", exact: true });
const editConnection = (surface) =>
  surface.getByRole("button", { name: "接続先を編集", exact: true });
const connectionEditor = (page, name = "東の接続先") =>
  page.getByRole("dialog", { name: `${name}の設定`, exact: true });
const guideHeading = (guide) =>
  guide.getByRole("heading", { name: "観察をはじめる準備" });
const saveConnection = (dialog) =>
  dialog.getByRole("button", { name: "接続先を保存" });
const fixedUrl = "https://corrected.invalid/v1";

test("connection correction from preparation recovers from a route resolution failure", async ({
  page,
  context,
  baseURL,
}) => {
  await page.setViewportSize({ width: 360, height: 600 });
  const guide = await open(page, context, baseURL);
  expect(
    await page.evaluate(() => window.onboardingSnapshot.catalog.world),
  ).toBeNull();
  const approve = guide.getByRole("button", { name: "送信先を承認" });
  await expect(approve).toBeEnabled();
  await expect(editConnection(guide)).toBeEnabled();
  expect(await calls(page)).toEqual([]);
  await page.evaluate(() => {
    window.discovery.unresolvedUrl = "https://fixture-0.invalid/v1";
  });
  await approve.press("Enter");
  const approval = page.getByRole("dialog", { name: "送信先を承認" });
  const review = approval.getByRole("button", { name: "現在の経路を確認" });
  const confirm = approval.getByRole("button", {
    name: "表示した送信先を承認",
  });
  await review.click();
  await expect(approval.getByRole("alert")).toContainText(
    "アドレスを解決できませんでした",
  );
  await expect(approval).toContainText("準備画面に戻り");
  await approval.press("Escape");
  await expect(guideHeading(guide)).toBeFocused();
  await expect(page.getByText(/アドレスを解決できませんでした/)).toHaveCount(0);
  await editConnection(guide).press("Enter");
  const editor = connectionEditor(page);
  await expect(editor.getByLabel("接続名")).toBeFocused();
  await editor.getByLabel("送信先のAPI URL").fill(fixedUrl);
  await saveConnection(editor).click();
  await expect(guideHeading(guide)).toBeFocused();
  await expect(
    page
      .getByRole("status")
      .filter({ hasText: "接続先の変更を受け付けました。" }),
  ).toHaveCount(1);
  await approve.click();
  await expect(confirm).toHaveCount(0);
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "review_connection_route",
    "apply_change",
  ]);
  await review.click();
  await expect(approval).toContainText(fixedUrl);
  await confirm.click();
  await guide.getByRole("button", { name: "モデル一覧の取得へ" }).click();
  await getList(registration(page)).click();
  await listing(registration(page)).selectOption("listed-model");
  await registration(page)
    .getByRole("button", { name: "モデル情報を保存" })
    .click();
  await expect(guide).toContainText("listed-model");
  const sent = await calls(page);
  expect(sent.map(({ command }) => command)).toEqual([
    "review_connection_route",
    "apply_change",
    "review_connection_route",
    "approve_connection_route",
    "list_connection_models",
    "apply_change",
  ]);
  expect(sent[1].args).toMatchObject({
    expectedAccepted: 1,
    expectedApplied: 1,
    value: { kind: "Connection", value: { id: "fixture-east", url: fixedUrl } },
  });
  expect(sent[2].args).toMatchObject({
    connectionId: "fixture-east",
    connectionRevision: 2,
  });
  expect(sent[3].args.reviewId).toContain(fixedUrl);
  expect(sent[4].args).toMatchObject({
    connectionId: "fixture-east",
    connectionRevision: 2,
  });
  expect(sent[5].args.value.value.connectionId).toBe("fixture-east");
});

test("an approved connection edit discards old candidates and rechecks approval after application", async ({
  page,
  context,
  baseURL,
}) => {
  const guide = await open(page, context, baseURL, "&approved");
  await guide.getByRole("button", { name: "モデル一覧の取得へ" }).click();
  const dialog = registration(page);
  await getList(dialog).click();
  await expect(listing(dialog)).toBeVisible();
  await dialog.press("Escape");
  await editConnection(guide).click();
  const editor = connectionEditor(page);
  await editor.getByLabel("送信先のAPI URL").fill(fixedUrl);
  await page.evaluate(() => {
    window.discovery.deferConnectionEdit = true;
    window.discovery.failRead = true;
  });
  await saveConnection(editor).click();
  await expect(editor.getByRole("alert")).toContainText("操作は受け付けました");
  await expect(saveConnection(editor)).toBeDisabled();
  await editor.getByRole("button", { name: "状態を読み込み直す" }).click();
  await expect(guideHeading(guide)).toBeFocused();
  await expect(guide).toContainText(
    "接続先の変更が反映されるまでお待ちください",
  );
  const approve = guide.getByRole("button", { name: "送信先を承認" });
  await expect(approve).toHaveCount(0);
  await expect(
    guide.getByRole("button", { name: "モデルを登録" }),
  ).toBeDisabled();
  await editSnapshot(page, () => window.discovery.applyConnectionEdit());
  await expect(approve).toBeEnabled();
  await approve.click();
  const approval = page.getByRole("dialog", { name: "送信先を承認" });
  const confirm = approval.getByRole("button", {
    name: "表示した送信先を承認",
  });
  await expect(confirm).toHaveCount(0);
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "list_connection_models",
    "apply_change",
  ]);
  await approval.getByRole("button", { name: "現在の経路を確認" }).click();
  await expect(approval).toContainText(fixedUrl);
  await confirm.click();
  await guide.getByRole("button", { name: "モデル一覧の取得へ" }).click();
  await expect(listing(dialog)).toHaveCount(0);
  await expect(getList(dialog)).toBeEnabled();
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "list_connection_models",
    "apply_change",
    "review_connection_route",
    "approve_connection_route",
  ]);
});

test("preparation edit uses the displayed ID even when equally named connections reorder", async ({
  page,
  context,
  baseURL,
}) => {
  const guide = await open(page, context, baseURL, "&approved");
  await editSnapshot(page, () => {
    for (const connection of window.onboardingSnapshot.catalog.connections)
      connection.name = "同名の接続先";
  });
  await expect(guide).toContainText("同名の接続先");
  await page.setViewportSize({ width: 500, height: 720 });
  await page.evaluate(() => {
    document.documentElement.style.zoom = "125%";
  });
  const editor = connectionEditor(page, "同名の接続先");
  const url = editor.getByLabel("送信先のAPI URL");
  await editConnection(guide).press("Enter");
  await expect(url).toHaveValue("https://fixture-0.invalid/v1");
  expect(
    await editor.evaluate(
      (element) => element.scrollWidth <= element.clientWidth,
    ),
  ).toBe(true);
  await url.fill(fixedUrl);
  await editSnapshot(page, () =>
    window.onboardingSnapshot.catalog.connections.reverse(),
  );
  await expect(page.locator(".connection-card").first()).toContainText(
    "https://fixture-1.invalid/v1",
  );
  await expect(url).toHaveValue(fixedUrl);
  await editor
    .getByRole("button", { name: "同名の接続先の設定を閉じる" })
    .click();
  await expect(guideHeading(guide)).toBeFocused();
  expect(await calls(page)).toEqual([]);

  await editConnection(guide).press("Enter");
  await expect(url).toHaveValue("https://fixture-1.invalid/v1");
  await url.fill(fixedUrl);
  await editor.press("Escape");
  await expect(guideHeading(guide)).toBeFocused();
  expect(await calls(page)).toEqual([]);

  await editConnection(guide).press("Enter");
  await expect(url).toHaveValue("https://fixture-1.invalid/v1");
  await editSnapshot(page, () =>
    window.onboardingSnapshot.catalog.connections.reverse(),
  );
  await expect(page.locator(".connection-card").first()).toContainText(
    "https://fixture-0.invalid/v1",
  );
  await url.fill(fixedUrl);
  await saveConnection(editor).press("Enter");
  await expect(guideHeading(guide)).toBeFocused();
  const sent = await calls(page);
  expect(sent).toHaveLength(1);
  expect(sent[0].args.value.value).toMatchObject({
    id: "fixture-west",
    url: fixedUrl,
  });
  expect(
    await page.evaluate(() => window.onboardingSnapshot.catalog.connections),
  ).toMatchObject([
    { id: "fixture-east", revision: 1, url: "https://fixture-0.invalid/v1" },
    { id: "fixture-west", revision: 2, url: fixedUrl },
  ]);
});

for (const remove of [false, true]) {
  test(`preparation never saves over a ${remove ? "removed" : "revised"} target after a pending read`, async ({
    page,
    context,
    baseURL,
  }) => {
    const guide = await open(page, context, baseURL);
    const editor = connectionEditor(page);
    await editConnection(guide).click();
    await editor.getByLabel("送信先のAPI URL").fill(fixedUrl);
    await editSnapshot(page, () => {
      window.discovery.holdRead = true;
    });
    await page.waitForFunction(() => Boolean(window.discovery.releaseRead));
    await saveConnection(editor).click();
    await expect(
      editor.getByRole("button", { name: "処理の停止を要求" }),
    ).toBeVisible();
    await page.evaluate((remove) => {
      const snapshot = window.onboardingSnapshot;
      if (remove) {
        snapshot.catalog.connections.shift();
      } else {
        const connection = snapshot.catalog.connections[0];
        connection.revision = 2;
        connection.url = "https://revised-elsewhere.invalid/v1";
        snapshot.targets = [
          {
            target: `connection:${connection.id}`,
            acceptedRevision: 2,
            appliedRevision: 2,
            preview: null,
          },
        ];
      }
      window.discovery.releaseRead();
    }, remove);
    if (remove) {
      await expect(guideHeading(guide)).toBeFocused();
      await expect(guide.getByRole("alert")).toContainText(
        "対象の接続先が見つかりません",
      );
      await expect(guide).toContainText("西の接続先");
      await expect(page.getByRole("dialog")).toHaveCount(0);
      await page.getByRole("button", { name: "設定", exact: true }).click();
      await expect(page.getByText(/対象の接続先が見つかりません/)).toHaveCount(
        0,
      );
    } else {
      await expect(editor.getByRole("alert")).toContainText(
        "操作を開き直してください",
      );
      await expect(saveConnection(editor)).toBeDisabled();
      await expect(editor.getByLabel("送信先のAPI URL")).toHaveValue(fixedUrl);
      await editor.press("Escape");
      await expect(guideHeading(guide)).toBeFocused();
      await editConnection(guide).click();
      await expect(editor.getByLabel("送信先のAPI URL")).toHaveValue(
        "https://revised-elsewhere.invalid/v1",
      );
    }
    expect(await calls(page)).toEqual([]);
  });
}

test("busy preparation and a rejected edit preserve explicit settings operations", async ({
  page,
  context,
  baseURL,
}) => {
  const guide = await open(page, context, baseURL);
  await editSnapshot(page, () => {
    window.onboardingSnapshot.busy = true;
  });
  await expect(editConnection(guide)).toBeDisabled();
  await expect(
    guide.getByRole("button", { name: "送信先を承認" }),
  ).toBeDisabled();
  await editSnapshot(page, () => {
    window.onboardingSnapshot.busy = false;
  });
  await page.getByRole("button", { name: "設定", exact: true }).click();
  await editConnection(card(page, "西")).click();
  const editor = connectionEditor(page, "西の接続先");
  const url = editor.getByLabel("送信先のAPI URL");
  await url.fill(fixedUrl);
  await page.evaluate(() => {
    window.discovery.holdConnectionEdit = true;
    window.discovery.rejectConnectionEdit = true;
  });
  await saveConnection(editor).press("Enter");
  await page.waitForFunction(() =>
    Boolean(window.discovery.releaseConnectionEdit),
  );
  await expect(saveConnection(editor)).toBeDisabled();
  await editor.press("Escape");
  await expect(editor).toBeVisible();
  await page.evaluate(() => window.discovery.releaseConnectionEdit());
  await expect(editor.getByRole("alert")).toContainText(
    "別の処理や設定の変更がありました",
  );
  await expect(url).toHaveValue(fixedUrl);
  await expect(card(page, "西")).toContainText("https://fixture-1.invalid/v1");
  await page.evaluate(() => {
    window.discovery.holdConnectionEdit = false;
    window.discovery.rejectConnectionEdit = false;
  });
  await saveConnection(editor).click();
  await expect(editor).toHaveCount(0);
  await expect(card(page, "西")).toContainText(fixedUrl);
  await expect(editConnection(card(page, "西"))).toBeFocused();
  await expect(guide).toHaveCount(0);
  expect(
    (await calls(page)).map(({ command, args }) => [
      command,
      args.value.value.id,
    ]),
  ).toEqual([
    ["apply_change", "fixture-west"],
    ["apply_change", "fixture-west"],
  ]);
});

test("a world-only next step does not select an arbitrary connection for editing", async ({
  page,
  context,
  baseURL,
}) => {
  const guide = await open(page, context, baseURL, "&existing-model&approved");
  await editSnapshot(page, () => {
    window.onboardingSnapshot.observationWorlds = [];
  });
  await expect(
    guide.getByRole("button", { name: "サンプルを確認" }),
  ).toBeEnabled();
  await expect(editConnection(guide)).toHaveCount(0);
  expect(await calls(page)).toEqual([]);
});

test("Stop keeps its receipt in the guided editor and cancels a save waiting for a read", async ({
  page,
  context,
  baseURL,
}) => {
  const guide = await open(page, context, baseURL);
  await editConnection(guide).click();
  const editor = connectionEditor(page);
  const url = editor.getByLabel("送信先のAPI URL");
  await url.fill(fixedUrl);
  await editSnapshot(page, () => {
    window.discovery.holdRead = true;
  });
  await page.waitForFunction(() => Boolean(window.discovery.releaseRead));
  await saveConnection(editor).click();
  await page
    .getByRole("dialog", { name: "準備の処理中" })
    .getByRole("button", { name: "処理の停止を要求" })
    .click();
  await expect
    .poll(() => calls(page))
    .toMatchObject([
      { command: "simulation_control", args: { action: "Stop" } },
    ]);
  await page.evaluate(() => window.discovery.releaseRead());
  const receipt = "停止を要求しました。確定済みの結果と保留は維持しています。";
  await expect(editor.getByRole("status")).toHaveText(receipt);
  await expect(url).toHaveValue(fixedUrl);
  await expect(saveConnection(editor)).toBeEnabled();
  await editor.press("Escape");
  await expect(guideHeading(guide)).toBeFocused();
  await expect(page.getByText(receipt, { exact: true })).toHaveCount(0);
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "simulation_control",
  ]);
});

test("a late snapshot retry does not return to a guide the user has left", async ({
  page,
  context,
  baseURL,
}) => {
  const guide = await open(page, context, baseURL);
  await editConnection(guide).click();
  const editor = connectionEditor(page);
  await editor.getByLabel("送信先のAPI URL").fill(fixedUrl);
  await page.evaluate(() => {
    window.discovery.failRead = true;
  });
  await saveConnection(editor).click();
  await expect(editor.getByRole("alert")).toContainText("操作は受け付けました");
  await editor.press("Escape");
  await expect(guideHeading(guide)).toBeFocused();
  const settings = page.getByRole("button", { name: "設定", exact: true });
  await settings.click();
  const refresh = page.getByRole("button", { name: "状態を読み込み直す" });
  await refresh.click();
  await expect(refresh).toHaveCount(0);
  await expect(settings).toHaveAttribute("aria-current", "page");
  await expect(card(page, "東")).toContainText(fixedUrl);
  await expect(guide).toHaveCount(0);
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "apply_change",
  ]);
});

test("preparation still opens registration with no editable connection", async ({
  page,
  context,
  baseURL,
}) => {
  const guide = await open(page, context, baseURL);
  await editSnapshot(page, () => {
    window.onboardingSnapshot.catalog.connections.length = 0;
  });
  await expect(editConnection(guide)).toHaveCount(0);
  await guide.getByRole("button", { name: "接続先を追加" }).press("Enter");
  await page.getByRole("dialog", { name: "接続先を追加" }).press("Escape");
  await expect(guideHeading(guide)).toBeFocused();
  expect(await calls(page)).toEqual([]);
});

for (const width of [500, 1182]) {
  test(`first model uses explicit approval, discovery and selection at ${width}px`, async ({
    page,
    context,
    baseURL,
  }) => {
    await page.setViewportSize({ width, height: 832 });
    const guide = await open(page, context, baseURL);
    await guide.getByRole("button", { name: "送信先を承認" }).press("Enter");
    const approval = page.getByRole("dialog", { name: "送信先を承認" });
    expect(await calls(page)).toEqual([]);
    await approval.getByRole("button", { name: "現在の経路を確認" }).click();
    await expect(approval.getByText("HTTPS", { exact: true })).toBeVisible();
    await expect(approval.getByText("認証なし", { exact: true })).toBeVisible();
    await expect(
      approval.getByRole("combobox", { name: "平文送信" }),
    ).toHaveCount(0);
    await expect(approval.getByRole("checkbox")).toHaveCount(0);
    await expect(approval.getByText(/平文で送られ/)).toHaveCount(0);
    await approval
      .getByRole("button", { name: "表示した送信先を承認" })
      .click();
    await expect(
      guide.getByRole("heading", { name: "観察をはじめる準備" }),
    ).toBeFocused();
    await guide.getByRole("button", { name: "モデル一覧の取得へ" }).click();
    const dialog = registration(page);
    await expect(dialog).toContainText("東の接続先");
    expect((await calls(page)).map(({ command }) => command)).toEqual([
      "review_connection_route",
      "approve_connection_route",
    ]);
    await getList(dialog).press("Enter");
    await dialog.getByLabel("取得したモデル").selectOption("listed-model");
    await expect(
      dialog.getByLabel("文脈容量（入力と出力の合計・トークン）"),
    ).toHaveValue("8192");
    await dialog.getByRole("button", { name: "モデル情報を保存" }).click();
    await expect(guide).toContainText("listed-model");
    const sent = await calls(page);
    expect(sent.map(({ command }) => command)).toEqual([
      "review_connection_route",
      "approve_connection_route",
      "list_connection_models",
      "apply_change",
    ]);
    expect(sent[0].args).toMatchObject({
      connectionId: "fixture-east",
      connectionRevision: 1,
    });
    expect(sent[2].args.connectionId).toBe("fixture-east");
    expect(sent[3].args.value.value).toMatchObject({
      connectionId: "fixture-east",
      modelId: "listed-model",
      contextLimit: 8192,
      maxOutput: 1024,
    });
  });
}

test("first model reuses an existing approval and returns to the guide on cancel", async ({
  page,
  context,
  baseURL,
}) => {
  const guide = await open(page, context, baseURL, "&approved");
  await guide.getByRole("button", { name: "モデル一覧の取得へ" }).click();
  await expect(getList(registration(page))).toBeEnabled();
  expect(await calls(page)).toEqual([]);
  await registration(page).press("Escape");
  await expect(
    guide.getByRole("heading", { name: "観察をはじめる準備" }),
  ).toBeFocused();
});

const listCalls = async (page) =>
  (await calls(page)).filter(
    ({ command }) => command === "list_connection_models",
  );
const listing = (dialog) => dialog.getByLabel("取得したモデル");
const retry = (dialog) => dialog.getByRole("button", { name: "もう一度取得" });
const card = (page, direction) =>
  page.getByRole("article", { name: `${direction}の接続先` });

const reviewRoute = (dialog) =>
  dialog.getByRole("button", { name: "現在の経路を確認" });
const confirmRoute = (dialog) =>
  dialog.getByRole("button", { name: "表示した送信先を承認" });
const plaintextApprove = (dialog) =>
  dialog.getByRole("button", { name: "平文送信を承認" });
const keyPlaintextConsent = (dialog) =>
  dialog.getByRole("checkbox", {
    name: "この接続専用の制限付きAPIキーを平文で送信することに同意する",
  });
const plaintextSelect = (dialog) =>
  dialog.getByRole("combobox", { name: "平文送信" });
const approvalDialog = (page) =>
  page.getByRole("dialog", { name: "送信先を承認" });

for (const entry of ["guide", "settings", "registration"]) {
  for (const auth of ["none", "bearer"]) {
    const authLabel = auth === "bearer" ? "APIキー認証" : "認証なし";
    const consent = auth === "bearer" ? "DedicatedKeyAndBody" : "BodyOnly";
    test(`HTTP route facts and explicit consent from ${entry} with ${authLabel}`, async ({
      page,
      context,
      baseURL,
    }) => {
      await page.setViewportSize({ width: 320, height: 700 });
      const guide = await open(
        page,
        context,
        baseURL,
        `&http-route${auth === "bearer" ? "&bearer-route" : ""}`,
      );
      const east = card(page, "東");
      const origin = entry === "guide" ? guide : east;
      if (entry !== "guide")
        await page.getByRole("button", { name: "設定", exact: true }).click();
      const approval =
        entry === "registration" ? registration(page) : approvalDialog(page);
      const opener =
        entry === "registration"
          ? east.getByRole("button", { name: "モデルを登録", exact: true })
          : origin.getByRole("button", { name: "送信先を承認", exact: true });
      async function openApproval() {
        await opener.press("Enter");
        if (entry === "registration") {
          await approval
            .getByRole("button", { name: "送信先を承認", exact: true })
            .press("Enter");
        }
      }

      await openApproval();
      expect(await calls(page)).toEqual([]);
      await expect(plaintextSelect(approval)).toHaveCount(0);
      await expect(plaintextApprove(approval)).toHaveCount(0);
      await expect(confirmRoute(approval)).toHaveCount(0);
      await expect(keyPlaintextConsent(approval)).toHaveCount(0);
      await reviewRoute(approval).press("Enter");
      await expect(
        approval.getByText("HTTP（暗号化なし）", { exact: true }),
      ).toBeVisible();
      await expect(
        approval.getByText(authLabel, { exact: true }),
      ).toBeVisible();
      await expect(
        approval.locator("dd").filter({ hasText: /a-long-fixture-name/ }),
      ).toBeVisible();
      await expect(
        approval.getByText("192.168.1.2", { exact: true }),
      ).toBeVisible();
      await expect(
        approval.getByText("192.168.1.3", { exact: true }),
      ).toBeVisible();
      await expect(
        approval.locator("dd").filter({ hasText: /^fixture$/ }),
      ).toBeVisible();
      await expect(
        approval.locator("dd").filter({ hasText: /^7$/ }),
      ).toBeVisible();
      await expect(plaintextSelect(approval)).toHaveCount(0);
      await expect(confirmRoute(approval)).toHaveCount(0);
      const accept = plaintextApprove(approval);
      await expect(accept).toBeVisible();
      await expect(accept).toHaveAccessibleDescription(
        /住人設定・記憶・会話.*盗み見や改ざん/,
      );
      if (auth === "none") {
        await expect(accept).toBeEnabled();
        await expect(
          approval.getByText(/認証にAPIキーを使いません/),
        ).toBeVisible();
        await expect(keyPlaintextConsent(approval)).toHaveCount(0);
        await reviewRoute(approval).focus();
        await page.keyboard.press("Tab");
        await expect(accept).toBeFocused();
      } else {
        const key = keyPlaintextConsent(approval);
        await expect(key).not.toBeChecked();
        await expect(accept).toBeDisabled();
        await expect(key).toHaveAccessibleDescription(
          /HTTPSを推奨.*APIキーも平文.*接続専用の制限付きAPIキー/,
        );
        await expect(accept).toHaveAccessibleDescription(
          /本文とAPIキー.*盗み見や改ざん/,
        );
        await reviewRoute(approval).focus();
        await page.keyboard.press("Tab");
        await expect(key).toBeFocused();
        await page.keyboard.press("Space");
        await expect(key).toBeChecked();
        await expect(accept).toBeEnabled();
        expect((await calls(page)).map(({ command }) => command)).toEqual([
          "review_connection_route",
        ]);
        expect(
          await page.evaluate(
            () =>
              window.onboardingSnapshot.connectionDiscovery[0].approvalRevision,
          ),
        ).toBeNull();
        await page.keyboard.press("Tab");
        await expect(accept).toBeFocused();
      }
      expect(
        await approval.evaluate((node) => node.scrollWidth),
      ).toBeLessThanOrEqual(
        await approval.evaluate((node) => node.clientWidth + 1),
      );
      await approval.evaluate((node) => (node.style.fontSize = "200%"));
      const focusable =
        auth === "bearer" ? keyPlaintextConsent(approval) : accept;
      await focusable.scrollIntoViewIfNeeded();
      await expect(focusable).toBeInViewport();
      const overflowing = await approval.evaluate((node) =>
        [
          node,
          ...node.querySelectorAll("button, dl, dd, p, select, input, label"),
        ]
          .filter((element) => element.scrollWidth > element.clientWidth + 1)
          .map((element) => element.tagName),
      );
      expect(overflowing).toEqual([]);
      await approval.evaluate((node) => (node.style.fontSize = ""));
      await accept.press("Escape");
      await expect(approval).not.toBeVisible();
      if (entry === "guide") await expect(guideHeading(guide)).toBeFocused();
      else await expect(opener).toBeFocused();
      expect((await calls(page)).map(({ command }) => command)).toEqual([
        "review_connection_route",
      ]);
      expect(
        await page.evaluate(
          () =>
            window.onboardingSnapshot.connectionDiscovery[0].approvalRevision,
        ),
      ).toBeNull();

      await openApproval();
      await expect(plaintextApprove(approval)).toHaveCount(0);
      await expect(confirmRoute(approval)).toHaveCount(0);
      await reviewRoute(approval).press("Enter");
      if (auth === "bearer") {
        const key = keyPlaintextConsent(approval);
        await expect(key).not.toBeChecked();
        await expect(accept).toBeDisabled();
        await key.check();
        await expect(accept).toBeEnabled();
        await reviewRoute(approval).press("Enter");
        await expect(keyPlaintextConsent(approval)).not.toBeChecked();
        await expect(accept).toBeDisabled();
        await keyPlaintextConsent(approval).check();
      } else {
        await expect(accept).toBeEnabled();
      }
      await accept.press("Enter");
      await expect(plaintextApprove(approval)).toHaveCount(0);
      const sent = await calls(page);
      expect(sent.at(-1)).toMatchObject({
        command: "approve_connection_route",
        args: {
          reviewId: expect.stringMatching(/^fixture-east:1:http:\/\//),
          consent,
        },
      });
      expect(
        sent
          .slice(0, -1)
          .every(({ command }) => command === "review_connection_route"),
      ).toBe(true);
      expect(
        sent.filter(({ command }) => command === "approve_connection_route"),
      ).toHaveLength(1);
      expect(
        await page.evaluate(
          () =>
            window.onboardingSnapshot.connectionDiscovery[0].approvalRevision,
        ),
      ).toBe(1);
    });
  }
}

test("unmatched route facts remain unconfirmed and cannot be approved", async ({
  page,
  context,
  baseURL,
}) => {
  const guide = await open(page, context, baseURL, "&http-route&bearer-route");
  await guide.getByRole("button", { name: "送信先を承認" }).press("Enter");
  const dialog = approvalDialog(page);
  const unconfirmed = dialog.getByText(
    "通信方式または認証方式を確認できません。",
    { exact: false },
  );
  for (const override of [
    { authMode: undefined },
    { authMode: "unknown-fixture" },
    { authMode: "none" },
    { plaintext: false },
    { url: "http://other-fixture.invalid/v1" },
    { connectionRevision: 2 },
    { connectionId: "fixture-west" },
  ]) {
    await page.evaluate((value) => {
      window.discovery.routeReviewOverride = value;
    }, override);
    await reviewRoute(dialog).click();
    await expect(unconfirmed).toBeVisible();
    await expect(dialog.getByText("未確認", { exact: true })).toHaveCount(2);
    await expect(dialog.getByText("APIキー認証", { exact: true })).toHaveCount(
      0,
    );
    await expect(
      dialog.getByText("HTTP（暗号化なし）", { exact: true }),
    ).toHaveCount(0);
    await expect(confirmRoute(dialog)).toBeDisabled();
    await expect(plaintextApprove(dialog)).toHaveCount(0);
    await expect(keyPlaintextConsent(dialog)).toHaveCount(0);
    await expect(plaintextSelect(dialog)).toHaveCount(0);
  }
  await dialog.press("Escape");
  await expect(
    guide.getByRole("heading", { name: "観察をはじめる準備" }),
  ).toBeFocused();
  expect((await calls(page)).map(({ command }) => command)).toEqual(
    Array(7).fill("review_connection_route"),
  );
  expect(
    await page.evaluate(
      () => window.onboardingSnapshot.connectionDiscovery[0].approvalRevision,
    ),
  ).toBeNull();
});

test("existing route rejections are shown without saving or starting work", async ({
  page,
  context,
  baseURL,
}) => {
  const guide = await open(page, context, baseURL, "&http-route");
  await guide.getByRole("button", { name: "送信先を承認" }).press("Enter");
  const dialog = approvalDialog(page);
  await page.evaluate(() => {
    window.discovery.routeError = "ConnectionAddressUnresolved";
  });
  await reviewRoute(dialog).press("Enter");
  await expect(dialog.getByRole("alert")).toContainText(
    "アドレスを解決できませんでした",
  );
  await expect(plaintextApprove(dialog)).toHaveCount(0);

  await page.evaluate(() => {
    window.discovery.routeError = null;
    window.discovery.routeReviewOverride = { addresses: ["192.0.2.1"] };
    window.discovery.routeApprovalError = "ConnectionRouteBlocked";
  });
  await reviewRoute(dialog).press("Enter");
  await expect(dialog.getByText("192.0.2.1", { exact: true })).toBeVisible();
  const accept = plaintextApprove(dialog);
  await expect(accept).toBeEnabled();
  await expect(dialog.getByRole("checkbox")).toHaveCount(0);
  await accept.press("Enter");
  await expect(dialog.getByRole("alert")).toContainText(
    "安全条件を満たしていません",
  );
  await dialog.press("Escape");
  const sent = await calls(page);
  expect(sent.map(({ command }) => command)).toEqual([
    "review_connection_route",
    "review_connection_route",
    "approve_connection_route",
  ]);
  expect(sent[2].args.consent).toBe("BodyOnly");
  expect(
    await page.evaluate(
      () => window.onboardingSnapshot.connectionDiscovery[0].approvalRevision,
    ),
  ).toBeNull();
});

test("HTTP key consent resets on expiry, re-review, and authentication change", async ({
  page,
  context,
  baseURL,
}) => {
  await open(page, context, baseURL, "&http-route&bearer-route");
  await page.getByRole("button", { name: "設定", exact: true }).click();
  await card(page, "東")
    .getByRole("button", { name: "送信先を承認", exact: true })
    .press("Enter");
  const dialog = approvalDialog(page);
  await reviewRoute(dialog).press("Enter");
  const accept = plaintextApprove(dialog);
  await keyPlaintextConsent(dialog).check();
  await expect(accept).toBeEnabled();
  await page.evaluate(() => {
    window.discovery.error = "RouteReviewExpired";
  });
  await accept.click();
  await expect(dialog.getByRole("alert")).toContainText("確認期限が切れました");
  await expect(plaintextApprove(dialog)).toHaveCount(0);
  await expect(keyPlaintextConsent(dialog)).toHaveCount(0);
  await page.evaluate(() => {
    window.discovery.error = null;
  });
  await reviewRoute(dialog).press("Enter");
  await expect(keyPlaintextConsent(dialog)).not.toBeChecked();
  await expect(accept).toBeDisabled();
  await keyPlaintextConsent(dialog).check();
  await expect(accept).toBeEnabled();
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "review_connection_route",
    "approve_connection_route",
    "review_connection_route",
  ]);
  await editSnapshot(page, () => {
    const snapshot = window.onboardingSnapshot;
    const connection = snapshot.catalog.connections[0];
    connection.url = "http://changed.fixture.invalid/v1";
    connection.authMode = "none";
    connection.revision = 2;
    snapshot.connectionDiscovery[0].connectionRevision = 2;
  });
  await expect(plaintextApprove(dialog)).toHaveCount(0);
  await expect(keyPlaintextConsent(dialog)).toHaveCount(0);
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "review_connection_route",
    "approve_connection_route",
    "review_connection_route",
  ]);
  await reviewRoute(dialog).press("Enter");
  await expect(dialog.getByText("認証なし", { exact: true })).toBeVisible();
  await expect(keyPlaintextConsent(dialog)).toHaveCount(0);
  await expect(accept).toBeEnabled();
  await expect(accept).toHaveAccessibleDescription(/認証にAPIキーを使いません/);
  await accept.press("Enter");
  await expect(plaintextApprove(dialog)).toHaveCount(0);
  const sent = await calls(page);
  expect(sent.map(({ command }) => command)).toEqual([
    "review_connection_route",
    "approve_connection_route",
    "review_connection_route",
    "review_connection_route",
    "approve_connection_route",
  ]);
  expect(sent[1].args.consent).toBe("DedicatedKeyAndBody");
  expect(sent[4].args).toMatchObject({
    consent: "BodyOnly",
    reviewId: expect.stringContaining("changed.fixture.invalid"),
  });
});

test("unconfirmed HTTPS route facts cannot be approved", async ({
  page,
  context,
  baseURL,
}) => {
  const guide = await open(page, context, baseURL);
  await guide.getByRole("button", { name: "送信先を承認" }).press("Enter");
  const dialog = approvalDialog(page);
  await page.evaluate(() => {
    window.discovery.routeReviewOverride = { authMode: "unknown-fixture" };
  });
  await reviewRoute(dialog).press("Enter");
  await expect(
    dialog.getByText("通信方式または認証方式を確認できません。"),
  ).toBeVisible();
  await expect(dialog.getByText("未確認", { exact: true })).toHaveCount(2);
  await expect(confirmRoute(dialog)).toBeDisabled();
  await expect(plaintextApprove(dialog)).toHaveCount(0);
  await expect(keyPlaintextConsent(dialog)).toHaveCount(0);
  await dialog.press("Escape");
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "review_connection_route",
  ]);
});

async function editSnapshot(page, edit) {
  await page.evaluate(edit);
  await page.evaluate(() =>
    document.dispatchEvent(new Event("visibilitychange")),
  );
}

test("a pending route review shows the Stop receipt and preserves the saved form default", async ({
  page,
  context,
  baseURL,
}) => {
  await open(page, context, baseURL, "&existing-model");
  await editSnapshot(page, () => {
    const settings = window.onboardingSnapshot.settings;
    settings.defaultResidentModelProfileId = "fixture-existing-model";
    settings.defaultResidentModelRevision = 7;
  });
  await page.getByRole("button", { name: "設定", exact: true }).click();
  const savedDefault = page
    .getByText("現在の既定：東の接続先 · saved-model", { exact: true })
    .filter({ visible: true });
  await expect(savedDefault).toBeVisible();
  await card(page, "東").getByRole("button", { name: "送信先を承認" }).click();
  const approval = page.getByRole("dialog", { name: "送信先を承認" });
  const review = approval.getByRole("button", { name: "現在の経路を確認" });
  await page.evaluate(() => {
    window.discovery.holdRoute = true;
  });
  await review.click();
  await page.waitForFunction(() => !!window.discovery.releaseRoute);
  await approval.getByRole("button", { name: "処理の停止を要求" }).click();
  const receipt = "停止を要求しました。確定済みの結果と保留は維持しています。";
  await expect(approval.getByRole("status")).toHaveText(receipt);
  await expect(page.getByText(receipt, { exact: true })).toHaveCount(1);
  await page.evaluate(() => window.discovery.releaseRoute());
  await expect(review).toBeEnabled();
  await expect(approval.getByRole("status")).toHaveText(receipt);
  await expect(
    approval.getByRole("button", { name: "表示した送信先を承認" }),
  ).toHaveCount(0);
  await approval.press("Escape");
  await expect(approval).toBeHidden();
  await expect(
    page.getByText(receipt, { exact: true }).filter({ visible: true }),
  ).toHaveCount(0);
  await expect(savedDefault).toBeVisible();
  expect(
    await page.evaluate(() => {
      const { defaultResidentModelProfileId, defaultResidentModelRevision } =
        window.onboardingSnapshot.settings;
      return { defaultResidentModelProfileId, defaultResidentModelRevision };
    }),
  ).toEqual({
    defaultResidentModelProfileId: "fixture-existing-model",
    defaultResidentModelRevision: 7,
  });
  expect(await calls(page)).toMatchObject([
    { command: "review_connection_route" },
    { command: "simulation_control", args: { action: "Stop" } },
  ]);
});

test("a route review arriving after Stop is discarded until a new explicit review", async ({
  page,
  context,
  baseURL,
}) => {
  const guide = await open(page, context, baseURL);
  await guide.getByRole("button", { name: "送信先を承認" }).click();
  const approval = page.getByRole("dialog", { name: "送信先を承認" });
  const review = approval.getByRole("button", { name: "現在の経路を確認" });
  const accept = approval.getByRole("button", { name: "表示した送信先を承認" });
  await page.evaluate(() => {
    window.discovery.holdRoute = true;
  });
  await review.click();
  await page.waitForFunction(() => !!window.discovery.releaseRoute);
  await approval.getByRole("button", { name: "処理の停止を要求" }).click();
  await expect
    .poll(() => calls(page))
    .toMatchObject([
      { command: "review_connection_route" },
      { command: "simulation_control", args: { action: "Stop" } },
    ]);
  await page.evaluate(() => {
    window.discovery.holdRoute = false;
    window.discovery.releaseRoute();
  });
  await expect(review).toBeEnabled();
  await expect(accept).toHaveCount(0);
  await expect(approval.getByText("192.0.2.1")).toHaveCount(0);
  await review.click();
  await expect(accept).toBeEnabled();
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "review_connection_route",
    "simulation_control",
    "review_connection_route",
  ]);
  await accept.click();
  await expect(approval).toBeHidden();
  await expect(guide).toBeVisible();
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "review_connection_route",
    "simulation_control",
    "review_connection_route",
    "approve_connection_route",
  ]);
});

for (const entry of ["guide", "settings", "registration"]) {
  test(`corrected HTTP route and scoped approval failure from ${entry}`, async ({
    page,
    context,
    baseURL,
  }) => {
    const guide = await open(page, context, baseURL, "&bearer-route");
    const east = card(page, "東");
    const origin = entry === "guide" ? guide : east;
    if (entry !== "guide") {
      await page.getByRole("button", { name: "設定", exact: true }).click();
    }
    const approval =
      entry === "registration" ? registration(page) : approvalDialog(page);
    async function openApproval() {
      if (entry === "registration") {
        await east
          .getByRole("button", { name: "モデルを登録", exact: true })
          .click();
        await approval
          .getByRole("button", { name: "送信先を承認", exact: true })
          .click();
      } else {
        await origin
          .getByRole("button", { name: "送信先を承認", exact: true })
          .click();
      }
    }
    await page.evaluate(() => {
      window.discovery.unresolvedUrl = "https://fixture-0.invalid/v1";
    });
    await openApproval();
    await reviewRoute(approval).click();
    const failure = /接続先のアドレスを解決できませんでした/;
    await expect(approval.getByRole("alert")).toContainText(failure);
    await expect(page.getByText(failure).filter({ visible: true })).toHaveCount(
      1,
    );
    await approval.press("Escape");
    await expect(page.getByText(failure).filter({ visible: true })).toHaveCount(
      0,
    );
    await expect(card(page, "西").getByText(failure)).toHaveCount(0);
    const corrected = "http://corrected.fixture.invalid/v1";
    await editConnection(origin).click();
    const editor = connectionEditor(page);
    await editor.getByLabel("送信先のAPI URL").fill(corrected);
    await editor.getByRole("button", { name: "接続先を保存" }).click();
    await expect(editor).toBeHidden();
    await openApproval();
    await expect(approval.getByText(failure)).toHaveCount(0);
    await expect(plaintextApprove(approval)).toHaveCount(0);
    await reviewRoute(approval).click();
    await expect(
      approval.locator("dd").filter({ hasText: corrected }),
    ).toBeVisible();
    await expect(
      approval.getByText("HTTP（暗号化なし）", { exact: true }),
    ).toBeVisible();
    await expect(
      approval.getByText("APIキー認証", { exact: true }),
    ).toBeVisible();
    await expect(plaintextSelect(approval)).toHaveCount(0);
    const key = keyPlaintextConsent(approval);
    const accept = plaintextApprove(approval);
    await expect(key).not.toBeChecked();
    await expect(accept).toBeDisabled();
    await expect(key).toHaveAccessibleDescription(
      /本文とAPIキーが暗号化されません。.*HTTPでキーを送るには.*接続専用の制限付きAPIキー/,
    );
    await key.check();
    await expect(accept).toBeEnabled();
    expect((await calls(page)).map(({ command }) => command)).toEqual([
      "review_connection_route",
      "apply_change",
      "review_connection_route",
    ]);
    const privateDetail = "SYNTHETIC_PRIVATE_APPROVAL_DETAIL";
    await page.evaluate((detail) => {
      window.discovery.routeApprovalError = detail;
    }, privateDetail);
    await accept.click();
    await expect(approval.getByRole("alert")).toContainText(
      "原因を特定できませんでした",
    );
    await expect(
      page.getByRole("alert").filter({ hasText: "原因を特定できませんでした" }),
    ).toHaveCount(1);
    await expect(page.locator("body")).not.toContainText(privateDetail);
    await expect(key).toBeChecked();
    await expect(key).toHaveAccessibleDescription(/APIキーも平文/);
    expect(
      await page.evaluate(
        () => window.onboardingSnapshot.connectionDiscovery[0].approvalRevision,
      ),
    ).toBeNull();
    await page.evaluate(() => {
      window.discovery.routeApprovalError = null;
    });
    await accept.click();
    await expect(plaintextApprove(approval)).toHaveCount(0);
    const sent = await calls(page);
    expect(sent.map(({ command }) => command)).toEqual([
      "review_connection_route",
      "apply_change",
      "review_connection_route",
      "approve_connection_route",
      "approve_connection_route",
    ]);
    expect(sent[2].args).toMatchObject({
      connectionId: "fixture-east",
      connectionRevision: 2,
    });
    for (const { args } of sent.slice(3)) {
      expect(args).toMatchObject({
        reviewId: `fixture-east:2:${corrected}`,
        consent: "DedicatedKeyAndBody",
      });
    }
  });
}

test("connection URL errors identify the field and clear on correction or cancellation", async ({
  page,
  context,
  baseURL,
}) => {
  await open(page, context, baseURL);
  await page.getByRole("button", { name: "設定", exact: true }).click();
  const add = page.getByRole("button", { name: "接続先を追加" });
  await add.click();
  const editor = page.getByRole("dialog", { name: "接続先を追加" });
  const url = editor.getByLabel("送信先のAPI URL");
  const save = editor.getByRole("button", { name: "接続先を保存" });
  await editor.getByLabel("接続名").fill("合成接続先");
  await url.fill("invalid-url");
  await save.click();
  await expect(url).toHaveAttribute("aria-invalid", "true");
  await expect(url).toHaveAccessibleDescription(/URLを入力/);
  await expect(url).toBeFocused();
  expect(await calls(page)).toEqual([]);
  await editor.press("Escape");
  await add.click();
  await expect(url).not.toHaveAttribute("aria-invalid", "true");
  await save.click();
  await expect(url).toHaveAttribute("aria-invalid", "true");
  await url.fill("https://corrected.fixture.invalid/v1");
  await expect(url).not.toHaveAttribute("aria-invalid", "true");
  await save.click();
  await expect
    .poll(async () => (await calls(page)).map(({ command }) => command))
    .toEqual(["apply_change"]);
});

test("an output limit beyond the model context identifies the output input", async ({
  page,
  context,
  baseURL,
}) => {
  await open(page, context, baseURL, "&approved");
  await page.getByRole("button", { name: "設定", exact: true }).click();
  await card(page, "東")
    .getByRole("button", { name: "モデルを登録", exact: true })
    .click();
  const editor = registration(page);
  await editor.getByLabel("モデルID", { exact: true }).fill("synthetic-model");
  await editor
    .getByLabel("文脈容量（入力と出力の合計・トークン）")
    .fill("4096");
  const output = editor.getByLabel("最大出力トークン数（推論を含む）");
  const save = editor.getByRole("button", { name: "モデル情報を保存" });
  await output.fill("8192");
  await expect(output).toHaveAttribute("aria-invalid", "true");
  await expect(output).toHaveAccessibleDescription(
    /コンテキスト容量より小さく/,
  );
  await expect(save).toBeDisabled();
  expect(await calls(page)).toEqual([]);
  await output.fill("2048");
  await expect(output).not.toHaveAttribute("aria-invalid", "true");
  await save.click();
  await expect(editor).toBeHidden();
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "apply_change",
  ]);
});

test("a route preview for an older connection revision cannot appear beside the new URL", async ({
  page,
  context,
  baseURL,
}) => {
  await open(page, context, baseURL);
  await page.getByRole("button", { name: "設定", exact: true }).click();
  await page.evaluate(() => {
    window.discovery.holdRoute = true;
  });
  await card(page, "東").getByRole("button", { name: "送信先を承認" }).click();
  const approval = page.getByRole("dialog", { name: "送信先を承認" });
  const review = approval.getByRole("button", { name: "現在の経路を確認" });
  await review.click();
  await page.waitForFunction(() => window.discovery.releaseRoute);
  await page.evaluate(() => {
    const [connection] = window.onboardingSnapshot.catalog.connections;
    connection.revision++;
    connection.url = "https://latest.fixture.invalid/v1";
    window.onboardingSnapshot.connectionDiscovery[0].connectionRevision =
      connection.revision;
    window.discovery.releaseRoute();
  });
  await expect(review).toBeEnabled();
  await expect(
    approval.getByRole("button", { name: "表示した送信先を承認" }),
  ).toHaveCount(0);
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "review_connection_route",
  ]);
});

test("delayed route errors cannot move to a reopened dialog or reveal unknown details", async ({
  page,
  context,
  baseURL,
}) => {
  await open(page, context, baseURL);
  await page.getByRole("button", { name: "設定", exact: true }).click();
  const approve = card(page, "東").getByRole("button", {
    name: "送信先を承認",
  });
  const approval = page.getByRole("dialog", { name: "送信先を承認" });
  const review = approval.getByRole("button", { name: "現在の経路を確認" });
  const failure = /原因を特定できませんでした/;
  await approve.click();
  await page.evaluate(() => {
    window.discovery.routeError = "SYNTHETIC_PRIVATE_DIAGNOSTIC";
  });
  await review.click();
  await expect(approval.getByRole("alert")).toContainText(failure);
  await expect(page.locator("body")).not.toContainText(
    "SYNTHETIC_PRIVATE_DIAGNOSTIC",
  );
  await approval.press("Escape");
  await approve.click();
  await page.evaluate(() => {
    window.discovery.holdRoute = true;
  });
  await review.click();
  await page.waitForFunction(() => window.discovery.releaseRoute);
  await page.evaluate(() => window.discovery.openObservation());
  await expect(
    page.getByRole("button", { name: "箱庭", exact: true }),
  ).toHaveAttribute("aria-current", "page");
  await page.getByRole("button", { name: "設定", exact: true }).click();
  await page.evaluate(() => window.discovery.releaseRoute());
  await expect(approve).toBeEnabled();
  await approve.click();
  await expect(approval.getByText(failure)).toHaveCount(0);
  await expect(page.getByText(failure).filter({ visible: true })).toHaveCount(
    0,
  );
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "review_connection_route",
    "review_connection_route",
  ]);
});

for (const editing of [false, true]) {
  test(`stale candidate is rejected after a pending read during ${editing ? "editing" : "registration"}`, async ({
    page,
    context,
    baseURL,
  }) => {
    await open(
      page,
      context,
      baseURL,
      editing ? "&approved&existing-model" : "&approved",
    );
    await page.getByRole("button", { name: "設定", exact: true }).click();
    const east = card(page, "東");
    await getList(east).click();
    const title = editing ? "モデル情報を編集" : "モデルを登録";
    await east.getByRole("button", { name: title, exact: true }).click();
    const dialog = page.getByRole("dialog", { name: title });
    await listing(dialog).selectOption("listed-model");
    await expect(
      dialog.getByLabel("文脈容量（入力と出力の合計・トークン）"),
    ).toHaveValue("8192");
    await editSnapshot(page, () => {
      window.discovery.holdRead = true;
    });
    await page.waitForFunction(() => Boolean(window.discovery.releaseRead));
    await dialog.getByRole("button", { name: "モデル情報を保存" }).click();
    const stop = dialog.getByRole("button", { name: "処理の停止を要求" });
    await expect(stop).toBeVisible();
    await page.evaluate(() => {
      const snapshot = window.onboardingSnapshot;
      const [connection] = snapshot.catalog.connections;
      connection.url = "https://review-revision.invalid/v1";
      connection.revision++;
      snapshot.connectionDiscovery[0].connectionRevision = connection.revision;
      snapshot.connectionDiscovery[0].approvalRevision = null;
      window.discovery.releaseRead();
    });
    await expect(stop).toHaveCount(0);
    expect((await calls(page)).map(({ command }) => command)).toEqual([
      "list_connection_models",
    ]);
    await expect(dialog.getByRole("alert")).toContainText(
      "設定の変更がありました",
    );
  });
}

test("only the dedicated picker offers candidates and renewed approval clears its selection", async ({
  page,
  context,
  baseURL,
}) => {
  const guide = await open(page, context, baseURL, "&approved");
  await guide.getByRole("button", { name: "モデル一覧の取得へ" }).click();
  const dialog = registration(page);
  await getList(dialog).click();
  const picker = listing(dialog);
  await expect(picker).toBeVisible();
  const id = dialog.getByLabel("モデルID", { exact: true });
  await expect(id).not.toHaveAttribute("list");
  await picker.selectOption("listed-model");
  const contextLimit = dialog.getByLabel(
    "文脈容量（入力と出力の合計・トークン）",
  );
  const outputLimit = dialog.getByLabel("最大出力トークン数");
  await expect(id).toHaveValue("listed-model");
  await expect(contextLimit).toHaveValue("8192");
  await expect(outputLimit).toHaveValue("1024");
  await editSnapshot(page, () => {
    window.onboardingSnapshot.connectionDiscovery[0].approvalRevision++;
  });
  await expect(picker).toHaveCount(0);
  await expect(id).toHaveValue("");
  await expect(contextLimit).toHaveValue("");
  await expect(outputLimit).toHaveValue("");
  await expect(
    dialog.getByRole("button", { name: "モデル情報を保存" }),
  ).toBeDisabled();
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "list_connection_models",
  ]);
});

test("renewed approval drops a listed limit and preserves a typed model ID and overrides", async ({
  page,
  context,
  baseURL,
}) => {
  const guide = await open(page, context, baseURL, "&approved");
  await guide.getByRole("button", { name: "モデル一覧の取得へ" }).click();
  const dialog = registration(page);
  await getList(dialog).click();
  await expect(listing(dialog)).toBeVisible();
  const id = dialog.getByLabel("モデルID", { exact: true });
  const contextLimit = dialog.getByLabel(
    "文脈容量（入力と出力の合計・トークン）",
  );
  const outputLimit = dialog.getByLabel("最大出力トークン数");
  await id.fill("listed-model");
  await expect(contextLimit).toHaveValue("8192");
  await expect(outputLimit).toHaveValue("1024");
  await contextLimit.fill("4096");
  await dialog.getByLabel("出典（任意）").fill("手入力の根拠");
  await editSnapshot(page, () => {
    window.onboardingSnapshot.connectionDiscovery[0].approvalRevision++;
  });
  await expect(listing(dialog)).toHaveCount(0);
  await expect(id).toHaveValue("listed-model");
  await expect(contextLimit).toHaveValue("4096");
  await expect(outputLimit).toHaveValue("");
  await expect(dialog.getByLabel("出典（任意）")).toHaveValue("手入力の根拠");
  await expect(
    dialog.getByRole("button", { name: "モデル情報を保存" }),
  ).toBeDisabled();
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "list_connection_models",
  ]);
  await outputLimit.fill("512");
  await dialog.getByRole("button", { name: "モデル情報を保存" }).click();
  await expect(guide).toContainText("listed-model");
  const sent = await calls(page);
  expect(sent.map(({ command }) => command)).toEqual([
    "list_connection_models",
    "apply_change",
  ]);
  expect(sent[1].args.value.value).toMatchObject({
    modelId: "listed-model",
    contextLimit: 4096,
    maxOutput: 512,
  });
});

test("Bearer discovery uses current key metadata and drops candidates when it changes", async ({
  page,
  context,
  baseURL,
}) => {
  const guide = await open(page, context, baseURL, "&approved");
  await editSnapshot(page, () => {
    const snapshot = window.onboardingSnapshot;
    snapshot.catalog.connections[0].authMode = "bearer";
    snapshot.credentialStates = [
      {
        connectionId: "fixture-east",
        metadata: {
          revision: 1,
          connectionRevision: 1,
          state: "RequiresRebind",
          cleanupPending: false,
        },
      },
    ];
  });
  await expect(
    guide.getByRole("button", { name: "APIキーを登録" }),
  ).toBeEnabled();
  await page.getByRole("button", { name: "設定", exact: true }).click();
  await card(page, "東").getByRole("button", { name: "モデルを登録" }).click();
  const dialog = registration(page);
  await expect(getList(dialog)).toBeDisabled();
  expect(await calls(page)).toEqual([]);
  await editSnapshot(page, () => {
    window.onboardingSnapshot.credentialStates[0].metadata = {
      revision: 2,
      connectionRevision: 1,
      state: "Stored",
      cleanupPending: false,
    };
  });
  await getList(dialog).click();
  await expect(listing(dialog)).toBeVisible();
  await editSnapshot(page, () => {
    window.onboardingSnapshot.credentialStates[0].metadata.revision++;
  });
  await expect(listing(dialog)).toHaveCount(0);
  await expect(getList(dialog)).toBeEnabled();
  expect(await listCalls(page)).toHaveLength(1);
});

test("external communication disabled leaves manual registration available", async ({
  page,
  context,
  baseURL,
}) => {
  const guide = await open(page, context, baseURL);
  await editSnapshot(page, () => {
    window.onboardingSnapshot.realInferenceEnabled = false;
  });
  await guide.getByRole("button", { name: "モデルを登録" }).click();
  const dialog = registration(page);
  await expect(dialog).toContainText("外部通信を利用できません");
  await expect(getList(dialog)).toBeDisabled();
  await expect(
    dialog.getByRole("button", { name: "モデルIDを手入力する" }),
  ).toBeEnabled();
  expect(await calls(page)).toEqual([]);
});

test("candidates survive guide and settings navigation only for the matching connection and revision", async ({
  page,
  context,
  baseURL,
}) => {
  const guide = await open(page, context, baseURL, "&approved");
  await guide.getByRole("button", { name: "モデル一覧の取得へ" }).click();
  const dialog = registration(page);
  await getList(dialog).click();
  await expect(listing(dialog)).toBeVisible();
  await dialog.press("Escape");
  await guide.getByRole("button", { name: "モデルを選んで登録" }).click();
  await expect(listing(dialog)).toBeVisible();
  await dialog.press("Escape");

  await page.getByRole("button", { name: "設定", exact: true }).click();
  await card(page, "西").getByRole("button", { name: "モデルを登録" }).click();
  await expect(listing(dialog)).toHaveCount(0);
  await getList(dialog).click();
  await listing(dialog).selectOption("listed-model");
  await expect(
    dialog.getByLabel("文脈容量（入力と出力の合計・トークン）"),
  ).toHaveValue("16384");
  await dialog.press("Escape");

  await card(page, "東").getByRole("button", { name: "モデルを登録" }).click();
  await listing(dialog).selectOption("listed-model");
  await expect(
    dialog.getByLabel("文脈容量（入力と出力の合計・トークン）"),
  ).toHaveValue("8192");
  await editSnapshot(page, () => {
    const snapshot = window.onboardingSnapshot;
    snapshot.editingCatalog = structuredClone(snapshot.catalog);
    snapshot.editingCatalog.connections[0].url = "https://changed.invalid/v1";
    snapshot.editingCatalog.connections[0].revision++;
  });
  await expect(dialog).toContainText("接続先の変更が反映されるまで");
  await expect(listing(dialog)).toHaveCount(0);
  await expect(dialog.getByLabel("モデルID", { exact: true })).toHaveValue("");
  await expect(
    dialog.getByLabel("文脈容量（入力と出力の合計・トークン）"),
  ).toHaveValue("");
  await expect(
    dialog.getByRole("button", { name: "モデル情報を保存" }),
  ).toBeDisabled();
  await editSnapshot(page, () => {
    const snapshot = window.onboardingSnapshot;
    snapshot.catalog.connections[0] = structuredClone(
      snapshot.editingCatalog.connections[0],
    );
    snapshot.connectionDiscovery[0].connectionRevision++;
    snapshot.connectionDiscovery[0].approvalRevision = null;
  });
  await expect(
    dialog.getByRole("button", { name: "送信先を承認" }),
  ).toBeEnabled();
  await expect(getList(dialog)).toBeDisabled();
  expect((await listCalls(page)).map(({ args }) => args.connectionId)).toEqual([
    "fixture-east",
    "fixture-west",
  ]);
});

test("route rejection blocks another GET until new approval, including an expired review", async ({
  page,
  context,
  baseURL,
}) => {
  const guide = await open(page, context, baseURL, "&approved");
  await guide.getByRole("button", { name: "モデル一覧の取得へ" }).click();
  const dialog = registration(page);
  await page.evaluate(() => {
    window.discovery.error = "ConnectionRouteChanged";
  });
  await getList(dialog).click();
  await expect(dialog.getByRole("alert")).toContainText(
    "送信経路が変わりました",
  );
  await expect(retry(dialog)).toBeDisabled();
  await dialog.press("Escape");
  await guide.getByRole("button", { name: "送信先を承認" }).click();
  const approval = page.getByRole("dialog", { name: "送信先を承認" });
  const review = approval.getByRole("button", { name: "現在の経路を確認" });
  const approve = approval.getByRole("button", {
    name: "表示した送信先を承認",
  });
  await review.click();
  await page.evaluate(() => {
    window.discovery.error = "RouteReviewExpired";
  });
  await approve.click();
  await expect(approval.getByRole("alert")).toContainText(
    "確認期限が切れました",
  );
  await expect(approve).toHaveCount(0);
  await page.evaluate(() => {
    window.discovery.error = null;
  });
  await review.click();
  await approve.click();
  await guide.getByRole("button", { name: "モデル一覧の取得へ" }).click();
  await expect(getList(dialog)).toBeEnabled();
  expect(await listCalls(page)).toHaveLength(1);
  await getList(dialog).click();
  await expect(listing(dialog)).toBeVisible();
  expect(
    new Set((await listCalls(page)).map(({ args }) => args.requestId)).size,
  ).toBe(2);
});

test("empty and failed lists offer explicit retry and independent manual registration", async ({
  page,
  context,
  baseURL,
}) => {
  const guide = await open(page, context, baseURL, "&approved");
  await guide.getByRole("button", { name: "モデル一覧の取得へ" }).click();
  const dialog = registration(page);
  await page.evaluate(() => {
    window.discovery.empty = true;
  });
  await getList(dialog).click();
  await expect(dialog.getByRole("status")).toContainText(
    "モデル一覧は空でした",
  );
  for (const [error, detail] of [
    ["ModelListEndpointNotFound", /接続先URL.*\/models/],
    ["ModelListAuthenticationRejected", /APIキー.*権限/],
    ["ModelListResponseInvalid", /モデル一覧を読み取れません/],
    ["ModelListHttpRejected", /取得に失敗したことを示す応答/],
    ["ConnectionTimedOut", /時間内に完了しません/],
    ["PRIVATE_UNKNOWN_FIXTURE", /原因を特定できません/],
  ]) {
    await page.evaluate((code) => {
      window.discovery.error = code;
    }, error);
    await retry(dialog).click();
    await expect(dialog.getByRole("alert")).toContainText(detail);
    await expect(dialog).not.toContainText("PRIVATE_UNKNOWN_FIXTURE");
    await expect(
      dialog.getByRole("button", { name: "この接続先の設定を確認" }),
    ).toBeEnabled();
  }
  await dialog
    .getByRole("button", { name: "モデルIDを手入力する" })
    .press("Enter");
  const id = dialog.getByLabel("モデルID", { exact: true });
  await expect(id).toBeFocused();
  await id.fill("manual-model");
  await dialog
    .getByLabel("文脈容量（入力と出力の合計・トークン）")
    .fill("2048");
  await dialog.getByLabel("最大出力トークン数").fill("512");
  await dialog.getByRole("button", { name: "モデル情報を保存" }).click();
  await expect(guide).toContainText("manual-model");
  const operations = await calls(page);
  expect(operations.map(({ command }) => command)).toEqual([
    ...Array(7).fill("list_connection_models"),
    "apply_change",
  ]);
  expect(
    new Set((await listCalls(page)).map(({ args }) => args.requestId)).size,
  ).toBe(7);
});

test("snapshot retry reads only, then exposes the existing result without replacing a manual draft", async ({
  page,
  context,
  baseURL,
}) => {
  const guide = await open(page, context, baseURL, "&approved");
  await guide.getByRole("button", { name: "モデル一覧の取得へ" }).click();
  const dialog = registration(page);
  const id = dialog.getByLabel("モデルID", { exact: true });
  await id.fill("listed-model");
  const capacity = dialog.getByLabel("文脈容量（入力と出力の合計・トークン）");
  await capacity.fill("4096");
  await page.evaluate(() => {
    window.discovery.failRead = true;
  });
  await getList(dialog).click();
  await expect(dialog.getByRole("alert")).toContainText(
    "最新の状態を読み込めません",
  );
  await expect(listing(dialog)).toHaveCount(0);
  await dialog.getByRole("button", { name: "状態を読み込み直す" }).click();
  await expect(listing(dialog)).toBeVisible();
  await expect(capacity).toHaveValue("4096");
  await expect(dialog.getByLabel("最大出力トークン数")).toHaveValue("");
  await listing(dialog).selectOption("without-limits");
  await expect(capacity).toHaveValue("");
  await expect(
    dialog.getByRole("button", { name: "モデル情報を保存" }),
  ).toBeDisabled();
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "list_connection_models",
  ]);
});

for (const change of ["approval", "delete", "stop"]) {
  test(`a late result is discarded after ${change}`, async ({
    page,
    context,
    baseURL,
  }) => {
    const guide = await open(page, context, baseURL, "&approved");
    await guide.getByRole("button", { name: "モデル一覧の取得へ" }).click();
    const dialog = registration(page);
    await page.evaluate(() => {
      window.discovery.hold = true;
    });
    await getList(dialog).evaluate((button) => {
      button.click();
      button.click();
    });
    await expect.poll(async () => (await listCalls(page)).length).toBe(1);
    if (change === "stop") {
      await dialog.getByRole("button", { name: "処理の停止を要求" }).click();
    }
    await page.evaluate((action) => {
      const snapshot = window.onboardingSnapshot;
      if (action === "approval")
        snapshot.connectionDiscovery[0].approvalRevision++;
      if (action === "delete") {
        snapshot.catalog.connections.shift();
        snapshot.connectionDiscovery.shift();
      }
      window.discovery.release();
    }, change);
    if (change === "delete") {
      await expect(dialog).toHaveCount(0);
      await page.getByRole("button", { name: "準備に戻る" }).click();
      await expect(guide).toContainText("西の接続先");
    } else {
      await expect(getList(dialog)).toBeEnabled();
      await expect(listing(dialog)).toHaveCount(0);
    }
    expect((await calls(page)).map(({ command }) => command)).toEqual(
      change === "stop"
        ? ["list_connection_models", "simulation_control"]
        : ["list_connection_models"],
    );
  });
}

const formatDialog = (page) =>
  page.getByRole("dialog", { name: "API形式とモデル情報を確認" });

test("format check runs without any registered world and keeps the observation scope unselected", async ({
  page,
  context,
  baseURL,
}) => {
  await open(page, context, baseURL, "&approved&format-check&existing-model");
  await editSnapshot(page, () => {
    const snapshot = window.onboardingSnapshot;
    snapshot.catalog.world = null;
    snapshot.catalog.place = null;
    snapshot.observationWorlds = [];
  });
  await page.getByRole("button", { name: "設定", exact: true }).click();
  await card(page, "東")
    .getByRole("button", { name: "API形式とモデル情報を確認" })
    .click();
  const dialog = formatDialog(page);
  const check = dialog.getByRole("button", {
    name: "API形式を確認",
    exact: true,
  });
  await expect(check).toBeEnabled();
  await expect(dialog).not.toContainText("箱庭の世界を作成");
  await expect(dialog).not.toContainText("この場を観察する");
  await check.click();
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "review_model_format",
  ]);
  const approval = dialog.getByRole("region", { name: "API形式の送信承認" });
  await expect(approval).toContainText("最大 1 回");
  await approval.getByRole("button", { name: "送信を承認して確認" }).click();
  await expect(
    dialog.getByRole("status", { name: "API形式の確認結果" }),
  ).toContainText("応答を受理");
  await expect(
    dialog.getByRole("combobox", { name: "API形式", exact: true }),
  ).toHaveValue("OpenAIResponses");
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "review_model_format",
    "execute_model_format",
  ]);
  const state = await page.evaluate(() => ({
    world: window.onboardingSnapshot.catalog.world,
    place: window.onboardingSnapshot.catalog.place,
    worlds: window.onboardingSnapshot.observationWorlds,
    worldLists: window.onboardingCalls.filter(({ command }) =>
      [
        "create_world",
        "select_observation_scope",
        "simulation_control",
      ].includes(command),
    ).length,
  }));
  expect(state).toEqual({
    world: null,
    place: null,
    worlds: [],
    worldLists: 0,
  });
});

for (const [width, useList] of [
  [500, true],
  [1182, false],
]) {
  test(
    "format check follows first registration by " +
      (useList ? "list" : "manual") +
      " at " +
      width,
    async ({ page, context, baseURL }) => {
      await page.setViewportSize({ width, height: 832 });
      await open(page, context, baseURL, "&approved&format-check");
      await page.getByRole("button", { name: "設定", exact: true }).click();
      const east = card(page, "東");
      await east
        .getByRole("button", { name: "モデルを登録", exact: true })
        .click();
      const register = registration(page);
      if (useList) {
        await getList(register).click();
        await listing(register).selectOption("listed-model");
      } else {
        await register
          .getByRole("button", { name: "モデルIDを手入力する" })
          .click();
        await register
          .getByLabel("モデルID", { exact: true })
          .fill("manual-format-model");
        await register
          .getByLabel("文脈容量（入力と出力の合計・トークン）")
          .fill("4096");
        await register.getByLabel("最大出力トークン数").fill("512");
      }
      await register.getByRole("button", { name: "モデル情報を保存" }).click();
      await east
        .getByRole("button", { name: "API形式とモデル情報を確認" })
        .click();
      const dialog = formatDialog(page);
      const before = useList
        ? ["list_connection_models", "apply_change"]
        : ["apply_change"];
      expect((await calls(page)).map(({ command }) => command)).toEqual(before);
      await expect(
        dialog.getByRole("combobox", { name: "API形式", exact: true }),
      ).toHaveValue("OpenAIChatCompletions");
      await dialog
        .getByLabel("Responses の確認後に、記憶整理向けの非推論も確認")
        .check();
      await dialog
        .getByRole("button", { name: "API形式を確認", exact: true })
        .click();
      expect((await calls(page)).map(({ command }) => command)).toEqual([
        ...before,
        "review_model_format",
      ]);
      const approval = dialog.getByRole("region", {
        name: "API形式の送信承認",
      });
      await expect(approval).toContainText(
        "https://fixture-0.invalid/v1/responses",
      );
      await expect(approval).toContainText(
        useList ? "listed-model" : "manual-format-model",
      );
      await expect(approval).toContainText("こんにちは。");
      await expect(approval).toContainText("最大 2 回");
      await approval
        .getByRole("button", { name: "送信を承認して確認" })
        .click();
      await expect(
        dialog.getByRole("status", { name: "API形式の確認結果" }),
      ).toContainText("応答を受理");
      await expect(
        dialog.getByRole("combobox", { name: "API形式", exact: true }),
      ).toHaveValue("OpenAIResponses");
      await expect(dialog.getByLabel("発話判断", { exact: true })).toHaveValue(
        "default",
      );
      await expect(
        dialog.getByLabel("会話・行動生成", { exact: true }),
      ).toHaveValue("default");
      await expect(dialog.getByLabel("記憶整理", { exact: true })).toHaveValue(
        "nonReasoning",
      );
      expect((await calls(page)).map(({ command }) => command)).toEqual([
        ...before,
        "review_model_format",
        "execute_model_format",
      ]);
      await dialog
        .getByRole("button", { name: "API形式とモデル情報を保存" })
        .click();
      await expect(dialog).not.toBeVisible();
      expect((await calls(page)).at(-1)).toMatchObject({
        command: "save_token_model",
        args: {
          formatCandidateId: "fake-format-review",
          value: {
            adapter: "OpenAIResponses",
            reasoning: {
              summary: "nonReasoning",
              confirmed: {
                source: "modelFormatCheck",
                efforts: ["nonReasoning"],
              },
            },
          },
        },
      });
    },
  );
}

test("format check Unknown leaves the existing saved format and manual reasoning untouched", async ({
  page,
  context,
  baseURL,
}) => {
  await open(page, context, baseURL, "&approved&format-check&existing-model");
  await editSnapshot(page, () => {
    window.discovery.formatOutcome = "unknown";
    window.onboardingSnapshot.settings.tokenModels.push({
      profileId: "fixture-existing-model",
      profileRevision: 1,
      connectionRevision: 1,
      revision: 1,
      modelName: "保存済み",
      adapter: "OpenAIResponses",
      inputMethod: "Unavailable",
      totalOutputConfirmed: false,
      evidenceSource: "手入力",
      reasoning: {
        support: "unknown",
        decision: "default",
        utterance: "default",
        summary: "default",
      },
    });
  });
  await page.getByRole("button", { name: "設定", exact: true }).click();
  await card(page, "東")
    .getByRole("button", { name: "API形式とモデル情報を確認" })
    .press("Enter");
  const dialog = formatDialog(page);
  await dialog
    .getByRole("button", { name: "API形式を確認", exact: true })
    .click();
  await dialog.getByRole("button", { name: "送信を承認して確認" }).click();
  await expect(
    dialog.getByRole("status", { name: "API形式の確認結果" }),
  ).toContainText("未確定・保留");
  await expect(
    dialog.getByRole("status", { name: "API形式の確認結果" }),
  ).toContainText("手動で選べます");
  await expect(
    dialog.getByRole("combobox", { name: "API形式", exact: true }),
  ).toHaveValue("OpenAIResponses");
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "review_model_format",
    "execute_model_format",
  ]);
});

test("format check drops a candidate after route approval changes and permits a fresh review", async ({
  page,
  context,
  baseURL,
}) => {
  await open(page, context, baseURL, "&approved&format-check&existing-model");
  await page.getByRole("button", { name: "設定", exact: true }).click();
  await card(page, "東")
    .getByRole("button", { name: "API形式とモデル情報を確認" })
    .press("Enter");
  const dialog = formatDialog(page);
  await dialog
    .getByRole("button", { name: "API形式を確認", exact: true })
    .click();
  await dialog.getByRole("button", { name: "送信承認を取り消す" }).click();
  await expect(
    dialog.getByRole("region", { name: "API形式の送信承認" }),
  ).toHaveCount(0);
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "review_model_format",
    "cancel_model_format_review",
  ]);
  await dialog
    .getByRole("button", { name: "API形式を確認", exact: true })
    .click();
  await dialog.getByRole("button", { name: "送信を承認して確認" }).click();
  const save = dialog.getByRole("button", {
    name: "API形式とモデル情報を保存",
  });
  await expect(save).toBeEnabled();
  await editSnapshot(page, () => {
    window.onboardingSnapshot.connectionDiscovery[0].approvalRevision++;
  });
  await expect(save).toBeDisabled();
  await expect(
    dialog.getByRole("status", { name: "API形式の確認結果" }),
  ).toHaveCount(0);
  expect(
    (await calls(page)).filter(({ command }) => command === "save_token_model"),
  ).toHaveLength(0);
  await dialog
    .getByRole("button", { name: "最新の設定を確認して入力を引き継ぐ" })
    .click();
  await expect(save).toBeEnabled();
});

test("format check discards a delayed Responses result when its route approval changes", async ({
  page,
  context,
  baseURL,
}) => {
  await open(page, context, baseURL, "&approved&format-check&existing-model");
  await page.getByRole("button", { name: "設定", exact: true }).click();
  await card(page, "東")
    .getByRole("button", { name: "API形式とモデル情報を確認" })
    .press("Enter");
  const dialog = formatDialog(page);
  await page.evaluate(() => {
    window.discovery.holdFormat = true;
  });
  await dialog
    .getByLabel("Responses の確認後に、記憶整理向けの非推論も確認")
    .check();
  await dialog
    .getByRole("button", { name: "API形式を確認", exact: true })
    .click();
  await expect(
    dialog.getByRole("region", { name: "API形式の送信承認" }),
  ).toContainText("推論強度 none");
  await dialog.getByRole("button", { name: "送信を承認して確認" }).click();
  await page.waitForFunction(() => Boolean(window.discovery.releaseFormat));
  await editSnapshot(page, () => {
    window.onboardingSnapshot.connectionDiscovery[0].approvalRevision++;
    window.discovery.releaseFormat();
  });
  await expect(
    dialog.getByText(
      "対象の設定が変わりました。現在の設定で確認してください。",
    ),
  ).toBeVisible();
  await expect(
    dialog.getByRole("status", { name: "API形式の確認結果" }),
  ).toHaveCount(0);
  await expect(
    dialog.getByRole("button", { name: "API形式とモデル情報を保存" }),
  ).toBeDisabled();
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "review_model_format",
    "execute_model_format",
  ]);
});

test("independent format evidence is offered only for memory", async ({
  page,
  context,
  baseURL,
}) => {
  await open(page, context, baseURL, "&approved&format-check&existing-model");
  await page.getByRole("button", { name: "設定", exact: true }).click();
  await card(page, "東")
    .getByRole("button", { name: "API形式とモデル情報を確認" })
    .press("Enter");
  const dialog = formatDialog(page);
  await dialog
    .getByLabel("Responses の確認後に、記憶整理向けの非推論も確認")
    .check();
  await dialog
    .getByRole("button", { name: "API形式を確認", exact: true })
    .click();
  await dialog.getByRole("button", { name: "送信を承認して確認" }).click();
  await expect(dialog.getByLabel("記憶整理", { exact: true })).toHaveValue(
    "nonReasoning",
  );
  const decision = dialog.getByLabel("発話判断", { exact: true });
  const utterance = dialog.getByLabel("会話・行動生成", { exact: true });

  const option = { name: "非推論", exact: true };
  await expect(decision.getByRole("option", option)).toHaveCount(0);
  await expect(utterance.getByRole("option", option)).toHaveCount(0);
  const manuallyConfirmedNone = dialog.getByRole("checkbox", {
    name: "非推論に対応",
    exact: true,
  });
  await expect(manuallyConfirmedNone).not.toBeChecked();
  await dialog.getByRole("checkbox", { name: "高に対応", exact: true }).check();
  await expect(manuallyConfirmedNone).not.toBeChecked();
  await expect(decision.getByRole("option", option)).toHaveCount(0);
  await expect(utterance.getByRole("option", option)).toHaveCount(0);
  await manuallyConfirmedNone.check();
  await decision.selectOption("nonReasoning");
  await utterance.selectOption("nonReasoning");
  await dialog
    .getByRole("button", { name: "API形式とモデル情報を保存" })
    .click();
  const save = (await calls(page)).findLast(
    ({ command }) => command === "save_token_model",
  );
  expect(save.args.value.reasoning).toMatchObject({
    decision: "nonReasoning",
    utterance: "nonReasoning",
    summary: "nonReasoning",
    confirmed: { source: "userConfirmed" },
  });
});

test("production format review offers only the optional none trial", async ({
  page,
  context,
  baseURL,
}) => {
  await open(page, context, baseURL, "&approved&format-check&existing-model");
  await page.getByRole("button", { name: "設定", exact: true }).click();
  await card(page, "東")
    .getByRole("button", { name: "API形式とモデル情報を確認" })
    .press("Enter");
  const dialog = formatDialog(page);
  await expect(
    dialog.getByRole("checkbox", { name: /Chat Completions/ }),
  ).toHaveCount(0);
  const start = dialog.getByRole("button", {
    name: "API形式を確認",
    exact: true,
  });
  const approval = dialog.getByRole("region", { name: "API形式の送信承認" });
  await start.click();
  await expect(approval).toContainText("最大 1 回");
  await expect(approval).not.toContainText("/chat/completions");
  await dialog
    .getByLabel("Responses の確認後に、記憶整理向けの非推論も確認")
    .check();
  await start.click();
  await expect(approval).toContainText("最大 2 回");
  await expect(approval).toContainText("推論強度 none");
  expect(
    (await calls(page))
      .filter(({ command }) => command === "review_model_format")
      .map(({ args }) => args.tryNone),
  ).toEqual([false, true]);
  expect(
    (await calls(page)).filter(
      ({ command }) => command === "execute_model_format",
    ),
  ).toHaveLength(0);
});
