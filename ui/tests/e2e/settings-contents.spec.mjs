import { expect, test } from "@playwright/test";

const fixture = "/ui/tests/fixtures/resource-ui.html?scene=settings-contents";
const sectionNames = [
  "タスクトレイ",
  "接続とモデル",
  "復旧",
  "インポート・エクスポート",
  "観察仲間",
  "アプリ情報",
];

function contents(page) {
  return page.getByRole("navigation", { name: "設定の目次" });
}

async function expectDestination(page, name) {
  const heading = page.getByRole("heading", { name, exact: true });
  await expect(heading).toBeFocused();
  await expect(heading).toBeInViewport({ ratio: 1 });
  await expect(
    contents(page).getByRole("button", { name, exact: true }),
  ).toHaveAttribute("aria-current", "location");
  await expect(contents(page).locator("[aria-current]")).toHaveCount(1);
}

async function expectNoCommands(page) {
  expect(
    await page.evaluate(() => window.settingsContentsFixture.calls),
  ).toEqual([]);
}

for (const [width, height] of [
  [1182, 832],
  [860, 620],
  [500, 832],
]) {
  test(`settings contents at ${width}×${height}`, async ({
    page,
    context,
    baseURL,
  }) => {
    const externalRequests = [];
    await context.route("**/*", (route) => {
      const url = new URL(route.request().url());
      if (url.origin === baseURL) return route.continue();
      externalRequests.push(url.origin);
      return route.abort();
    });
    await page.setViewportSize({ width, height });
    await page.goto(`${fixture}&tray=false`);
    await page.getByRole("button", { name: "設定", exact: true }).click();
    const nav = contents(page);
    await expect(nav.getByRole("button")).toHaveText(sectionNames);
    await expect(
      page.getByRole("heading", { name: "selected-fixture-model" }),
    ).toHaveCount(2);

    const navBox = await nav.boundingBox();
    const headingBox = await page
      .getByRole("heading", { name: "タスクトレイ" })
      .boundingBox();
    if (width === 500)
      expect(navBox.y + navBox.height).toBeLessThan(headingBox.y);
    else expect(navBox.x + navBox.width).toBeLessThan(headingBox.x);

    for (const name of ["アプリ情報", "観察仲間", "タスクトレイ", "復旧"]) {
      await nav.getByRole("button", { name, exact: true }).click();
      await expectDestination(page, name);
    }
    await expect(
      page.getByText("復旧が必要な処理はありません。"),
    ).toBeInViewport();

    await page.getByRole("button", { name: "設定", exact: true }).focus();
    await page.keyboard.press("Tab");
    await expect(
      nav.getByRole("button", { name: "タスクトレイ" }),
    ).toBeFocused();
    await page.keyboard.press("Tab");
    await expect(
      nav.getByRole("button", { name: "接続とモデル" }),
    ).toBeFocused();
    await page.keyboard.press(width === 500 ? "Space" : "Enter");
    await expectDestination(page, "接続とモデル");
    await page.keyboard.press("Tab");
    await expect(
      page.getByRole("button", { name: "登録時の既定モデルを変更" }),
    ).toBeFocused();

    const edit = page
      .getByRole("article", { name: "東" })
      .getByRole("button", { name: "接続先を編集" });
    await edit.click();
    const dialog = page.getByRole("dialog", { name: "東の設定" });
    const name = dialog.getByLabel("接続名");
    const url = dialog.getByLabel("送信先のAPI URL");
    await name.fill("架空の入力");
    await url.fill("https://draft.example.invalid/v1");
    await page.setViewportSize({ width: width === 500 ? 860 : 500, height });
    await expect(url).toBeFocused();
    await expect(url).toHaveValue("https://draft.example.invalid/v1");
    await page.keyboard.press("Escape");
    await expect(dialog).toBeHidden();
    for (const name of ["復旧", "インポート・エクスポート", "接続とモデル"]) {
      await nav.getByRole("button", { name, exact: true }).click();
      await expectDestination(page, name);
    }
    await edit.click();
    await expect(name).toHaveValue("架空の入力");
    await expect(url).toHaveValue("https://draft.example.invalid/v1");
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth),
    ).toBeLessThanOrEqual(await page.evaluate(() => innerWidth));
    await expectNoCommands(page);
    expect(externalRequests).toEqual([]);
  });
}

test("removing the selected tray section preserves editor focus", async ({
  page,
}) => {
  await page.goto(`${fixture}&tray=true`);
  await page.getByRole("button", { name: "設定", exact: true }).click();
  await contents(page).getByRole("button", { name: "タスクトレイ" }).click();
  await expectDestination(page, "タスクトレイ");
  await page.getByRole("button", { name: "接続先を編集" }).first().click();
  const name = page.getByRole("dialog").getByLabel("接続名");
  await name.fill("編集中");
  await page.evaluate(() => window.settingsContentsFixture.hideTray());
  await expect(contents(page).getByRole("button")).toHaveText(
    sectionNames.slice(1),
  );
  await expect(page.getByRole("heading", { name: "タスクトレイ" })).toHaveCount(
    0,
  );
  await expect(name).toBeFocused();
  await expect(name).toHaveValue("編集中");
  await expectNoCommands(page);
});

for (const [reason, button, section] of [
  ["ModelContextExceeded", "接続とモデルの設定へ", "接続とモデル"],
  ["AccountingReviewRequired", "利用実績・復旧へ", "復旧"],
]) {
  test(`observation shortcut opens ${section}`, async ({ page }) => {
    await page.goto(`${fixture}&stop=${reason}`);
    await page.getByRole("button", { name: button, exact: true }).click();
    await expectDestination(page, section);
    await expect(contents(page).getByRole("button")).toHaveText(
      sectionNames.slice(1),
    );
    await expectNoCommands(page);
  });
}
