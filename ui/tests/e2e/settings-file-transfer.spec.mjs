import { expect, test } from "@playwright/test";

const fixture =
  "/ui/tests/fixtures/resource-ui.html?scene=world-sets&fileTransfer";
const button = (parent, name) =>
  parent.getByRole("button", { name, exact: true });
const dialog = (page, name) => page.getByRole("dialog", { name, exact: true });
const calls = (page) => page.evaluate(() => window.worldSetCalls);
const section = (page) =>
  page.getByRole("region", { name: "インポート・エクスポート" });

async function openSettings(page) {
  await button(page, "設定").click();
  await button(
    page.getByRole("navigation", { name: "設定の目次" }),
    "インポート・エクスポート",
  ).click();
}

test("settings navigation retains the companion draft and leaves file operations idle", async ({
  page,
}) => {
  await page.setViewportSize({ width: 500, height: 832 });
  await page.goto(fixture);
  await openSettings(page);
  const contents = page.getByRole("navigation", { name: "設定の目次" });
  const files = button(contents, "インポート・エクスポート");
  const companion = button(contents, "観察仲間");
  const area = section(page);
  const settings = page.locator("#settings-companion");
  const name = settings.getByLabel("名前", { exact: true });
  const soul = settings.getByLabel("SOUL.txt");
  const memory = settings.getByLabel("MEMORY 容量（バイト）");

  await companion.press("Enter");
  await expect(
    settings.getByRole("heading", { name: "観察仲間" }),
  ).toBeFocused();
  await name.fill("観察仲間の下書き");
  await soul.fill("SOUL の編集中の内容");
  await memory.fill("4096");

  await files.press("Space");
  await expect(
    area.getByRole("heading", { name: "インポート・エクスポート" }),
  ).toBeFocused();
  await expect(files).toHaveAttribute("aria-current", "location");
  await expect(button(area, "ワールドセットを書き出す")).toBeEnabled();
  await expect(area.getByRole("combobox")).toHaveCount(0);
  await expect(button(area, "住人をファイルから取り込む")).toHaveCount(0);
  await expect(page.getByRole("dialog")).toHaveCount(0);

  await companion.press("Enter");
  await expect(name).toHaveValue("観察仲間の下書き");
  await expect(soul).toHaveValue("SOUL の編集中の内容");
  await expect(memory).toHaveValue("4096");
  expect(await calls(page)).toEqual([]);
});

test("a guided ZIP receipt closes back to preparation with the same observation scope", async ({
  page,
}) => {
  await page.goto(fixture);
  const title = "観察をはじめる準備";
  await button(page, "箱庭").click();
  await button(page, title).click();
  const guide = page.getByRole("region", { name: title });
  await button(guide, "ワールドセットの取り込みへ").click();
  const name = "ワールドセットを取り込む";
  await button(section(page), name).click();
  const input = dialog(page, name);
  await button(input, "取り込む ZIP ファイルを選ぶ").click();
  await input
    .getByRole("group", { name: "住人", exact: true })
    .getByRole("checkbox")
    .first()
    .check();
  await button(input, "取り込み内容を確認").click();
  await button(input, "取り込みを確定").click();
  await expect(
    input.getByRole("region", { name: "取り込み結果" }),
  ).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(guide.getByRole("heading", { level: 2 })).toBeFocused();
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "preview_world_set_import",
    "review_world_set_import",
    "accept_world_set",
    "cancel_world_set_preview",
  ]);
});

test("stale world-set preview is cancelled after an operation context change", async ({
  page,
}) => {
  await page.goto(fixture);
  await openSettings(page);
  const area = section(page);
  const output = dialog(page, "ワールドセットを書き出す");
  await button(area, "ワールドセットを書き出す").click();
  await expect(output.getByRole("checkbox").first()).toBeVisible();
  await page.evaluate(() => window.fileTransferFixture.revisePlace());
  await expect(output).toBeHidden();
  await expect
    .poll(async () => (await calls(page)).map(({ command }) => command))
    .toEqual(["preview_world_set_export", "cancel_world_set_preview"]);
});

test("selected resident memory is explicitly disclosed and only a reviewed ZIP can be saved", async ({
  page,
  context,
  baseURL,
}) => {
  const external = [];
  await context.route("**/*", (route) => {
    const origin = new URL(route.request().url()).origin;
    if (origin === baseURL) return route.continue();
    external.push(origin);
    return route.abort();
  });
  await page.goto(fixture + "&memory");
  await openSettings(page);
  const area = section(page);
  const output = dialog(page, "ワールドセットを書き出す");
  const names = async () => (await calls(page)).map(({ command }) => command);
  await button(area, "ワールドセットを書き出す").click();
  const roster = output.getByRole("group", { name: "住人", exact: true });
  await roster.getByRole("checkbox", { name: /一覧番号 7/ }).check();
  const memory = roster.getByRole("checkbox", { name: /の記憶を含める$/ });
  await expect(memory).not.toBeChecked();
  await memory.check();
  await button(output, "選択内容を確認").click();
  await expect(output.getByText(/平文 ZIP には/)).toBeVisible();
  await expect(output.getByText(/一覧番号 7.*本人記憶を含む/)).toBeVisible();
  expect(await names()).not.toContain("export_reviewed_world_set");
  await button(output, "ZIP に保存").click();
  await expect(output).toBeHidden();
  expect(
    (await calls(page)).find(
      ({ command }) => command === "review_world_set_export",
    ).args.selection,
  ).toEqual({
    definitions: ["world-set-resident-b"],
    memory: ["world-set-resident-b"],
  });
  expect(await names()).toContain("export_reviewed_world_set");
  expect(await names()).not.toContain("select_observation_scope");

  const input = dialog(page, "ワールドセットを取り込む");
  await button(area, "ワールドセットを取り込む").click();
  await button(input, "取り込む ZIP ファイルを選ぶ").click();
  await expect(input.getByRole("checkbox").first()).toBeVisible();
  await button(input, "ワールドセットの取り込みを閉じる").click();
  await expect.poll(names).toContain("cancel_world_set_preview");
  expect(await names()).not.toContain("accept_world_set");
  expect(external).toEqual([]);
});

test("running or paused observation blocks every file entry", async ({
  page,
}) => {
  for (const state of ["Running", "Paused"]) {
    await page.goto(fixture + "&fileTransferState=" + state);
    await openSettings(page);
    const area = section(page);
    for (const name of [
      "サンプルワールドを選ぶ",
      "ワールドセットを取り込む",
      "ワールドセットを書き出す",
    ]) {
      await expect(button(area, name)).toBeDisabled();
    }
    expect(await calls(page)).toEqual([]);
  }
});

test("旧住人 ZIP は統一入口で移行案内を表示し、取り込めない", async ({
  page,
}) => {
  await page.goto(fixture + "&wrongKind");
  await openSettings(page);
  const area = section(page);
  await button(area, "ワールドセットを取り込む").click();
  const input = dialog(page, "ワールドセットを取り込む");
  await button(input, "取り込む ZIP ファイルを選ぶ").click();
  await expect(input.getByText(/隔離した通常 Debug 版.*a9efbf8/)).toBeVisible();
  await expect(input.getByText(/別名で.*ワールドセット v3/)).toBeVisible();
  await expect(button(input, "取り込み内容を確認")).toHaveCount(0);
  await expect(button(input, "取り込みを確定")).toHaveCount(0);
  await expect(button(input, "住人ファイルの取り込みへ")).toHaveCount(0);
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "preview_world_set_import",
  ]);
});

test("world set import keeps private diagnostics out of the scoped notification", async ({
  page,
  context,
  baseURL,
}) => {
  await context.route("**/*", (route) =>
    new URL(route.request().url()).origin === baseURL
      ? route.continue()
      : route.abort(),
  );
  await page.goto(fixture + "&privateWorldSetError");
  await openSettings(page);
  await button(section(page), "ワールドセットを取り込む").click();
  const input = dialog(page, "ワールドセットを取り込む");
  await button(input, "取り込む ZIP ファイルを選ぶ").click();
  await expect(input.getByRole("alert")).toHaveText(
    "取り込みの操作を完了できませんでした。内容を確認してから再試行してください。",
  );
  await expect(page.locator("body")).not.toContainText(
    "SYNTHETIC_PRIVATE_WORLD_SET_KEY",
  );
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "preview_world_set_import",
  ]);
  await button(input, "ワールドセットの取り込みを閉じる").click();
  await button(section(page), "ワールドセットを取り込む").click();
  await expect(input.getByRole("alert")).toHaveCount(0);
});

test("preparation can import a world-only ZIP after cancelling the picker and retry only the result read", async ({
  page,
  context,
  baseURL,
}) => {
  const external = [];
  await context.route("**/*", (route) => {
    const { origin } = new URL(route.request().url());
    if (origin === baseURL) return route.continue();
    external.push(origin);
    return route.abort();
  });
  await page.setViewportSize({ width: 430, height: 650 });
  await page.goto(
    fixture + "&sampleStart=empty&cancelWorldSetPicker&failWorldSetResultRead",
  );
  const guide = page.getByRole("region", { name: "観察をはじめる準備" });
  await button(page, "観察をはじめる準備").click();
  await button(guide, "サンプルワールドを選ぶ").click();
  await button(section(page), "ワールドセットを取り込む").click();
  const input = dialog(page, "ワールドセットを取り込む");
  const picker = button(input, "取り込む ZIP ファイルを選ぶ");
  await picker.click();
  await expect(input.getByRole("status")).toHaveText(
    "ZIP ファイルの選択を取り消しました。",
  );
  await expect(input.getByRole("checkbox")).toHaveCount(0);
  await picker.click();
  await input
    .getByRole("group", { name: "世界", exact: true })
    .getByRole("checkbox")
    .first()
    .check();
  await button(input, "取り込み内容を確認").click();
  await expect(
    input.getByText("世界は停止中の状態で取り込みます。"),
  ).toBeVisible();
  await expect(input.getByText(/世界未所属|平文 ZIP/)).toHaveCount(0);
  await button(input, "取り込みを確定").click();
  await expect(input.getByRole("alert")).toContainText(
    "最新の状態を読み込めません",
  );
  await button(input, "状態を読み込み直す").click();
  const result = input.getByRole("region", { name: "取り込み結果" });
  await expect(
    result.getByRole("heading", { name: "世界 1 件" }),
  ).toBeVisible();
  await expect(result.getByRole("heading", { name: "場 0 件" })).toBeVisible();
  await expect(
    result.getByRole("heading", { name: "住人 0 件" }),
  ).toBeVisible();
  await expect(input.getByRole("status")).toHaveText(
    "ワールドセットを取り込みました。",
  );
  expect(
    await input.evaluate(
      (element) => element.scrollWidth - element.clientWidth,
    ),
  ).toBeLessThanOrEqual(2);
  await button(input, "取り込み結果を閉じる").click();
  await expect(
    guide.getByRole("heading", { name: "観察をはじめる準備" }),
  ).toBeFocused();
  expect(
    (await calls(page))
      .map(({ command }) => command)
      .filter((name) => name !== "cancel_world_set_preview"),
  ).toEqual([
    "preview_world_set_import",
    "preview_world_set_import",
    "review_world_set_import",
    "accept_world_set",
  ]);
  const after = await page.evaluate(() => window.readWorldSetSnapshot());
  expect(after.catalog).toMatchObject({ world: null, place: null });
  expect(after.observationWorlds).toHaveLength(1);
  expect(after.observationWorlds[0].places).toHaveLength(0);
  expect(external).toEqual([]);
});
