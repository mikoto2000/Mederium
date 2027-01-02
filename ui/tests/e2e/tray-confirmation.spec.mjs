import { expect, test } from "@playwright/test";

test("settings restores the tray prompt and reports the persisted state", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=tray-confirmation",
  );
  await page.getByRole("button", { name: "設定", exact: true }).click();
  const reset = page.getByRole("button", {
    name: "トレイ格納の確認を再表示する",
  });
  await reset.click();
  await expect(reset).toHaveCount(0);
  await expect(
    page.getByText("格納前に確認を表示します。", { exact: true }),
  ).toBeVisible();
  await expect(
    page.getByRole("status").filter({
      hasText: "次回から格納前に確認を表示します。",
    }),
  ).toBeVisible();
  expect(await page.evaluate(() => window.trayConfirmationCalls)).toBe(1);
});

test("failed restore keeps the setting visible and permits a retry", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=tray-confirmation&fail-save",
  );
  await page.getByRole("button", { name: "設定", exact: true }).click();
  const reset = page.getByRole("button", {
    name: "トレイ格納の確認を再表示する",
  });
  await reset.click();
  const tray = page.locator("#settings-tray");
  const errorText =
    "確認の再表示を保存できませんでした。もう一度お試しください。";
  await expect(tray.getByRole("alert")).toHaveText(errorText);
  await expect(page.getByText(errorText, { exact: true })).toHaveCount(1);
  expect(await page.evaluate(() => window.trayConfirmationCalls)).toBe(1);
  await expect(reset).toBeEnabled();
  await reset.click();
  await expect(reset).toHaveCount(0);
  await expect(tray.getByRole("alert")).toHaveCount(0);
  expect(await page.evaluate(() => window.trayConfirmationCalls)).toBe(2);
});
