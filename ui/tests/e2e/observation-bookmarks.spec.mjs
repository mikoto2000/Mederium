import { expect, test } from "@playwright/test";

const url = "/ui/tests/fixtures/resource-ui.html?scene=observation-paging";
const timeline = (page) => page.getByRole("log", { name: "場の出来事" });
const listButton = (page) =>
  page.getByRole("button", { name: "しおり", exact: true });

test("検索で見つけた古い公開情景を保存し、しおりから元の記録に戻れる", async ({
  page,
}) => {
  await page.setViewportSize({ width: 500, height: 650 });
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=observation-bookmarks",
  );
  await expect(page.locator("#resource-ui-result")).toContainText(
    '"passed":true',
  );
});

test("観察から公開記録を登録し、選んだ本文だけをコピーして解除できる", async ({
  page,
}) => {
  await page.setViewportSize({ width: 500, height: 555 });
  await page.addInitScript(() => {
    window.copiedObservationText = [];
    window.failObservationCopy = false;
    Object.defineProperty(navigator, "clipboard", {
      value: {
        writeText: async (text) => {
          if (window.failObservationCopy) throw new Error("Denied");
          window.copiedObservationText.push(text);
        },
      },
    });
  });
  await page.goto(url);
  const event = timeline(page).locator("article[data-sequence]").last();
  const key = await event.getAttribute("data-sequence");
  expect(BigInt(key)).toBeGreaterThan(BigInt(Number.MAX_SAFE_INTEGER));
  const body = await event.locator("p").textContent();
  const openRecord = event.getByRole("button", { name: "ターンの公開記録" });
  await openRecord.click();
  const detail = page.getByRole("dialog", { name: "ターンの公開記録" });
  await expect(detail.getByText(body, { exact: true })).toBeVisible();
  await detail.getByRole("button", { name: "しおりに追加" }).click();
  await expect(
    detail.getByRole("button", { name: "しおりを解除" }),
  ).toBeVisible();
  await detail.getByRole("button", { name: "閉じる" }).click();
  await expect(openRecord).toBeFocused();
  await listButton(page).click();
  const list = page.getByRole("dialog", { name: "しおり" });
  await expect(list.getByText(body, { exact: true })).toBeVisible();
  expect(await page.evaluate(() => window.copiedObservationText)).toEqual([]);
  await list.getByRole("button", { name: "本文をコピー" }).click();
  await expect(list.getByText("本文をコピーしました。")).toBeVisible();
  expect(await page.evaluate(() => window.copiedObservationText)).toEqual([
    body,
  ]);
  await page.evaluate(() => (window.failObservationCopy = true));
  await list.getByRole("button", { name: "本文をコピー" }).click();
  const fallback = list.getByRole("textbox", { name: "コピーする本文" });
  await expect(fallback).toBeFocused();
  await expect(fallback).toHaveValue(body);
  expect(await page.evaluate(() => window.copiedObservationText)).toEqual([
    body,
  ]);
  await list.getByRole("button", { name: "しおりを解除" }).click();
  await expect(list.getByText("この場のしおりはありません。")).toBeVisible();
  const requests = await page.evaluate(() =>
    window.observationFixture.bookmarkCalls(),
  );
  const changes = requests
    .filter(({ command }) => command === "set_observation_bookmark")
    .map(({ args }) => [args.sequenceKey, args.saved]);
  expect(changes).toEqual([
    [key, true],
    [key, false],
  ]);
});

test("集約された沈黙から元のターンを選択し、場変更後に旧一覧を表示しない", async ({
  page,
}) => {
  await page.goto(url + "&history=4&silence");
  await timeline(page)
    .getByRole("button", { name: "ターンの公開記録" })
    .click();
  const detail = page.getByRole("dialog", { name: "ターンの公開記録" });
  await detail.getByLabel("ターンを選択").selectOption("3");
  await expect(detail.getByText(/ターン 3 · 静かな時間/)).toBeVisible();
  await detail.getByRole("button", { name: "しおりに追加" }).click();
  await expect(detail.getByText("しおりに追加しました。")).toBeVisible();
  await page.keyboard.press("Escape");
  await page.evaluate(() => window.observationFixture.holdBookmarks());
  await listButton(page).click();
  const list = page.getByRole("dialog", { name: "しおり" });
  await expect(list.getByText("公開記録を読み込んでいます。")).toBeVisible();
  await expect
    .poll(() =>
      page.evaluate(() =>
        window.observationFixture
          .bookmarkCalls()
          .some(({ command }) => command === "observation_bookmarks"),
      ),
    )
    .toBe(true);
  await page.evaluate(() => {
    window.observationFixture.replacePlace();
    window.observationFixture.refresh();
  });
  await expect(list).toHaveCount(0);
  await page.evaluate(() => window.observationFixture.releaseBookmarks());
  await listButton(page).click();
  await expect(list.getByText("この場のしおりはありません。")).toBeVisible();
});
