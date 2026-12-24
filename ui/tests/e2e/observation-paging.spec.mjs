import { expect, test } from "@playwright/test";

const previous = "以前の会話を表示";
const latest = /最新に戻る/;
const log = (page) => page.getByRole("log", { name: "場の出来事" });
const tab = (page, name) =>
  page
    .getByRole("navigation", { name: "画面の切り替え" })
    .getByRole("button", { name, exact: true });

async function open(page, options = "") {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=observation-paging" + options,
  );
  await expect(log(page)).toBeVisible();
}

async function top(page) {
  await log(page).evaluate((element) => {
    element.scrollTop = 0;
  });
}

async function anchor(page) {
  return log(page).evaluate((element) => {
    const top = element.getBoundingClientRect().top;
    const row = [...element.querySelectorAll("article[data-sequence]")].find(
      (article) => article.getBoundingClientRect().bottom > top,
    );
    return {
      first: row.dataset.sequence,
      last: row.dataset.lastSequence,
      offset: row.getBoundingClientRect().top - top,
    };
  });
}

async function expectAnchor(page, saved) {
  await expect
    .poll(() =>
      log(page).evaluate((element, saved) => {
        const row = [
          ...element.querySelectorAll("article[data-sequence]"),
        ].find(
          ({ dataset }) =>
            BigInt(dataset.sequence) <= BigInt(saved.first) &&
            BigInt(dataset.lastSequence) >= BigInt(saved.first),
        );
        return row
          ? Math.abs(
              row.getBoundingClientRect().top -
                element.getBoundingClientRect().top -
                saved.offset,
            )
          : Infinity;
      }, saved),
    )
    .toBeLessThanOrEqual(1);
}

test("old pages retain reading position, retry and return to the latest", async ({
  page,
}) => {
  await page.setViewportSize({ width: 500, height: 555 });
  await open(page);
  const entries = log(page).locator("article");
  await expect(entries.last()).toContainText("記録 2042");
  await expect(entries).toHaveCount(48);
  await expect(
    log(page).getByText("記録 1989 ·", { exact: false }),
  ).toHaveCount(0);
  await top(page);
  await expect(page.getByRole("button", { name: latest })).toBeVisible();

  const button = log(page).getByRole("button", { name: previous });
  const saved = await anchor(page);
  await page.evaluate(() => window.observationFixture.failNext());
  await button.click();
  await expect(log(page).getByRole("status")).toContainText(
    "読み込めませんでした",
  );
  await expectAnchor(page, saved);
  await expect(button).toBeFocused();
  await button.press("Enter");
  await expect(
    log(page).getByText("ターン 1990〜1995", { exact: false }),
  ).toHaveCount(1);
  await expectAnchor(page, saved);
  const requested = await page.evaluate(
    () => window.observationFixture.requests,
  );
  expect(requested).toHaveLength(2);
  expect(requested[0].beforeSequence).toBe("9007199254746969");
  expect(requested[1]).toEqual(requested[0]);

  // Read while the latest polling window advances beyond all displayed events.
  await page.evaluate(() => {
    const fixture = window.observationFixture;
    fixture.append(140);
    fixture.setThemes(25);
    fixture.refresh();
  });
  await expect(
    page.getByRole("button", { name: /最新に戻る.*新着あり/ }),
  ).toBeVisible();
  await expect(entries.last()).toContainText("記録 2042");
  await expectAnchor(page, saved);
  await tab(page, "住人").click();
  await tab(page, "観察").click();
  await expectAnchor(page, saved);
  await page.setViewportSize({ width: 1182, height: 832 });
  await expectAnchor(page, saved);
  await log(page).evaluate((element) => {
    element.scrollTop = element.scrollHeight;
  });
  await expect(page.getByRole("button", { name: latest })).toBeVisible();
  await page.getByRole("button", { name: latest }).click();
  await expect(log(page)).toBeFocused();
  await expect(
    log(page).getByText("記録 2182 ·", { exact: false }),
  ).toBeVisible();
  await expect(
    log(page).getByText("ほかにも受領したテーマがあります"),
  ).toBeVisible();
  await expect(
    log(page).getByText("テーマを届けました", { exact: true }),
  ).toHaveCount(20);
  expect(await page.evaluate(() => window.observationFixture.writes())).toEqual(
    [],
  );
});

test("bounded silence window can reach the first event without dropping the focused control", async ({
  page,
}) => {
  await open(page, "&history=212&silence");
  const earlier = log(page).getByRole("button", { name: previous });
  for (const first of [113, 63, 13, 1]) {
    await top(page);
    await earlier.click();
    const last = Math.min(212, first + 149);
    await expect(log(page).locator("article")).toHaveCount(1);
    await expect(log(page).locator("article")).toContainText(
      `ターン ${first}〜${last}`,
    );
  }
  await expect(earlier).toBeFocused();
  await expect(earlier).toHaveAttribute("aria-disabled", "true");
  await earlier.press("Enter");
  expect(
    await page.evaluate(() => window.observationFixture.requests.length),
  ).toBe(4);
});

test("a late history page cannot overwrite latest or a replacement world", async ({
  page,
}) => {
  await open(page);
  const earlier = log(page).getByRole("button", { name: previous });
  await top(page);
  await page.evaluate(() => window.observationFixture.delayNext());
  await earlier.click();
  await expect(log(page).getByRole("status")).toContainText("読み込み中");
  await page.getByRole("button", { name: latest }).click();
  await page.evaluate(() => window.observationFixture.release());
  await expect(log(page).locator("article")).toHaveCount(48);

  await top(page);
  await page.evaluate(() => window.observationFixture.delayNext());
  await earlier.click();
  await expect(log(page).getByRole("status")).toContainText("読み込み中");
  await page.evaluate(() => {
    window.observationFixture.replaceWorld();
    window.observationFixture.refresh();
  });
  await expect(log(page).locator("article")).toHaveCount(20);
  await expect(page.getByRole("button", { name: latest })).toHaveCount(0);
  await page.evaluate(() => window.observationFixture.release());
  await expect(log(page).locator("article")).toHaveCount(20);
  await expect(
    log(page).getByText("記録 2042 ·", { exact: false }),
  ).toHaveCount(0);
});

test("a tab round trip waits for an abandoned flight before requesting the same page", async ({
  page,
}) => {
  await open(page);
  await top(page);
  const earlier = log(page).getByRole("button", { name: previous });
  await page.evaluate(() => window.observationFixture.delayNext());
  await earlier.click();
  await expect(log(page).getByRole("status")).toContainText("読み込み中");

  await tab(page, "住人").click();
  await tab(page, "観察").click();
  await expect(earlier).toHaveAttribute("aria-disabled", "true");
  await earlier.press("Enter");
  expect(
    await page.evaluate(() => window.observationFixture.requests.length),
  ).toBe(1);
  await page.evaluate(() => window.observationFixture.release());
  await expect(earlier).toHaveAttribute("aria-disabled", "false");
  await expect(log(page).locator("article")).toHaveCount(48);

  await earlier.click();
  await expect(
    log(page).getByText("ターン 1990〜1995", { exact: false }),
  ).toHaveCount(1);
  const requests = await page.evaluate(
    () => window.observationFixture.requests,
  );
  expect(requests).toHaveLength(2);
  expect(requests[1]).toEqual(requests[0]);
});

for (const scope of ["world", "place"]) {
  test(
    "an observation open request is consumed once and a new " +
      scope +
      " starts at latest",
    async ({ page }) => {
      await open(page);
      const entries = log(page).locator("article");
      await top(page);
      const oldAnchor = await anchor(page);
      await tab(page, "住人").click();
      await page.evaluate(() => {
        window.observationFixture.setOpenRequest("1");
        window.observationFixture.refresh();
      });
      await expect(log(page)).toBeVisible();
      await expectAnchor(page, oldAnchor);

      await tab(page, "住人").click();
      const previousReads = await page.evaluate(() =>
        window.observationFixture.snapshotReads(),
      );
      await page.evaluate(() => window.observationFixture.refresh());
      await expect
        .poll(() =>
          page.evaluate(() => window.observationFixture.snapshotReads()),
        )
        .toBeGreaterThan(previousReads);
      await expect(log(page)).toHaveCount(0);

      await page.evaluate((replacement) => {
        const fixture = window.observationFixture;
        if (replacement === "world") fixture.replaceWorld();
        else fixture.replacePlace();
        fixture.setOpenRequest("2");
        fixture.refresh();
      }, scope);
      await expect(log(page)).toBeVisible();
      await expect(entries).toHaveCount(20);
      await expect(page.getByRole("button", { name: latest })).toHaveCount(0);
      await expect(entries.last()).toContainText("記録 20 ·");
      expect(
        await page.evaluate(() => window.observationFixture.writes()),
      ).toEqual([]);
    },
  );
}
