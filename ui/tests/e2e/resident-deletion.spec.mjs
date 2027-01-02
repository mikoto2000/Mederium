import { expect, test } from "@playwright/test";

const fixture = "/ui/tests/fixtures/resource-ui.html?scene=resident-membership";
const commandLog = (page) =>
  page.evaluate(() => window.residentMembershipFixture.calls);
const openResidents = (page) =>
  page
    .getByRole("navigation")
    .getByRole("button", { name: "住人", exact: true })
    .click();

test("cancels or explicitly deletes only the selected same-name resident", async ({
  page,
}) => {
  await page.addInitScript(() => {
    if (localStorage.getItem("fixture-resident-membership") !== null) return;
    localStorage.setItem(
      "fixture-resident-membership",
      JSON.stringify(
        ["fixture-first", "fixture-second"].map((id) => ({
          definition: {
            id,
            name: "同じ名前",
            markdown: "合成のSOUL",
            modelProfileId: null,
            worldId: null,
            revision: 1,
          },
          worldId: null,
          placeId: null,
          present: false,
          assessmentState: "Pending",
        })),
      ),
    );
  });
  await page.goto(fixture);
  await openResidents(page);
  const cards = page.getByRole("article");
  const open = cards.getByRole("button", { name: "削除", exact: true });
  const heading = page.getByRole("heading", { name: "住人", exact: true });
  const register = page.getByRole("button", { name: "新しい住人を登録" });
  await expect(heading).toHaveCount(1);
  const headingBox = await heading.boundingBox();
  const registerBox = await register.boundingBox();
  expect(registerBox.x).toBeGreaterThan(headingBox.x + headingBox.width);
  expect(registerBox.y).toBeLessThan(headingBox.y + headingBox.height);
  await expect(cards).toHaveCount(2);
  await expect(open).toHaveCount(2);
  await expect(
    cards.first().getByText("世界未所属", { exact: true }),
  ).toBeVisible();
  await expect(
    cards.first().getByText("場未配置", { exact: true }),
  ).toBeVisible();
  await expect(
    cards.first().getByRole("img", { name: /元気: 未評価/ }),
  ).toBeVisible();
  await open.first().click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByText("世界未所属 ／ 場未配置")).toBeVisible();
  await expect(dialog.getByText(/元に戻せません/)).toBeVisible();
  await expect(
    dialog.getByText(
      /旧元気口座の再精算が必要な利用実績は、削除後に訂正できません/,
    ),
  ).toBeVisible();
  await expect(
    dialog.getByText(
      /世界口座だけで精算する利用実績は、従来の条件で訂正できます/,
    ),
  ).toBeVisible();
  await expect(dialog.getByRole("textbox")).toHaveCount(0);
  await expect(dialog.getByText("住人ID fixture-first")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(open.first()).toBeFocused();
  expect(await commandLog(page)).toEqual([]);
  await open.last().click();
  await dialog.getByRole("button", { name: "この住人を削除" }).click();
  await expect(open).toHaveCount(1);
  await expect(heading).toBeFocused();
  expect(await commandLog(page)).toEqual([
    {
      command: "delete_resident",
      args: {
        operationId: expect.any(String),
        target: {
          id: "fixture-second",
          revision: 1,
          worldId: null,
          placeId: null,
          present: false,
          membershipRevision: null,
        },
        operationContext: expect.any(Object),
      },
    },
  ]);
  await page.reload();
  await openResidents(page);
  await expect(open).toHaveCount(1);
  await open.first().click();
  await expect(dialog.getByText("住人ID fixture-first")).toBeVisible();
  await dialog.getByRole("button", { name: "この住人を削除" }).click();
  await expect(cards).toHaveCount(0);
  await expect(page.getByText("登録済みの住人はいません。")).toBeVisible();
  await expect(heading).toBeFocused();

  await page
    .getByRole("button", { name: "新しい住人を登録", exact: true })
    .click();
  const registration = page.getByRole("dialog", { name: "新しい住人を登録" });
  await registration.getByLabel("住人の名前").fill("同じ名前");
  await registration.getByLabel("住人の設定（SOUL）").fill("新しい合成のSOUL");
  await registration.getByRole("button", { name: /登録確定/ }).click();
  await expect(open).toHaveCount(1);
  const registered = (await commandLog(page)).at(-1);
  expect(registered.command).toBe("save_managed_resident");
  expect(registered.args.definition.name).toBe("同じ名前");
  expect(["fixture-first", "fixture-second"]).not.toContain(
    registered.args.definition.id,
  );
});

test("affiliated and placed residents use the same confirmation while a present resident must exit first", async ({
  page,
}) => {
  await page.addInitScript(() => {
    const worldId = "11111111-1111-4111-8111-111111111111";
    const placeId = "22222222-2222-4222-8222-222222222222";
    localStorage.setItem(
      "fixture-resident-membership",
      JSON.stringify(
        [
          ["affiliated", "所属中", null, false],
          ["placed", "配置済み", placeId, false],
          ["present", "在席中", placeId, true],
        ].map(([id, name, placeId, present]) => ({
          definition: {
            id,
            name,
            markdown: "合成のSOUL",
            modelProfileId: null,
            worldId,
            revision: 1,
          },
          worldId,
          placeId,
          present,
          membershipRevision: 1,
          assessmentState: "Pending",
        })),
      ),
    );
  });
  await page.goto(fixture + "&withWorld");
  await openResidents(page);
  const cards = page.getByRole("article");
  const open = cards.getByRole("button", { name: "削除", exact: true });
  const dialog = page.getByRole("dialog");
  const confirm = dialog.getByRole("button", { name: "この住人を削除" });
  const actionNames = await cards
    .nth(1)
    .locator(".resident-card-actions button:visible")
    .allTextContents();
  expect(actionNames).toEqual(["所属・配置を変更", "誤記を訂正する", "削除"]);
  const deleteOnCard = cards
    .nth(1)
    .getByRole("button", { name: "削除", exact: true });
  const actionRow = await cards
    .nth(1)
    .locator(".resident-card-actions")
    .boundingBox();
  const deleteButton = await deleteOnCard.boundingBox();
  expect(
    Math.abs(
      actionRow.x + actionRow.width - deleteButton.x - deleteButton.width,
    ),
  ).toBeLessThanOrEqual(1);
  await open.last().click();
  await expect(dialog.getByText(/先に所属・配置から場未配置/)).toBeVisible();
  await expect(confirm).toBeDisabled();
  await dialog.getByRole("button", { name: "取り消す" }).click();
  expect(await commandLog(page)).toEqual([]);
  await open.first().click();
  await expect(dialog.getByText("庭の世界 ／ 場未配置")).toBeVisible();
  await page.evaluate(() => {
    const { snapshot } = window.residentMembershipFixture;
    snapshot.lifecycle = "Running";
    snapshot.runIntent = true;
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await expect(
    dialog.getByText("観察を停止してから削除してください。"),
  ).toBeVisible();
  await expect(confirm).toBeDisabled();
  await page.evaluate(() => {
    const { snapshot } = window.residentMembershipFixture;
    snapshot.lifecycle = "Stopped";
    snapshot.runIntent = false;
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await expect(confirm).toBeEnabled();
  await page.evaluate(() => {
    window.residentMembershipFixture.snapshot.operationContext = {
      ...window.residentMembershipFixture.snapshot.operationContext,
      epoch: "928",
    };
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await expect(dialog.getByText(/状態を確認し直して/)).toBeVisible();
  await expect(confirm).toBeDisabled();
  await dialog.getByRole("button", { name: "取り消す" }).click();
  expect(await commandLog(page)).toEqual([]);
  await open.first().click();
  await confirm.click();
  await expect(open).toHaveCount(2);
  await open.first().click();
  await expect(
    dialog.getByText("庭の世界 ／ 庭", { exact: true }),
  ).toBeVisible();
  await confirm.click();
  await expect(open).toHaveCount(1);
  await expect(
    page.getByRole("heading", { name: "住人", exact: true }),
  ).toBeFocused();
  expect((await commandLog(page)).map(({ args }) => args.target.id)).toEqual([
    "affiliated",
    "placed",
  ]);
  expect(
    await page.evaluate(
      () => window.residentMembershipFixture.snapshot.catalog.place.id,
    ),
  ).toBe("22222222-2222-4222-8222-222222222222");
});

for (const mode of ["CSS zoom", "root font size"]) {
  test(`long-name deletion confirmation supports pointer and focus at 320px and 200% ${mode}`, async ({
    page,
  }) => {
    const name = "長い同名の住人".repeat(13);
    await page.addInitScript((name) => {
      localStorage.setItem(
        "fixture-resident-membership",
        JSON.stringify(
          ["long-name-first", "long-name-second"].map((id) => ({
            definition: {
              id,
              name,
              markdown: "合成のSOUL",
              modelProfileId: null,
              worldId: null,
              revision: 1,
            },
            worldId: null,
            placeId: null,
            present: false,
            assessmentState: "Pending",
          })),
        ),
      );
    }, name);
    await page.setViewportSize({ width: 320, height: 800 });
    await page.goto(fixture);
    await openResidents(page);
    await page.evaluate((mode) => {
      if (mode === "CSS zoom") document.body.style.zoom = "2";
      else document.documentElement.style.fontSize = "200%";
    }, mode);

    const cards = page.getByRole("article");
    const opener = cards
      .nth(1)
      .getByRole("button", { name: "削除", exact: true });
    const dialog = page.getByRole("dialog", { name: `${name}（2）の削除` });
    const confirm = dialog.getByRole("button", { name: "この住人を削除" });
    await opener.click();
    await expect(dialog.getByRole("heading")).toHaveText(`${name}（2）の削除`);
    for (const text of [
      "世界未所属 ／ 場未配置",
      "住人ID long-name-second",
      /元に戻せません/,
    ]) {
      const detail = dialog.getByText(text, { exact: true });
      await detail.scrollIntoViewIfNeeded();
      await expect(detail).toBeInViewport();
    }
    await expect(confirm).toBeEnabled();
    await confirm.click({ trial: true, timeout: 3000 });
    await dialog.getByRole("button", { name: "取り消す", exact: true }).click();
    await expect(dialog).toBeHidden();
    await expect(opener).toBeFocused();
    expect(await commandLog(page)).toEqual([]);

    await opener.click();
    await confirm.click();
    await expect(cards).toHaveCount(1);
    await expect(
      page.getByRole("heading", { name: "住人", exact: true }),
    ).toBeFocused();
    expect(await commandLog(page)).toEqual([
      expect.objectContaining({
        command: "delete_resident",
        args: expect.objectContaining({
          target: expect.objectContaining({
            id: "long-name-second",
            revision: 1,
          }),
        }),
      }),
    ]);
  });
}
