import { expect, test } from "@playwright/test";

const label = "観察をはじめる準備";
const button = (page, name) => page.getByRole("button", { name, exact: true });

test.beforeEach(async ({ context, baseURL }) => {
  await context.route("**/*", (route) =>
    new URL(route.request().url()).origin === baseURL
      ? route.continue()
      : route.abort(),
  );
});

async function expectBothEntries(page, visible) {
  for (const tab of ["箱庭", "観察"]) {
    await button(page, tab).click();
    if (visible) await expect(button(page, label)).toBeVisible();
    else await expect(button(page, label)).toHaveCount(0);
  }
}

test("preparation entry follows the selected world and place", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=multi-scope&preparation",
  );
  const world = page.getByRole("combobox", { name: "世界を選択" });
  const place = page.getByRole("combobox", { name: "場を選択" });
  const originalWorld = await world.inputValue();
  const originalPlace = await place.inputValue();
  await expectBothEntries(page, false);

  await world.selectOption("world-b");
  await expect(
    page.getByRole("button", { name: "観察を始める" }),
  ).toBeDisabled();
  await expectBothEntries(page, true);
  await world.selectOption(originalWorld);
  await expect(
    page.getByRole("button", { name: "観察を始める" }),
  ).toBeEnabled();
  await expectBothEntries(page, false);

  await place.selectOption("second-place");
  await expect(
    page.getByRole("button", { name: "観察を始める" }),
  ).toBeDisabled();
  await expectBothEntries(page, true);
  await place.selectOption(originalPlace);
  await expect(
    page.getByRole("button", { name: "観察を始める" }),
  ).toBeEnabled();
  await expectBothEntries(page, false);

  expect(
    await page.evaluate(() =>
      window.preparationScopeCalls.map(({ command }) => command),
    ),
  ).toEqual(Array(4).fill("select_observation_scope"));
});

test("preparation entry stays available during budget waiting and inconclusive reads", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=onboarding-models",
  );
  await page.waitForFunction(() => Boolean(window.onboardingSnapshot));
  const reflectPreparation = (state) =>
    page.evaluate((state) => {
      const snapshot = window.onboardingSnapshot;
      snapshot.observationPreparation = state;
      snapshot.busy = state === "Active";
      document.dispatchEvent(new Event("visibilitychange"));
    }, state);
  for (const state of [undefined, "Active", "BudgetWaiting"]) {
    await reflectPreparation("Ready");
    await expectBothEntries(page, false);
    await reflectPreparation(state);
    await expectBothEntries(page, true);
  }
  await button(page, label).click();
  const guide = page.getByRole("region", { name: label });
  await expect(guide).toContainText("開始すると予算待ちになります");
  await expect(button(guide, "世界の上限設定")).toBeVisible();
  expect(await page.evaluate(() => window.onboardingCalls)).toEqual([]);
});

test("the garden entry remains available while the first world is being applied", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=onboarding-models",
  );
  await page.waitForFunction(() => Boolean(window.onboardingSnapshot));
  await page.evaluate(() => {
    const snapshot = window.onboardingSnapshot;
    snapshot.catalog = { ...snapshot.catalog, world: null, place: null };
    snapshot.startPreparation = ["ParticipantMissing"];
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await button(page, "箱庭").click();
  await expect(button(page, label)).toBeVisible();
  await button(page, label).click();
  await expect(page.getByRole("region", { name: label })).toBeVisible();
  expect(await page.evaluate(() => window.onboardingCalls)).toEqual([]);
});
