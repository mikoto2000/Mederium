import { expect, test } from "@playwright/test";

const fixture =
  "/ui/tests/fixtures/resource-ui.html?scene=garden-additions-management";
const tab = (page, name) => page.getByRole("button", { name, exact: true });
const tree = (page) => page.getByRole("complementary", { name: "世界と場" });
const worldB = (page) =>
  tree(page).getByRole("button", { name: /^長い世界の名前.*（2）/ });
const detail = (page) => page.locator(".garden-detail");
const deletionCalls = (page) =>
  page.evaluate(() =>
    window.gardenManagement.calls.filter(
      ({ command }) => command === "delete_garden_target",
    ),
  );
async function confirm(page, kind) {
  await tab(page, `${kind}を削除する`).click();
  return page.getByRole("dialog", { name: `${kind}の削除を確認` });
}

test.beforeEach(async ({ context, baseURL }) => {
  await context.route("**/*", (route) =>
    new URL(route.request().url()).origin === baseURL
      ? route.continue()
      : route.abort(),
  );
});

test("別世界の住人を保全し、二重押下と観察先の切替を防ぐ", async ({ page }) => {
  await page.goto(`${fixture}&garden-membership`);
  await tab(page, "箱庭").click();
  await worldB(page).click();
  const before = await page.evaluate(() =>
    window.gardenManagement.observations(),
  );
  const dialog = await confirm(page, "世界");
  await expect(dialog).toContainText("対象の住人 2 人");
  await expect(dialog).toContainText("確定済みの利用実績は残ります");
  await page.evaluate(() => {
    window.gardenManagement.holdDeletion = true;
  });
  await dialog
    .getByRole("button", { name: "この世界を削除する" })
    .evaluate((button) => {
      button.click();
      button.click();
    });
  await expect.poll(async () => (await deletionCalls(page)).length).toBe(1);
  await page.evaluate(() => {
    window.gardenManagement.releaseDeletion();
  });
  await expect(worldB(page)).toHaveCount(0);
  await expect(detail(page)).toContainText("長い世界の名前");
  expect((await deletionCalls(page))[0].args.target.world.id).toBe("world-b");
  expect(
    await page.evaluate(() => ({
      observed: window.gardenManagement.observations(),
      retired: window.gardenManagement.snapshot.settings.retiredUsageWorldIds,
      switches: window.gardenManagement.calls.filter(
        ({ command }) => command === "select_observation_scope",
      ),
    })),
  ).toEqual({ observed: before, retired: ["world-b"], switches: [] });
  await tab(page, "住人").click();
  await expect(
    page.getByText("場未配置の住人B", { exact: true }),
  ).toBeVisible();
  await expect(page.getByText("別の世界の住人", { exact: true })).toBeVisible();
});

test("別世界の最後の場を削除し、応答が失われても元のIDを読み直す", async ({
  page,
}) => {
  await page.goto(`${fixture}&garden-membership`);
  await tab(page, "箱庭").click();
  await worldB(page).click();
  await worldB(page)
    .locator("..")
    .getByRole("button", { name: "場の一覧を開く" })
    .click();
  await tree(page).getByRole("button", { name: "Bの場", exact: true }).click();
  const dialog = await confirm(page, "場");
  await expect(dialog).toContainText("（2）");
  await expect(dialog).toContainText("Bの場");
  await expect(dialog).toContainText("住人は世界に残り");
  await page.evaluate(() => {
    window.gardenManagement.loseDeletionResponse = true;
  });
  await dialog.getByRole("button", { name: "この場を削除する" }).click();
  await expect(detail(page)).toContainText("場 0 件");
  expect(
    await page.evaluate(() => {
      const fixture = window.gardenManagement;
      const resident = fixture.snapshot.managedResidents.find(
        ({ definition }) => definition.id === "resident-b",
      );
      return [resident.worldId, resident.placeId, resident.present];
    }),
  ).toEqual(["world-b", null, false]);
  expect(
    (await deletionCalls(page)).map(({ args }) => args.target.place?.id),
  ).toEqual(["place-b"]);
  await page.evaluate(() => {
    window.gardenManagement.loseDeletionResponse = false;
  });
  const worldDialog = await confirm(page, "世界");
  await worldDialog.getByRole("button", { name: "この世界を削除する" }).click();
  await expect(worldB(page)).toHaveCount(0);
  await expect(detail(page)).toContainText("長い世界の名前");
});

test("削除後の一覧読取が不完全なら再読込で親世界を選び、変更IPCは再送しない", async ({
  page,
}) => {
  await page.goto(fixture);
  await tab(page, "箱庭").click();
  await tree(page)
    .getByRole("button", { name: "庭（2）", exact: true })
    .click();
  const dialog = await confirm(page, "場");
  await page.evaluate(() => {
    window.gardenManagement.partialSnapshot = true;
  });
  await dialog.getByRole("button", { name: "この場を削除する" }).click();
  await expect(dialog.getByRole("alert")).toContainText(
    "最新の状態を読み込めませんでした",
  );
  await expect(detail(page).locator("h3")).toHaveText("庭（2）");
  await page.evaluate(() => {
    window.gardenManagement.partialSnapshot = false;
  });
  await dialog.getByRole("button", { name: "状態を読み込み直す" }).click();
  await expect(detail(page)).toContainText("場 1 件");
  expect(
    (await deletionCalls(page)).map(({ args }) => args.target.place?.id),
  ).toEqual(["other-a"]);
});

test("削除応答と直後の読取が失われた場合も、確定ボタンを再有効化しない", async ({
  page,
}) => {
  await page.goto(fixture);
  await tab(page, "箱庭").click();
  await worldB(page).click();
  await page.evaluate(() => {
    window.gardenManagement.loseDeletionResponse = true;
    window.gardenManagement.loseDeletionRead = true;
  });
  const dialog = await confirm(page, "世界");
  await dialog.getByRole("button", { name: "この世界を削除する" }).click();
  await expect(dialog.getByRole("alert")).toContainText(
    "削除結果を確認できませんでした",
  );
  await expect(
    dialog.getByRole("button", { name: "この世界を削除する" }),
  ).toBeDisabled();
  await page.evaluate(() => {
    window.gardenManagement.failDeletionRead = false;
  });
  await dialog.getByRole("button", { name: "状態を読み込み直す" }).click();
  await expect(worldB(page)).toHaveCount(0);
  expect(await deletionCalls(page)).toHaveLength(1);
});

test("確認後に版が変わった場は再確認するまで削除しない", async ({ page }) => {
  await page.goto(fixture);
  await tab(page, "箱庭").click();
  await tree(page)
    .getByRole("button", { name: "庭（2）", exact: true })
    .click();
  const dialog = await confirm(page, "場");
  await page.evaluate(() => {
    window.gardenManagement.snapshot.observationWorlds[0].places[1].revision++;
  });
  await expect(
    dialog.getByText("閉じて最新の対象を確認してから、開き直してください。"),
  ).toBeVisible();
  await expect(
    dialog.getByRole("button", { name: "この場を削除する" }),
  ).toBeDisabled();
  await dialog.getByRole("button", { name: "取消" }).click();
  expect(await deletionCalls(page)).toEqual([]);
});

test("同名の別世界を対象とし、名前の入力なしで確認できる", async ({ page }) => {
  await page.goto(fixture);
  await page.getByRole("button", { name: "箱庭", exact: true }).click();
  await page.getByRole("button", { name: /^長い世界の名前.*（2）/ }).click();
  await page
    .getByRole("button", { name: "世界を削除する", exact: true })
    .click();
  const dialog = page.getByRole("dialog", { name: "世界の削除を確認" });
  await expect(dialog).toContainText("（2）");
  await expect(dialog).toContainText("取り消せません");
  await expect(dialog.getByRole("textbox")).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(dialog).toHaveCount(0);
  expect(
    await page.evaluate(() =>
      window.gardenManagement.calls.filter(({ command }) =>
        /delete|select_observation_scope/.test(command),
      ),
    ),
  ).toEqual([]);
});

test("観察先の場を削除すると選択が解除され、別の場へは明示操作で移る", async ({
  page,
}) => {
  await page.goto(fixture);
  await tab(page, "箱庭").click();
  await tree(page)
    .getByRole("button", { name: "庭（1）", exact: true })
    .click();
  const dialog = await confirm(page, "場");
  await dialog.getByRole("button", { name: "この場を削除する" }).click();
  await expect(detail(page)).toContainText("場 1 件");
  expect(
    await page.evaluate(() => window.gardenManagement.observations()[1]),
  ).toBeNull();
  await tree(page).getByRole("button", { name: "庭", exact: true }).click();
  await tab(page, "この場を観察する").click();
  await expect(tab(page, "観察")).toHaveAttribute("aria-current", "page");
  expect(
    await page.evaluate(() => window.gardenManagement.observations()[1]),
  ).toBe("other-a");
  expect(
    await page.evaluate(() =>
      window.gardenManagement.calls.filter(
        ({ command }) => command === "simulation_control",
      ),
    ),
  ).toEqual([]);
});

test("最後の世界の削除後も全住人と登録導線に進める", async ({ page }) => {
  await page.goto(`${fixture}&garden-membership`);
  await tab(page, "箱庭").click();
  for (const [name, count] of [
    [worldB(page), 1],
    [tree(page).getByRole("button", { name: /^LongWorld/ }), 2],
  ]) {
    await name.click();
    const dialog = await confirm(page, "世界");
    await dialog.getByRole("button", { name: "この世界を削除する" }).click();
    await expect
      .poll(async () => (await deletionCalls(page)).length)
      .toBe(count);
    await expect(dialog).toHaveCount(0);
  }
  const final = await confirm(page, "世界");
  await final.getByRole("button", { name: "この世界を削除する" }).click();
  await expect(
    detail(page).getByRole("button", { name: "自分で世界を登録", exact: true }),
  ).toBeVisible();
  await expect(
    page
      .locator("#world-registration")
      .getByRole("button", { name: "サンプルワールドを選ぶ", exact: true }),
  ).toBeVisible();
  await expect(tab(page, "観察")).toBeDisabled();
  await tab(page, "全住人を見る").click();
  await expect(page.getByText("別の場の住人", { exact: true })).toBeVisible();
  await expect(page.getByText("別の世界の住人", { exact: true })).toBeVisible();
  await expect(
    page.getByText("世界未所属の住人", { exact: true }),
  ).toBeVisible();
  expect(
    await page.evaluate(() => ({
      count: window.gardenManagement.snapshot.observationWorlds.length,
      observed: window.gardenManagement.observations(),
      otherWrites: window.gardenManagement.calls.filter(({ command }) =>
        /select_observation_scope|create_observation_|simulation_control/.test(
          command,
        ),
      ),
    })),
  ).toEqual({ count: 0, observed: [null, null], otherWrites: [] });
});

test("削除を拒否したUnknownを表示し、同じ確認から再送しない", async ({
  page,
}) => {
  await page.goto(fixture);
  await tab(page, "箱庭").click();
  await worldB(page).click();
  await page.evaluate(() => {
    window.gardenManagement.deletionError = "WorldDeletionMetadataUnknown";
  });
  const dialog = await confirm(page, "世界");
  const submit = dialog.getByRole("button", { name: "この世界を削除する" });
  await submit.click();
  await expect(dialog.getByRole("alert")).toContainText("送信結果が未確定");
  await expect(submit).toBeDisabled();
  await dialog.getByRole("button", { name: "取消" }).click();
  await expect(worldB(page)).toBeVisible();
  expect(await deletionCalls(page)).toHaveLength(1);
});

test("先に選んだ世界の詳細が遅れて到着しても削除確認は移らない", async ({
  page,
}) => {
  await page.goto(fixture);
  await tab(page, "箱庭").click();
  await page.evaluate(() => window.gardenManagement.holdRead("world-b"));
  await worldB(page).click();
  await tree(page)
    .getByRole("button", { name: /^LongWorld/ })
    .click();
  const dialog = await confirm(page, "世界");
  await page.evaluate(() => window.gardenManagement.release());
  await expect(dialog).toContainText("LongWorld");
  await expect(dialog).toContainText("配下の場 0 件");
  await dialog.getByRole("button", { name: "取消" }).click();
  expect(await deletionCalls(page)).toEqual([]);
});
