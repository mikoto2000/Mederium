import { expect, test } from "@playwright/test";

const title = "サンプルワールドを選ぶ";
const sample = (dialog, name) =>
  dialog.getByRole("button", { name: `「${name}」の内容を確認` });
const called = (page) => page.evaluate(() => window.worldSetCalls);

test("first preparation adds a local sample and waits for explicit selection", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=world-sets&sampleStart=empty",
  );
  const preparation = page.getByRole("region", { name: "観察をはじめる準備" });
  await preparation.getByRole("button", { name: title }).click();
  const dialog = page.getByRole("dialog", { name: title });
  await expect(dialog.getByText("窓辺の談話室")).toBeVisible();
  await expect(dialog.getByText("霧の石段")).toBeVisible();
  await expect(dialog.getByText("住人 スズ、ナギ")).toBeVisible();
  expect(await called(page)).toEqual([]);

  await sample(dialog, "雨窓の休憩室").click();
  await expect(
    dialog.getByText(/スズ.*持続力未評価.*モデル未設定/),
  ).toBeVisible();
  await dialog
    .getByRole("button", { name: "新しい世界として追加する" })
    .click();
  const open = dialog.getByRole("button", { name: "「雨窓の休憩室」を開く" });
  await expect(open).toBeVisible();
  expect((await called(page)).map(({ command }) => command)).toEqual([
    "preview_world_set_import",
    "accept_world_set",
  ]);
  expect((await called(page))[0].args).toMatchObject({
    scope: null,
    sampleId: "rain-window",
  });

  await open.click();
  await expect(
    preparation.getByText("雨窓の休憩室 / 窓辺の談話室を登録済み"),
  ).toBeVisible();
  await expect(
    preparation.getByText("接続先とモデルは未登録です。"),
  ).toBeVisible();
  expect(
    (await called(page))
      .map(({ command }) => command)
      .filter((command) => command !== "cancel_world_set_preview"),
  ).toEqual([
    "preview_world_set_import",
    "accept_world_set",
    "select_observation_scope",
  ]);
});

test("garden cancels and previews a second sample without changing the current world", async ({
  page,
}) => {
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=world-sets");
  await page.getByRole("button", { name: "箱庭", exact: true }).click();
  const entry = page.getByRole("button", { name: title, exact: true });
  await entry.click();
  const dialog = page.getByRole("dialog", { name: title });
  await sample(dialog, "雨窓の休憩室").click();
  await dialog.getByRole("button", { name: "サンプル一覧へ戻る" }).click();
  await expect
    .poll(async () => (await called(page)).map(({ command }) => command))
    .toContain("cancel_world_set_preview");

  await sample(dialog, "灯籠坂の見回り").click();
  await expect(dialog.getByText("灯籠小屋")).toBeVisible();
  await expect(dialog.getByText(/トワ.*持続力未評価/)).toBeVisible();
  await dialog
    .getByRole("button", { name: "新しい世界として追加する" })
    .click();
  await expect(dialog).toBeHidden();
  const world = page.getByRole("combobox", { name: "世界を選択" });
  await expect(world).toHaveValue("11111111-1111-4111-8111-111111111111");

  await entry.click();
  await sample(dialog, "灯籠坂の見回り").click();
  await expect(dialog.getByText(/取り込み済みです/)).toBeVisible();
  await expect(
    dialog.getByRole("button", { name: "別の世界として追加する" }),
  ).toBeVisible();
  await dialog
    .getByRole("button", { name: "取り込み済みの世界を開く" })
    .click();
  await expect(world).toHaveValue("new-world-1");
  const commands = (await called(page)).map(({ command }) => command);
  expect(commands.filter((name) => name === "accept_world_set")).toHaveLength(
    1,
  );
  expect(
    commands.filter((name) => name === "select_observation_scope"),
  ).toHaveLength(1);
  expect(
    commands.every((name) =>
      [
        "preview_world_set_import",
        "cancel_world_set_preview",
        "accept_world_set",
        "select_observation_scope",
      ].includes(name),
    ),
  ).toBe(true);
});
