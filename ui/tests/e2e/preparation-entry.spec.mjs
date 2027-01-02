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
  const tree = page.getByRole("region", { name: "世界と場" });
  await expectBothEntries(page, false);

  await button(tree, "世界B").click();
  await button(tree, "Bの場").click();
  await expect(
    page.getByRole("button", { name: "観察を始める" }),
  ).toBeDisabled();
  await expectBothEntries(page, true);
  await expect(button(tree, "庭の世界")).toHaveAttribute(
    "aria-expanded",
    "true",
  );
  await button(tree, "庭").click();
  await expect(
    page.getByRole("button", { name: "観察を始める" }),
  ).toBeEnabled();
  await expectBothEntries(page, false);

  await button(tree, "別の庭").click();
  await expect(
    page.getByRole("button", { name: "観察を始める" }),
  ).toBeDisabled();
  await expectBothEntries(page, true);
  await button(tree, "庭").click();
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

test("preparation entry stays available during accounting review and inconclusive reads", async ({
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
      snapshot.startPreparation =
        state === "Incomplete" ? ["AccountingReviewRequired"] : [];
      document.dispatchEvent(new Event("visibilitychange"));
    }, state);
  for (const state of [undefined, "Active", "Incomplete"]) {
    await reflectPreparation("Ready");
    await expectBothEntries(page, false);
    await reflectPreparation(state);
    await expectBothEntries(page, true);
  }
  await button(page, label).click();
  const guide = page.getByRole("region", { name: label });
  await expect(guide).toBeVisible();
  await expect(guide).toContainText("世界の予算設定は不要です");
  expect(await page.evaluate(() => window.onboardingCalls)).toEqual([]);
  await button(guide, "復旧を確認").click();
  await expect(
    page.getByRole("heading", { name: "復旧", exact: true }),
  ).toBeVisible();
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
