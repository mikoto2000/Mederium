import { expect, test } from "@playwright/test";

const fixture = "/ui/tests/fixtures/resource-ui.html?scene=resident-membership";
const residents = (page) =>
  page
    .getByRole("navigation")
    .getByRole("button", { name: "住人", exact: true })
    .click();
const button = (page, name) => page.getByRole("button", { name, exact: true });
const calls = (page) =>
  page.evaluate(() => window.residentMembershipFixture.calls);

test("register while empty, reload, then assign and place in two confirmed operations", async ({
  page,
  baseURL,
}) => {
  const external = [];
  await page.route("**/*", (route) => {
    const origin = new URL(route.request().url()).origin;
    if (origin === baseURL) return route.continue();
    external.push(origin);
    return route.abort();
  });
  await page.goto(fixture);
  await residents(page);
  await button(page, "新しい住人を登録").click();
  const dialog = page.getByRole("dialog", { name: "新しい住人を登録" });
  await dialog.getByLabel("住人の名前").fill("登録試験");
  await dialog.getByLabel("住人の設定（SOUL）").fill("合成のSOUL");
  await expect(dialog.getByRole("checkbox")).toHaveCount(0);
  await dialog.getByRole("button", { name: /登録確定/ }).click();
  await expect(
    page.getByText("世界未所属 ／ 場未配置 ／ 未参加"),
  ).toBeVisible();
  const [registered] = await calls(page);
  expect(registered.command).toBe("save_managed_resident");
  expect(registered.args.definition).not.toHaveProperty("worldId");
  await page.goto(fixture + "&withWorld");
  await residents(page);
  await expect(page.getByRole("heading", { name: "登録試験" })).toBeVisible();
  await button(page, "所属・配置を変更").click();
  const location = page.getByRole("dialog", { name: "登録試験の所属・配置" });
  await location
    .getByLabel("変更内容")
    .selectOption({ label: "所属する世界を「庭の世界」にする" });
  await page.keyboard.press("Escape");
  expect(await calls(page)).toEqual([]);
  await button(page, "所属・配置を変更").click();
  await location
    .getByLabel("変更内容")
    .selectOption({ label: "所属する世界を「庭の世界」にする" });
  await button(location, "変更を確定").click();
  await expect(page.getByText("庭の世界 ／ 場未配置 ／ 未参加")).toBeVisible();
  await expect(button(page, "場に招く")).toBeDisabled();
  await button(page, "所属・配置を変更").click();
  await location
    .getByLabel("変更内容")
    .selectOption({ label: "「庭」に配置する" });
  await button(location, "変更を確定").click();
  await expect(page.getByText("庭の世界 ／ 庭 ／ 招待待ち")).toBeVisible();
  await button(page, "所属・配置を変更").click();
  await location
    .getByLabel("変更内容")
    .selectOption({ label: "世界との所属を解除する" });
  await button(location, "変更を確定").click();
  await expect(
    page.getByText("世界未所属 ／ 場未配置 ／ 未参加"),
  ).toBeVisible();
  const changes = await calls(page);
  expect(changes.map(({ command }) => command)).toEqual([
    "change_resident_membership",
    "change_resident_membership",
    "change_resident_membership",
  ]);
  expect(
    changes.map(({ args }) => [args.id, args.revision, args.change.kind]),
  ).toEqual([
    [registered.args.definition.id, 1, "World"],
    [registered.args.definition.id, 2, "Place"],
    [registered.args.definition.id, 3, "Unassign"],
  ]);
  await page.reload();
  await residents(page);
  await expect(page.getByRole("heading", { name: "登録試験" })).toBeVisible();
  await expect(
    page.getByText("世界未所属 ／ 場未配置 ／ 未参加"),
  ).toBeVisible();
  expect(external).toEqual([]);
});

test("existing resident-file entry imports without a selected world or place", async ({
  page,
}) => {
  await page.goto(fixture);
  await button(page, "設定").click();
  await button(
    page.getByRole("navigation", { name: "設定の目次" }),
    "インポート・エクスポート",
  ).click();
  await button(page, "住人をファイルから取り込む").click();
  const dialog = page.getByRole("dialog", {
    name: "住人をファイルから取り込む",
  });
  await button(dialog, "ファイルを選ぶ").click();
  await expect(dialog.getByText(/世界未所属.*場未配置/)).toBeVisible();
  await button(dialog, "未参加で登録する").click();
  await page.keyboard.press("Escape");
  await residents(page);
  await expect(
    page.getByRole("heading", { name: "ファイルの住人" }),
  ).toBeVisible();
  await expect(
    page.getByText("世界未所属 ／ 場未配置 ／ 未参加"),
  ).toBeVisible();
  const [preview, accepted] = await calls(page);
  expect(preview.command).toBe("preview_resident_file");
  expect(Object.keys(preview.args.target)).toEqual(["operationContext"]);
  expect(accepted).toMatchObject({
    command: "accept_resident_file",
    args: { previewId: "fixture-preview", additionalCopy: false },
  });
});
