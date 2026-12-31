import { expect, test } from "@playwright/test";

test("period reference is confirmed separately from the enforced budget and graph", async ({
  page,
  context,
  baseURL,
}) => {
  const external = [];
  await context.route("**/*", (route) => {
    if (new URL(route.request().url()).origin === baseURL)
      return route.continue();
    external.push(route.request().url());
    return route.abort();
  });
  await page.setViewportSize({ width: 320, height: 740 });
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=period-adjustments",
  );
  await page.getByRole("button", { name: "利用量", exact: true }).click();
  const panel = page.getByRole("region", { name: "予算期間の利用量" });
  const summary = panel
    .locator('dl[aria-label="予算期間の集計"]')
    .locator("dt")
    .filter({ hasText: "調整後（参考）" })
    .locator("..");
  const open = panel.getByRole("button", {
    name: "利用量を調整する",
    exact: true,
  });
  const edit = page.getByRole("dialog", {
    name: "利用量を調整する",
    exact: true,
  });
  const confirm = edit.getByRole("button", { name: "調整内容を確認" });
  const save = edit.getByRole("button", { name: "調整を保存" });
  const calls = () => page.evaluate(() => window.periodAdjustmentFixture.calls);
  await expect(summary).toContainText("1000 トークン");
  await open.click();
  await expect(edit).toContainText("予算残量や接続先の請求額は変わりません。");
  await expect(edit).toContainText("通常観察の世界予算");
  await edit.getByLabel("差額（トークン）").fill("-200");
  await edit.getByRole("checkbox").check();
  await confirm.click();
  await expect(edit).toContainText("800 トークン");
  await edit.press("Escape");
  await expect(edit).not.toBeVisible();
  expect(
    (await calls()).filter(
      ({ command }) => command === "confirm_period_adjustment",
    ),
  ).toHaveLength(0);
  await expect(summary).toContainText("1000 トークン");

  await open.click();
  await edit.getByLabel("差額（トークン）").fill("-200");
  await edit.getByRole("checkbox").check();
  await confirm.click();
  await expect(save).toBeVisible();
  await page.evaluate(() => window.periodAdjustmentFixture.changeBasis());
  await save.click();
  await expect(edit.getByRole("alert")).toContainText("もう一度");
  await expect(save).toHaveCount(0);
  await confirm.click();
  await save.click();
  await expect(edit.getByRole("status")).toContainText("保存しました");
  await edit.press("Escape");
  await expect(summary).toContainText("800 トークン");
  await expect(
    panel
      .locator("dt")
      .filter({ hasText: "送信判定用の予算残量" })
      .locator(".."),
  ).toContainText("0 トークン");
  await expect(
    page
      .getByRole("region", { name: "現在期間の累積消費量" })
      .locator(".world-usage-point"),
  ).toContainText("1,000 トークン");
  await panel.getByText("調整履歴", { exact: true }).click();
  await expect(
    panel.getByRole("table", { name: "予算期間の調整履歴" }),
  ).toContainText("-200");
  await panel.getByRole("button", { name: "調整履歴CSVを保存" }).click();
  await expect(panel.getByText("調整履歴のCSVを保存しました。")).toBeVisible();

  await panel.getByLabel("会計の種類").selectOption("Companion");
  await expect(summary).toContainText("40 トークン");
  await panel
    .getByLabel("調整対象の予算期間（UTC）")
    .selectOption("old-adjustment-period");
  await expect(
    panel.locator("dt").filter({ hasText: "送信判定用の予算残量" }),
  ).toHaveCount(0);
  await panel.getByLabel("会計の種類").selectOption("World");
  await expect(summary).toContainText("800 トークン");
  await open.click();
  await edit.getByLabel("差額（トークン）").fill("+200");
  await edit.getByRole("checkbox").check();
  await confirm.click();
  await expect(edit).toContainText("1200 トークン");
  await save.click();
  await edit.press("Escape");
  await expect(summary).toContainText("1200 トークン");
  await panel.getByRole("button", { name: "利用量の調整を取り消す" }).click();
  const cancellation = page.getByRole("dialog", {
    name: "利用量の調整を取り消す",
  });
  await cancellation.getByRole("button", { name: "調整内容を確認" }).click();
  await cancellation.getByRole("button", { name: "取消を確定" }).click();
  await expect(summary).toContainText("1000 トークン");
  await expect(panel.getByText("最新の調整を取り消しました。")).toBeVisible();
  expect(external).toEqual([]);
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(322);
});

test("numbered adjustment worlds stay distinct from a real name with that suffix", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=period-adjustments&nameCollision=1",
  );
  await page.getByRole("button", { name: "利用量", exact: true }).click();
  const panel = page.getByRole("region", { name: "予算期間の利用量" });
  const world = panel.getByLabel("調整対象の世界");
  const choices = await world.getByRole("option").allTextContents();
  expect(choices).toHaveLength(3);
  expect(new Set(choices).size).toBe(3);
  expect(choices[2]).toBe("庭の世界（1）");

  const worlds = await page.evaluate(
    () => window.periodAdjustmentFixture.worlds,
  );
  for (const [index, account] of [
    [0, "World"],
    [1, "Companion"],
    [2, "World"],
  ]) {
    await world.selectOption(worlds[index].id);
    await panel.getByLabel("会計の種類").selectOption(account);
    const period = panel.getByLabel("調整対象の予算期間（UTC）");
    await period.selectOption("old-adjustment-period");
    const selectedPeriod = await period.locator("option:checked").textContent();
    await panel
      .getByRole("button", { name: "利用量を調整する", exact: true })
      .click();
    const dialog = page.getByRole("dialog", { name: "利用量を調整する" });
    await expect(dialog).toContainText(choices[index]);
    await expect(dialog).toContainText(selectedPeriod);
    await dialog.getByText("対象の識別情報", { exact: true }).click();
    await expect(
      dialog.getByText(worlds[index].id, { exact: true }),
    ).toBeVisible();
    await expect(
      dialog.getByText("old-adjustment-period", { exact: true }),
    ).toBeVisible();
    await expect(dialog).toContainText(
      account === "World" ? "通常観察の世界予算" : "観察仲間の専用予算",
    );
    await dialog.getByLabel("差額（トークン）").fill("5");
    await dialog.getByRole("button", { name: "調整内容を確認" }).click();
    await expect(
      dialog.getByRole("button", { name: "調整を保存" }),
    ).toBeVisible();
    const last = await page.evaluate(
      () =>
        window.periodAdjustmentFixture.calls
          .filter((item) => item.command === "preview_period_adjustment")
          .at(-1).args,
    );
    expect(last.scope).toEqual({
      worldId: worlds[index].id,
      periodId: "old-adjustment-period",
      account,
    });
    await dialog.press("Escape");
  }
});
