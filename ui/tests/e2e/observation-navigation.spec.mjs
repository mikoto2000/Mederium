import { expect, test } from "@playwright/test";

const fixture = "/ui/tests/fixtures/resource-ui.html";
const navigation = (page) =>
  page.getByRole("navigation", { name: "画面の切り替え" });
const tab = (page, name) =>
  navigation(page).getByRole("button", { name, exact: true });

test.use({ launchOptions: { ignoreDefaultArgs: ["--hide-scrollbars"] } });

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
          width: nav.getBoundingClientRect().width,
          top: nav.getBoundingClientRect().top,
          height: nav.getBoundingClientRect().height,
          tabs: [...nav.querySelectorAll("button")].map(
            (button) => button.getBoundingClientRect().top,
          ),
          overflow:
            document.documentElement.scrollWidth >
            document.documentElement.clientWidth,
        }));
      const start = await geometry();
      expect(start.top).toBe(0);
      expect(start.overflow).toBe(false);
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

test("observation guidance and model preparation distinguish the same world-list states", async ({
  page,
}) => {
  await page.goto(
    fixture +
      "?scene=onboarding-discovery&approved&format-check&existing-model",
  );
  await page.waitForFunction(() => Boolean(window.onboardingSnapshot));
  await page
    .getByRole("button", { name: "観察をはじめる準備", exact: true })
    .click();
  const guide = page.getByRole("region", { name: "観察をはじめる準備" });
  await expect(guide).toBeVisible();
  const observe = tab(page, "観察");
  const notice = page.locator("#observe-unavailable");
  const navBox = await navigation(page).boundingBox();
  const world = {
    id: "world-fixture",
    name: "合成の世界",
    revision: 7,
    places: [],
  };
  const place = {
    id: "place-fixture",
    name: "合成の場",
    revision: 3,
    participants: [],
  };
  const setWorlds = (worlds, fail = false) =>
    page.evaluate(
      ({ worlds, fail }) => {
        const snapshot = window.onboardingSnapshot;
        snapshot.catalog.world = null;
        snapshot.catalog.place = null;
        snapshot.lifecycle = "Stopped";
        snapshot.modelPreparation = [
          { profileId: "fixture-existing-model", status: "CheckResponse" },
        ];
        if (worlds === null) delete snapshot.observationWorlds;
        else snapshot.observationWorlds = worlds;
        window.discovery.failWorldList = fail;
        document.dispatchEvent(new Event("visibilitychange"));
      },
      { worlds, fail },
    );

  for (const [worlds, fail, observationText] of [
    [[], false, "世界を登録すると観察できます。"],
    [null, false, "世界一覧をまだ取得できていません。"],
    [
      [world],
      false,
      "登録済みの世界にはまだ場がありません。箱庭で場を登録してください。",
    ],
    [
      [{ ...world, places: [place] }],
      false,
      "箱庭で場を選び、「この場を観察する」を押してください。",
    ],
    [[world], true, "最新の世界一覧を読み込めませんでした。"],
    [
      [world],
      false,
      "登録済みの世界にはまだ場がありません。箱庭で場を登録してください。",
    ],
  ]) {
    await setWorlds(worlds, fail);
    // Observation guidance still distinguishes the world-list states, while
    // the model response check no longer depends on a registered or selected
    // world. A failed read keeps the preparation steps behind the retry
    // alert.
    if (fail) {
      await expect(guide).toContainText(
        "保存済みの準備状況を確認できませんでした。",
      );
      await expect(
        guide.getByRole("button", { name: "状態を読み込み直す" }),
      ).toBeVisible();
      await expect(
        guide.getByRole("button", { name: "モデルの応答確認へ" }),
      ).toHaveCount(0);
    } else {
      await expect(
        guide.getByRole("button", { name: "モデルの応答確認へ" }),
      ).toBeVisible();
      await expect(guide).not.toContainText("世界はまだ登録されていません。");
      await expect(guide).not.toContainText("観察する場が未選択です。");
    }
    await expect(notice).toBeVisible();
    await expect(observe).toBeDisabled();
    await expect(observe).toHaveAccessibleDescription(observationText);
    expect(await navigation(page).boundingBox()).toEqual(navBox);
  }
  await tab(page, "設定").click();
  await expect(notice).toBeHidden();
  await expect(observe).toHaveAccessibleDescription(
    "登録済みの世界にはまだ場がありません。箱庭で場を登録してください。",
  );
  expect(await page.evaluate(() => window.onboardingCalls)).toEqual([]);
});

test("normal tabs use the same navigation width and rows across wrapping boundaries", async ({
  page,
}, testInfo) => {
  test.setTimeout(60_000);
  await page.setViewportSize({ width: 500, height: 500 });
  await page.goto(fixture + "?scene=multi-scope&tree&compact");
  await expect(tab(page, "観察")).toBeEnabled();
  const measure = () =>
    navigation(page).evaluate((nav) => {
      const box = nav.getBoundingClientRect();
      const root = document.documentElement;
      return {
        width: box.width,
        height: box.height,
        top: box.top,
        rows: [...nav.querySelectorAll("button")].map(
          (button) => button.getBoundingClientRect().top,
        ),
        scrollbar: innerWidth - root.clientWidth,
        scrolls: root.scrollHeight > root.clientHeight,
        overflow: root.scrollWidth > root.clientWidth,
      };
    });
  const widths = [
    ...Array.from({ length: 36 }, (_, index) => 320 + index * 4),
    500,
    1182,
  ];
  const changes = [];
  let scrollbarVerified = false;
  for (const scale of [100, 200]) {
    await page.locator("html").evaluate((html, scale) => {
      html.style.fontSize = scale + "%";
    }, scale);
    for (const width of widths) {
      await page.setViewportSize({ width, height: 500 });
      await tab(page, "観察").press("Enter");
      await expect(tab(page, "観察")).toHaveAttribute("aria-current", "page");
      const {
        scrollbar: _scrollbar,
        scrolls: observeScrolls,
        ...observe
      } = await measure();
      await tab(page, "利用量").press("Enter");
      await expect(tab(page, "利用量")).toHaveAttribute("aria-current", "page");
      const { scrollbar, scrolls: usageScrolls, ...usage } = await measure();
      if (scale === 100 && width === 420) {
        scrollbarVerified = !observeScrolls && usageScrolls && scrollbar > 0;
      }
      if (
        observe.overflow ||
        usage.overflow ||
        JSON.stringify(observe) !== JSON.stringify(usage)
      ) {
        changes.push({ scale, width, observe, usage });
      }
    }
  }
  await testInfo.attach("navigation-wrap-geometry", {
    body: JSON.stringify({ scrollbarVerified, changes }, null, 2),
    contentType: "application/json",
  });
  expect(scrollbarVerified).toBe(true);
  expect(changes).toEqual([]);
});
