import { expect, test } from "@playwright/test";

const fixture = "/ui/tests/fixtures/resource-ui.html";
const navigation = (page) =>
  page.getByRole("navigation", { name: "画面の切り替え" });
const tab = (page, name) =>
  navigation(page).getByRole("button", { name, exact: true });

test.beforeEach(async ({ context, baseURL }) => {
  await context.route("**/*", (route) =>
    new URL(route.request().url()).origin === baseURL
      ? route.continue()
      : route.abort(),
  );
});

test("the first frame and worldless settings use the same navigation and describe unavailable observation", async ({
  page,
}) => {
  await page.goto(fixture + "?scene=onboarding&holdInitialSnapshot");
  const observe = tab(page, "観察");
  await expect(
    page.getByRole("main").getByText("箱庭を読み込んでいます…"),
  ).toBeVisible();
  await expect(observe).toHaveAccessibleDescription("箱庭を読み込んでいます…");
  await expect(page.locator(".layout > header")).toHaveCount(0);
  const top = await navigation(page).boundingBox();
  expect(top.y).toBe(0);
  await page.waitForFunction(
    () => typeof window.releaseInitialSnapshot === "function",
  );
  await page.evaluate(() => window.releaseInitialSnapshot());
  await expect(page.getByText("世界を登録すると観察できます。")).toBeVisible();
  await tab(page, "設定").click();
  await expect(page.getByText("世界を登録すると観察できます。")).toBeHidden();
  await expect(observe).toHaveAccessibleDescription(
    "世界を登録すると観察できます。",
  );
  await observe.press("Enter");
  await expect(tab(page, "設定")).toHaveAttribute("aria-current", "page");
  await page
    .getByRole("navigation", { name: "設定の目次" })
    .getByRole("button", { name: "アプリ情報" })
    .click();
  await expect(
    page.getByText("Mederium ui-fixture", { exact: true }),
  ).toBeVisible();
  await expect(navigation(page).locator("select")).toHaveCount(0);
  expect(await navigation(page).boundingBox()).toEqual(top);
});

for (const width of [1182, 500, 320]) {
  test(
    "navigation holds its geometry across all tabs at " + width + "px",
    async ({ page }) => {
      await page.setViewportSize({ width, height: 832 });
      await page.goto(fixture + "?scene=multi-scope&tree&compact");
      await expect(tab(page, "観察")).toBeEnabled();
      if (width === 320) {
        await page
          .locator("html")
          .evaluate((html) => (html.style.fontSize = "200%"));
      }
      const geometry = () =>
        navigation(page).evaluate((nav) => ({
          top: nav.getBoundingClientRect().top,
          height: nav.getBoundingClientRect().height,
          tabs: [...nav.querySelectorAll("button")].map(
            (button) => button.getBoundingClientRect().top,
          ),
          overflow: document.documentElement.scrollWidth - innerWidth,
        }));
      const start = await geometry();
      expect(start.top).toBe(0);
      expect(start.overflow).toBe(0);
      for (const name of [
        "住人",
        "利用量",
        "設定",
        "観察仲間",
        "箱庭",
        "観察",
      ]) {
        await tab(page, name).press("Enter");
        await expect(tab(page, name)).toHaveAttribute("aria-current", "page");
        await expect(
          navigation(page).locator("select, .nav-scope"),
        ).toHaveCount(0);
        expect(await geometry()).toEqual(start);
      }
      await expect(
        page.getByRole("button", { name: "コンパクト表示" }),
      ).toBeVisible();
      await expect(navigation(page).getByText("コンパクト表示")).toHaveCount(0);
      await expect(page.locator(".simulation-status")).toContainText(
        "庭の世界",
      );
    },
  );
}

test("registered worlds without an observation target keep guidance in the garden across readbacks", async ({
  page,
}) => {
  const url = fixture + "?scene=garden-additions-management";
  await page.goto(url);
  const observe = tab(page, "観察");
  await expect(observe).toBeEnabled();
  const before = await navigation(page).boundingBox();
  await page.evaluate(() => {
    const { snapshot } = window.gardenManagement;
    snapshot.observationWorlds = [snapshot.observationWorlds[0]];
    snapshot.catalog = { ...snapshot.catalog, world: null, place: null };
    snapshot.editingCatalog = snapshot.catalog;
    document.dispatchEvent(new Event("visibilitychange"));
  });
  const notice = page.locator("#observe-unavailable");
  await expect(notice).toBeVisible();
  await expect(observe).toHaveAccessibleDescription(
    "箱庭で場を選び、「この場を観察する」を押してください。",
  );
  for (const name of ["住人", "利用量", "設定", "観察仲間"]) {
    await tab(page, name).click();
    await expect(notice).toBeHidden();
    expect(await navigation(page).boundingBox()).toEqual(before);
  }
  await tab(page, "箱庭").click();
  const tree = page.getByRole("complementary", { name: "世界と場" });
  await tree.getByRole("button", { name: "庭（2）", exact: true }).click();
  await page.getByRole("button", { name: "この場を観察する" }).click();
  await expect(observe).toHaveAttribute("aria-current", "page");
  await expect(notice).toHaveCount(0);
  expect(await navigation(page).boundingBox()).toEqual(before);
  expect(await page.evaluate(() => window.gardenManagement.calls)).toEqual([
    {
      command: "select_observation_scope",
      args: expect.objectContaining({
        destination: expect.objectContaining({
          placeId: "other-a",
          placeRevision: 3,
        }),
      }),
    },
  ]);
  await page.evaluate(() => {
    const { snapshot } = window.gardenManagement;
    snapshot.observationWorlds = [];
    snapshot.catalog = { ...snapshot.catalog, world: null, place: null };
    snapshot.editingCatalog = snapshot.catalog;
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await expect(notice).toHaveText("世界を登録すると観察できます。");
  expect(await navigation(page).boundingBox()).toEqual(before);
  await page.reload();
  await expect(observe).toBeEnabled();
  await expect(page.locator(".layout > header")).toHaveCount(0);
  expect(await navigation(page).boundingBox()).toEqual(before);
});
