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

test("file transfer and companion settings retain their drafts across contents navigation", async ({
  page,
  context,
  baseURL,
}) => {
  const external = [];
  await context.route("**/*", (route) => {
    const url = new URL(route.request().url());
    if (url.origin === baseURL) return route.continue();
    external.push(url.origin);
    return route.abort();
  });
  await page.setViewportSize({ width: 500, height: 832 });
  await page.goto(fixture);
  await openSettings(page);
  const contents = page.getByRole("navigation", { name: "設定の目次" });
  const files = button(contents, "インポート・エクスポート");
  const companion = button(contents, "観察仲間");
  const area = section(page);
  const worlds = area.getByRole("combobox", { name: "対象の世界" });
  const places = area.getByRole("combobox", { name: "住人ファイルの対象の場" });
  const settings = page.locator("#settings-companion");
  const name = settings.getByLabel("名前", { exact: true });
  const soul = settings.getByLabel("SOUL.txt");
  const memory = settings.getByLabel("MEMORY 容量（バイト）");

  await worlds.selectOption("transfer-world");
  await places.selectOption("transfer-second");
  await companion.press("Enter");
  await expect(
    settings.getByRole("heading", { name: "観察仲間" }),
  ).toBeFocused();
  await expect(companion).toHaveAttribute("aria-current", "location");
  await name.fill("観察仲間の下書き");
  await soul.fill("SOUL の編集中の内容");
  await memory.fill("4096");

  await files.press("Space");
  await expect(
    area.getByRole("heading", { name: "インポート・エクスポート" }),
  ).toBeFocused();
  await expect(files).toHaveAttribute("aria-current", "location");
  await expect(worlds).toHaveValue("transfer-world");
  await expect(places).toHaveValue("transfer-second");
  await expect(button(area, "ワールドセットを書き出す")).toBeDisabled();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await companion.press("Enter");
  await expect(name).toHaveValue("観察仲間の下書き");
  await expect(soul).toHaveValue("SOUL の編集中の内容");
  await expect(memory).toHaveValue("4096");
  expect(await calls(page)).toEqual([]);
  expect(external).toEqual([]);
});

test("empty storage can import a world set and then receive a resident in its selected place", async ({
  page,
}) => {
  await page.goto(`${fixture}&sampleStart=empty`);
  await openSettings(page);
  await expect(
    section(page).getByText("住人を取り込むには世界と場を準備してください。"),
  ).toBeVisible();
  await button(section(page), "世界を登録する").click();
  await expect(dialog(page, "自分で世界を登録")).toBeVisible();
  await button(
    dialog(page, "自分で世界を登録"),
    "自分で世界を登録を閉じる",
  ).click();
  await openSettings(page);
  expect(await calls(page)).toEqual([]);

  const worldImport = dialog(page, "ワールドセットを取り込む");
  await button(section(page), "ワールドセットを取り込む").click();
  expect(await calls(page)).toEqual([]);
  await button(worldImport, "ファイルを選ぶ").click();
  await worldImport.getByLabel("新しい世界の名前").fill("合成の受入先");
  await button(worldImport, "新しい世界として追加する").click();
  await expect(worldImport).toBeHidden();
  expect((await calls(page))[0]).toMatchObject({
    command: "preview_world_set_import",
    args: { scope: null },
  });
  await button(section(page), "「合成の受入先」を開く").click();

  const residentImport = dialog(page, "住人をファイルから取り込む");
  await button(section(page), "住人をファイルから取り込む").click();
  await expect(
    residentImport.getByText(/取込先.*合成の受入先.*合成の庭/),
  ).toBeVisible();
  await button(residentImport, "ファイルを選ぶ").click();
  await button(residentImport, "未参加で登録する").click();
  await expect(residentImport).toBeHidden();
  expect(
    (await calls(page)).find(
      ({ command }) => command === "preview_resident_file",
    ),
  ).toMatchObject({
    args: { target: { worldId: "new-world-0", placeId: "new-world-0-place" } },
  });
});

test("candidate selection is inert and same-named targets use refreshed IDs and revisions", async ({
  page,
  context,
  baseURL,
}) => {
  const external = [];
  await context.route("**/*", (route) => {
    const url = new URL(route.request().url());
    if (url.origin === baseURL) return route.continue();
    external.push(url.origin);
    return route.abort();
  });
  await page.goto(fixture);
  await openSettings(page);
  const area = section(page);
  const worlds = area.getByRole("combobox", { name: "対象の世界" });
  const places = area.getByRole("combobox", { name: "住人ファイルの対象の場" });
  await worlds.selectOption("transfer-world");
  await expect(places).toHaveValue("transfer-first");
  await places.selectOption("transfer-second");
  await expect(button(area, "ワールドセットを書き出す")).toBeDisabled();
  await expect(button(area, "住人をファイルから取り込む")).toHaveCount(0);
  expect(await calls(page)).toEqual([]);

  await button(area, "選んだ世界・場に切り替える").click();
  await expect(button(area, "住人をファイルから取り込む")).toBeEnabled();
  expect(await calls(page)).toMatchObject([
    {
      command: "select_observation_scope",
      args: {
        destination: {
          worldId: "transfer-world",
          placeId: "transfer-second",
          placeRevision: 5,
        },
      },
    },
  ]);
  await expect(
    button(
      page.getByRole("navigation", { name: "設定の目次" }),
      "インポート・エクスポート",
    ),
  ).toHaveAttribute("aria-current", "location");

  const worldExport = dialog(page, "ワールドセットを書き出す");
  await button(area, "ワールドセットを書き出す").click();
  await button(worldExport, "書き出す構成を確認").click();
  await expect(button(worldExport, "保存先を選ぶ")).toBeEnabled();
  await page.evaluate(() => window.fileTransferFixture.revisePlace());
  await expect(worldExport).toBeHidden();
  await expect
    .poll(async () => (await calls(page)).map(({ command }) => command))
    .toContain("cancel_world_set_preview");
  expect(
    (await calls(page)).some(({ command }) => command === "export_world_set"),
  ).toBe(false);
  await expect(places).toHaveValue("transfer-second");

  const residents = area.getByRole("combobox", { name: "書き出す住人" });
  await expect(residents.getByRole("option")).toHaveText([
    "住人を選択",
    "一覧番号 1　同名の住人 / 同名の場（1）",
    "一覧番号 2　同名の住人 / 同名の場（2）",
  ]);
  await residents.selectOption("transfer-resident-2");
  const residentExport = dialog(page, "ファイルに書き出す");
  await button(area, "ファイルに書き出す").click();
  await expect(
    residentExport.getByText(/一覧番号 2.*同名の場（2）/),
  ).toBeVisible();
  await button(residentExport, "保存先を選ぶ").click();
  await expect(residentExport).toBeHidden();
  expect(
    (await calls(page)).find(
      ({ command }) => command === "export_resident_file",
    ),
  ).toMatchObject({
    args: {
      kind: "definition",
      residentId: "transfer-resident-2",
      residentRevision: 8,
      target: {
        worldId: "transfer-world",
        worldRevision: 3,
        placeId: "transfer-second",
        placeRevision: 6,
      },
    },
  });

  const residentImport = dialog(page, "住人をファイルから取り込む");
  await button(area, "住人をファイルから取り込む").click();
  await button(residentImport, "ファイルを選ぶ").click();
  await expect(button(residentImport, "未参加で登録する")).toBeEnabled();
  await page.evaluate(() => window.fileTransferFixture.revisePlace());
  await expect(residentImport).toBeHidden();
  await expect
    .poll(async () => (await calls(page)).map(({ command }) => command))
    .toContain("cancel_resident_file_preview");
  expect(
    (await calls(page)).some(
      ({ command }) => command === "accept_resident_file",
    ),
  ).toBe(false);
  expect(external).toEqual([]);
});

test("wrong formats lead to the other settings operation without opening another picker", async ({
  page,
}) => {
  await page.goto(`${fixture}&wrongKind`);
  await openSettings(page);
  const area = section(page);
  const worldImport = dialog(page, "ワールドセットを取り込む");
  const residentImport = dialog(page, "住人をファイルから取り込む");
  await button(area, "ワールドセットを取り込む").click();
  await button(worldImport, "ファイルを選ぶ").click();
  await button(worldImport, "住人ファイルの取り込みへ").click();
  await expect(worldImport).toBeHidden();
  await expect(residentImport).toBeHidden();
  await expect(
    area.getByRole("heading", { name: "住人ファイルの取り込み", exact: true }),
  ).toBeFocused();
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "preview_world_set_import",
  ]);

  await button(area, "住人をファイルから取り込む").click();
  await button(residentImport, "ファイルを選ぶ").click();
  await button(residentImport, "ワールドセットの取り込みへ").click();
  await expect(residentImport).toBeHidden();
  await expect(worldImport).toBeHidden();
  await expect(
    area.getByRole("heading", {
      name: "ワールドセットの取り込み",
      exact: true,
    }),
  ).toBeFocused();
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "preview_world_set_import",
    "preview_resident_file",
  ]);
});

test("a resident destination candidate does not change the active world's package scope", async ({
  page,
}) => {
  await page.goto(fixture);
  await openSettings(page);
  const area = section(page);
  await area
    .getByRole("combobox", { name: "対象の世界" })
    .selectOption("transfer-world");
  await button(area, "選んだ世界・場に切り替える").click();
  await expect(button(area, "ワールドセットを書き出す")).toBeEnabled();
  const places = area.getByRole("combobox", { name: "住人ファイルの対象の場" });
  await places.selectOption("transfer-second");
  await expect(button(area, "ワールドセットを書き出す")).toBeEnabled();
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "select_observation_scope",
  ]);

  const output = dialog(page, "ワールドセットを書き出す");
  await button(area, "ワールドセットを書き出す").click();
  await button(output, "書き出す構成を確認").click();
  await expect(button(output, "保存先を選ぶ")).toBeEnabled();
  await expect(
    output.getByRole("listitem").filter({ hasText: "初期表示場" }),
  ).toHaveText("同名の場（1）（初期表示場）");
  expect((await calls(page)).at(-1)).toMatchObject({
    command: "preview_world_set_export",
    args: {
      scope: {
        worldId: "transfer-world",
        placeId: "transfer-first",
        placeRevision: 4,
      },
    },
  });
});

test("switching for a world set opens its saved place while keeping the resident place candidate", async ({
  page,
}) => {
  await page.goto(fixture);
  await openSettings(page);
  const area = section(page);
  const contents = page.getByRole("navigation", { name: "設定の目次" });
  const places = area.getByRole("combobox", { name: "住人ファイルの対象の場" });
  await area
    .getByRole("combobox", { name: "対象の世界" })
    .selectOption("transfer-world");
  await places.selectOption("transfer-second");
  await button(contents, "復旧").click();
  await button(contents, "インポート・エクスポート").click();
  await expect(places).toHaveValue("transfer-second");
  await expect(button(area, "ワールドセットを書き出す")).toBeDisabled();
  expect(await calls(page)).toEqual([]);

  await button(area, "書き出す世界に切り替える").click();
  await expect(button(area, "ワールドセットを書き出す")).toBeEnabled();
  await expect(places).toHaveValue("transfer-second");
  await expect(button(contents, "インポート・エクスポート")).toHaveAttribute(
    "aria-current",
    "location",
  );
  expect(await calls(page)).toMatchObject([
    {
      command: "select_observation_scope",
      args: {
        destination: {
          worldId: "transfer-world",
          worldRevision: 3,
          placeId: "transfer-first",
          placeRevision: 4,
        },
      },
    },
  ]);
  await expect(button(area, "住人をファイルから取り込む")).toHaveCount(0);

  const output = dialog(page, "ワールドセットを書き出す");
  await button(area, "ワールドセットを書き出す").click();
  await button(output, "書き出す構成を確認").click();
  await expect(
    output.getByRole("listitem").filter({ hasText: "初期表示場" }),
  ).toHaveText("同名の場（1）（初期表示場）");
  await button(output, "ワールドセットを書き出すを閉じる").click();
  await expect
    .poll(async () => (await calls(page)).map(({ command }) => command))
    .toEqual([
      "select_observation_scope",
      "preview_world_set_export",
      "cancel_world_set_preview",
    ]);
  await expect(area.getByText(/現在の観察対象.*同名の場（1）/)).toBeVisible();
  await expect(places).toHaveValue("transfer-second");

  await button(area, "選んだ世界・場に切り替える").click();
  await expect(button(area, "住人をファイルから取り込む")).toBeEnabled();
  expect((await calls(page)).at(-1)).toMatchObject({
    command: "select_observation_scope",
    args: { destination: { placeId: "transfer-second", placeRevision: 5 } },
  });
  await expect(
    area.getByText(/保存されている選択場「同名の場（2）」/),
  ).toBeVisible();
});

test("running or paused observation blocks files and target switching", async ({
  page,
}) => {
  for (const state of ["Running", "Paused"]) {
    await page.goto(`${fixture}&fileTransferState=${state}`);
    await openSettings(page);
    const area = section(page);
    await area
      .getByRole("combobox", { name: "書き出す住人" })
      .selectOption({ index: 1 });
    for (const name of [
      "サンプルワールドを選ぶ",
      "ワールドセットを取り込む",
      "ワールドセットを書き出す",
      "住人をファイルから取り込む",
      "ファイルに書き出す",
    ]) {
      await expect(button(area, name)).toBeDisabled();
    }
    await area
      .getByRole("combobox", { name: "対象の世界" })
      .selectOption("transfer-world");
    await expect(button(area, "選んだ世界・場に切り替える")).toBeDisabled();
    await expect(button(area, "書き出す世界に切り替える")).toBeDisabled();
    expect(await calls(page)).toEqual([]);
  }
});
