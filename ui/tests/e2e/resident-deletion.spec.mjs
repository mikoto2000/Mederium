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
  const open = page.getByRole("button", { name: "削除を確認", exact: true });
  await expect(open).toHaveCount(2);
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
  await page.keyboard.press("Escape");
  expect(await commandLog(page)).toEqual([]);
  await open.last().click();
  await dialog.getByRole("button", { name: "この住人を削除" }).click();
  await expect(open).toHaveCount(1);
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

  await page
    .getByRole("button", { name: "新しい住人を登録", exact: true })
    .click();
  const registration = page.getByRole("dialog", { name: "新しい住人を登録" });
  await registration.getByLabel("住人の名前").fill("同じ名前");
  await registration.getByLabel("住人の設定（SOUL）").fill("新しい合成のSOUL");
  await registration.getByRole("button", { name: /登録確定/ }).click();
  await expect(open).toHaveCount(2);
  const [registered] = await commandLog(page);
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
  const open = page.getByRole("button", { name: "削除を確認", exact: true });
  const dialog = page.getByRole("dialog");
  const confirm = dialog.getByRole("button", { name: "この住人を削除" });
  await open.last().click();
  await expect(dialog.getByText(/先に住人を場から退出/)).toBeVisible();
  await expect(confirm).toBeDisabled();
  await dialog.getByRole("button", { name: "取り消す" }).click();
  expect(await commandLog(page)).toEqual([]);
  await open.first().click();
  await expect(dialog.getByText("庭の世界 ／ 場未配置")).toBeVisible();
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
