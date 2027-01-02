import { expect, test } from "@playwright/test";

const title = "サンプルワールドを選ぶ";
const fixture = "/ui/tests/fixtures/resource-ui.html?scene=world-sets";
const button = (parent, name) =>
  parent.getByRole("button", { name, exact: true });
const calls = (page) => page.evaluate(() => window.worldSetCalls);
const transfer = (page) =>
  button(
    page.getByRole("navigation", { name: "設定の目次" }),
    "インポート・エクスポート",
  );

async function openSettings(page) {
  await button(page, "設定").click();
  await transfer(page).click();
}

async function confirmSample(dialog, name) {
  await button(dialog, `「${name}」の内容を確認`).click();
  await button(dialog, "選択内容を確認").click();
  await button(dialog, "取り込みを確定").click();
}

test("first preparation confirms a sample, then opens a chosen place and guides affiliation", async ({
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
  await page.goto(fixture + "&sampleStart=empty");
  const preparation = page.getByRole("region", { name: "観察をはじめる準備" });
  await button(preparation, title).click();
  const dialog = page.getByRole("dialog", { name: title });
  await button(page, title).click();
  await button(dialog, "「雨窓の休憩室」の内容を確認").click();
  const definitions = dialog.getByRole("checkbox");
  await expect(definitions).toHaveCount(6);
  for (const check of await definitions.all())
    await expect(check).toBeChecked();
  await button(dialog, "選択内容を確認").click();
  expect((await calls(page)).map(({ command }) => command)).toEqual([
    "preview_world_set_import",
    "review_world_set_import",
  ]);
  await button(dialog, "取り込みを確定").click();
  await expect(dialog.getByText(/世界への所属と場への配置/)).toBeVisible();
  expect(
    (await calls(page)).some(
      ({ command }) => command === "select_observation_scope",
    ),
  ).toBe(false);
  await button(dialog, "「窓辺の談話室」を開く").click();
  await expect(
    preparation.getByText("雨窓の休憩室 / 窓辺の談話室を登録済み"),
  ).toBeVisible();
  await expect(preparation.getByText(/スズ · 世界未所属/)).toBeVisible();
  await button(preparation, "所属を設定する").first().click();
  await expect(
    page.getByRole("dialog", { name: /スズの所属・配置/ }),
  ).toBeVisible();
  expect(external).toEqual([]);
  expect((await calls(page)).map(({ command }) => command)).not.toContain(
    "simulation_control",
  );
});

test("returning to a sample after cancellation and replay keeps the current observation", async ({
  page,
}) => {
  await page.goto(fixture);
  await openSettings(page);
  const dialog = page.getByRole("dialog", { name: title });
  await button(page, title).click();
  await button(dialog, "「雨窓の休憩室」の内容を確認").click();
  await button(dialog, "サンプル一覧へ戻る").click();
  await confirmSample(dialog, "灯籠坂の見回り");
  await expect(dialog).toBeHidden();
  expect((await calls(page)).map(({ command }) => command)).not.toContain(
    "select_observation_scope",
  );

  await button(page, title).click();
  await button(dialog, "「灯籠坂の見回り」の内容を確認").click();
  await button(dialog, "選択内容を確認").click();
  await expect(
    dialog.getByText("同じ選択の取り込み済みの結果を表示します。"),
  ).toBeVisible();
  await button(dialog, "受入結果を表示").click();
  await expect(dialog).toBeHidden();

  await button(page, title).click();
  await button(dialog, "「灯籠坂の見回り」の内容を確認").click();
  await button(dialog, "選択内容を確認").click();
  await button(dialog, "追加コピーを確認").click();
  await expect(
    dialog.getByText("同じ選択を新しい ID で追加します。"),
  ).toBeVisible();
  await button(dialog, "追加コピーを確定").click();
  await expect(dialog).toBeHidden();
  expect(
    (await calls(page)).filter(({ command }) => command === "accept_world_set"),
  ).toHaveLength(3);
});
