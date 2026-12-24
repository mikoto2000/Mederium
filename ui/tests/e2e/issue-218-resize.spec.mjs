import { expect, test } from "@playwright/test";

const initialViewport = { width: 860, height: 620 };

async function freezeNearBottom(page) {
  await page.setViewportSize(initialViewport);
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=observation-paging",
  );
  const log = page.getByRole("log", { name: "場の出来事" });
  const rows = log.locator("article");
  await expect(rows.last()).toContainText("記録 2042 ·");
  await log.evaluate((element) => {
    element.scrollTop = element.scrollHeight - element.clientHeight - 100;
  });
  const latest = page.getByRole("button", { name: /最新に戻る/ });
  await expect(latest).toBeVisible();
  await page.evaluate(() => {
    window.observationFixture.append(1);
    window.observationFixture.refresh();
  });
  await expect(latest).toHaveText("最新に戻る（新着あり）");
  await expect(rows.last()).toContainText("記録 2042 ·");
  return { log, rows, latest };
}

for (const [axis, viewport] of [
  ["width", { width: 1182, height: 620 }],
  ["height", { width: 860, height: 900 }],
]) {
  test(`a viewport ${axis} change keeps the reading window frozen`, async ({
    page,
  }) => {
    const { log, rows, latest } = await freezeNearBottom(page);
    const originalTop = await log.evaluate((element) => element.scrollTop);
    await page.setViewportSize(viewport);
    // Let layout and scroll observers run before asserting the reading state.
    await page.evaluate(
      () =>
        new Promise((resolve) =>
          requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
        ),
    );
    await expect(rows.last()).toContainText("記録 2042 ·", { timeout: 2000 });
    await expect(latest).toHaveText("最新に戻る（新着あり）");
    if (axis === "height") {
      const distanceToBottom = await log.evaluate(
        (element) =>
          element.scrollHeight - element.clientHeight - element.scrollTop,
      );
      expect(Math.abs(distanceToBottom)).toBeLessThanOrEqual(1);

      await page.setViewportSize(initialViewport);
      await expect
        .poll(() =>
          log.evaluate(
            (element, top) => Math.abs(element.scrollTop - top),
            originalTop,
          ),
        )
        .toBeLessThanOrEqual(1);
      await expect(rows.last()).toContainText("記録 2042 ·");
      await expect(latest).toHaveText("最新に戻る（新着あり）");
    }
  });
}

test("scrolling to the bottom with an overlapping window still resumes following", async ({
  page,
}) => {
  const { log, rows, latest } = await freezeNearBottom(page);
  await log.press("End");
  await expect(rows.last()).toContainText("記録 2043 ·");
  await expect(latest).toHaveCount(0);
});
