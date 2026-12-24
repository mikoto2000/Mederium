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
  return page.getByRole("region", { name: "観察をはじめる準備" });
}

const calls = (page) => page.evaluate(() => window.onboardingCalls);
const registration = (page) =>
  page.getByRole("dialog", { name: "モデルを登録" });
const getList = (dialog) =>
  dialog.getByRole("button", { name: "モデル一覧を取得", exact: true });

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
    await expect(dialog.getByLabel("コンテキスト容量（トークン）")).toHaveValue(
      "8192",
    );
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
async function editSnapshot(page, edit) {
  await page.evaluate(edit);
  await page.evaluate(() =>
    document.dispatchEvent(new Event("visibilitychange")),
  );
}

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
    await expect(dialog.getByLabel("コンテキスト容量（トークン）")).toHaveValue(
      "8192",
    );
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
  const contextLimit = dialog.getByLabel("コンテキスト容量（トークン）");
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
  const contextLimit = dialog.getByLabel("コンテキスト容量（トークン）");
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
  await expect(dialog.getByLabel("コンテキスト容量（トークン）")).toHaveValue(
    "16384",
  );
  await dialog.press("Escape");

  await card(page, "東").getByRole("button", { name: "モデルを登録" }).click();
  await listing(dialog).selectOption("listed-model");
  await expect(dialog.getByLabel("コンテキスト容量（トークン）")).toHaveValue(
    "8192",
  );
  await editSnapshot(page, () => {
    const snapshot = window.onboardingSnapshot;
    snapshot.editingCatalog = structuredClone(snapshot.catalog);
    snapshot.editingCatalog.connections[0].url = "https://changed.invalid/v1";
    snapshot.editingCatalog.connections[0].revision++;
  });
  await expect(dialog).toContainText("接続先の変更が反映されるまで");
  await expect(listing(dialog)).toHaveCount(0);
  await expect(dialog.getByLabel("モデルID", { exact: true })).toHaveValue("");
  await expect(dialog.getByLabel("コンテキスト容量（トークン）")).toHaveValue(
    "",
  );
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
  await dialog.getByLabel("コンテキスト容量（トークン）").fill("2048");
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
  const capacity = dialog.getByLabel("コンテキスト容量（トークン）");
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
