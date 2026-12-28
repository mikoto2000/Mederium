import { expect, test } from "@playwright/test";

async function expectBudgetAtRightEdge(tabs) {
  const { chat, diary, usage, left, right, gap } = await tabs.evaluate(
    (nav) => {
      const navBox = nav.getBoundingClientRect();
      const style = getComputedStyle(nav);
      const [chat, diary, usage] = [...nav.querySelectorAll("button")].map(
        (button) => {
          const { left, right, top } = button.getBoundingClientRect();
          const { marginLeft, marginRight } = getComputedStyle(button);
          return {
            left: left - parseFloat(marginLeft),
            right: right + parseFloat(marginRight),
            top,
          };
        },
      );
      return {
        chat,
        diary,
        usage,
        left: navBox.left + parseFloat(style.paddingLeft),
        right: navBox.right - parseFloat(style.paddingRight),
        gap: parseFloat(style.columnGap),
      };
    },
  );
  expect(chat.left).toBeCloseTo(left, 0);
  expect(diary.left).toBeCloseTo(chat.right + gap, 0);
  expect(diary.top).toBeCloseTo(chat.top, 0);
  expect(usage.top).toBeCloseTo(chat.top, 0);
  expect(usage.right).toBeCloseTo(right, 0);
}

test("companion puts budget and usage at the right edge of its tab row", async ({
  page,
  context,
  baseURL,
}) => {
  const externalRequests = [];
  await context.route("**/*", (route) => {
    if (new URL(route.request().url()).origin === baseURL)
      return route.continue();
    externalRequests.push(route.request().url());
    return route.abort();
  });
  await page.setViewportSize({ width: 1182, height: 835 });
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=companion");
  await page
    .getByRole("navigation", { name: "画面の切り替え" })
    .getByRole("button", { name: "観察仲間" })
    .press("Enter");
  const companion = page.getByRole("region", {
    name: "観察仲間",
    exact: true,
  });
  const tabs = companion.getByRole("navigation", { name: "観察仲間の表示" });
  const chat = tabs.getByRole("button", { name: "チャット" });
  const diary = tabs.getByRole("button", { name: "観察日誌" });
  const usage = tabs.getByRole("button", { name: "予算・利用実績" });

  await expect(
    companion.getByText("この対象のチャットはまだありません。"),
  ).toBeVisible();

  await expectBudgetAtRightEdge(tabs);

  for (const width of [681, 680, 679, 410, 320]) {
    await page.setViewportSize({ width, height: 835 });
    const bounds = await tabs.boundingBox();
    expect(bounds.x).toBeGreaterThanOrEqual(0);
    expect(bounds.x + bounds.width).toBeLessThanOrEqual(width);
    const boxes = await Promise.all(
      [chat, diary, usage].map((tab) => tab.boundingBox()),
    );
    for (const box of boxes) {
      expect(box.x).toBeGreaterThanOrEqual(bounds.x);
      expect(box.x + box.width).toBeLessThanOrEqual(bounds.x + bounds.width);
    }
    for (const [index, box] of boxes.slice(1).entries()) {
      const previous = boxes[index];
      if (box.y === previous.y) {
        expect(box.x).toBeGreaterThanOrEqual(previous.x + previous.width);
      } else {
        expect(box.y).toBeGreaterThanOrEqual(previous.y + previous.height);
      }
    }
  }

  await expect(chat).toHaveAttribute("aria-pressed", "true");
  await companion.getByRole("button", { name: "観察仲間の設定" }).focus();
  await page.keyboard.press("Tab");
  await expect(chat).toBeFocused();
  await page.keyboard.press("Tab");
  await expect(diary).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(diary).toHaveAttribute("aria-pressed", "true");
  await expect(chat).toHaveAttribute("aria-pressed", "false");
  await expect(
    companion.getByText("保存された日誌はありません。"),
  ).toBeVisible();
  await page.keyboard.press("Tab");
  await expect(usage).toBeFocused();
  await expect(usage).toHaveCSS("outline-style", "solid");
  await page.keyboard.press("Space");
  await expect(usage).toHaveAttribute("aria-pressed", "true");
  await expect(diary).toHaveAttribute("aria-pressed", "false");
  await expect(
    companion.getByRole("heading", { name: "観察仲間の利用実績" }),
  ).toBeVisible();
  await expect(
    companion.getByRole("heading", { name: "窓辺の箱庭の観察仲間予算" }),
  ).toBeVisible();
  await expect(companion.getByText("10,000 トークン").first()).toBeVisible();
  await expect(
    companion.getByText("記録された利用はありません。"),
  ).toBeVisible();
  await page.keyboard.press("Shift+Tab");
  await expect(diary).toBeFocused();
  await page.keyboard.press("Shift+Tab");
  await expect(chat).toBeFocused();
  await page.keyboard.press("Space");
  await expect(chat).toHaveAttribute("aria-pressed", "true");
  await expect(usage).toHaveAttribute("aria-pressed", "false");
  await expect(
    companion.getByText("この対象のチャットはまだありません。"),
  ).toBeVisible();

  const actions = await page.evaluate(() =>
    window.companionFixture.calls.map(({ action }) => action),
  );
  expect(new Set(actions)).toEqual(
    new Set(["profile", "tree", "history", "budget", "usage"]),
  );
  expect(externalRequests).toEqual([]);
});

test("companion keeps budget and usage at the right edge without a registered world", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1182, height: 835 });
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=companion");
  await page.evaluate(() => window.companionFixture.setTree(() => []));
  await page
    .getByRole("navigation", { name: "画面の切り替え" })
    .getByRole("button", { name: "観察仲間" })
    .press("Enter");
  const companion = page.getByRole("region", {
    name: "観察仲間",
    exact: true,
  });
  const tree = companion.getByRole("navigation", {
    name: "観察仲間の世界と場",
  });
  const emptyState = tree.getByText(
    "まだ世界がありません。箱庭画面で世界を登録できます。",
    { exact: true },
  );
  await expect(emptyState).toBeVisible();
  const tabs = companion.getByRole("navigation", { name: "観察仲間の表示" });
  await expectBudgetAtRightEdge(tabs);
  const usage = tabs.getByRole("button", { name: "予算・利用実績" });
  await usage.click();
  await expect(usage).toHaveAttribute("aria-pressed", "true");
  await expect(emptyState).toBeVisible();
  await expect(
    companion.getByRole("region", { name: "観察仲間の利用実績" }),
  ).toHaveCount(0);
  await expect(
    companion.getByText("予算と利用実績を確認する世界を選んでください。"),
  ).toHaveCount(0);
  const actions = await page.evaluate(() =>
    window.companionFixture.calls.map(({ action }) => action),
  );
  expect(new Set(actions)).toEqual(new Set(["profile", "tree"]));
});

for (const width of [410, 1182]) {
  test(
    "companion keeps a confirmed diary in the original target at " +
      width +
      "px",
    async ({ page, context, baseURL }) => {
      const externalRequests = [];
      await context.route("**/*", (route) => {
        if (new URL(route.request().url()).origin === baseURL)
          return route.continue();
        externalRequests.push(route.request().url());
        return route.abort();
      });
      await page.setViewportSize({ width, height: 835 });
      await page.goto("/ui/tests/fixtures/resource-ui.html?scene=companion");
      const calls = () => page.evaluate(() => window.companionFixture.calls);
      const nav = page.getByRole("navigation", { name: "画面の切り替え" });
      await nav.getByRole("button", { name: "観察仲間" }).press("Enter");
      const companion = page.getByRole("region", {
        name: "観察仲間",
        exact: true,
      });
      const tree = companion.getByRole("navigation", {
        name: "観察仲間の世界と場",
      });
      await expect(
        companion.getByRole("heading", { name: "監視文鳥" }),
      ).toBeVisible();
      await expect(
        tree.getByRole("button", { name: "窓辺の箱庭、未確認 1 ターン" }),
      ).toBeVisible();
      await expect(
        tree.getByRole("button", { name: "同名の庭、未確認 1 ターン" }),
      ).toHaveCount(2);
      await tree
        .getByRole("button", { name: "同名の庭、未確認 1 ターン" })
        .first()
        .press("Enter");
      await expect(companion.getByLabel("観察仲間の現在の対象")).toHaveText(
        "窓辺の箱庭 / 同名の庭",
      );
      await companion
        .getByRole("button", { name: "観察日誌", exact: true })
        .click();
      await expect(
        companion.getByText("保存された日誌はありません。"),
      ).toBeVisible();
      expect(
        (await calls()).some((call) =>
          ["review", "approve"].includes(call.action),
        ),
      ).toBe(false);

      await companion.getByRole("button", { name: "観察仲間の設定" }).click();
      await companion.getByRole("textbox", { name: "名前" }).fill("見張り猫");
      await companion
        .getByRole("spinbutton", { name: "MEMORY 容量（バイト）" })
        .fill("0");
      await companion.getByRole("button", { name: "設定を保存" }).click();
      await expect(
        companion.getByRole("heading", { name: "見張り猫" }),
      ).toBeVisible();
      await companion
        .getByLabel("観察仲間が使う登録済みモデル")
        .selectOption({ index: 1 });
      await companion
        .getByRole("button", { name: "経過を報告してもらう" })
        .click();
      const review = companion.getByRole("region", {
        name: "観察仲間の送信確認",
      });
      await expect(
        review.getByText("窓辺の箱庭 / 同名の庭 · 観察日誌"),
      ).toBeVisible();
      expect(
        (await calls()).filter((call) => call.action === "approve"),
      ).toHaveLength(0);
      await review.getByRole("button", { name: "承認して送信" }).click();
      await expect
        .poll(() => page.evaluate(() => window.companionFixture.ready()))
        .toBe(true);
      await tree
        .getByRole("button", { name: "遠い箱庭、未確認 1 ターン" })
        .click();
      await expect(companion.getByLabel("観察仲間の現在の対象")).toHaveText(
        "遠い箱庭 / 世界全体",
      );
      await page.evaluate(() => window.companionFixture.release());
      await expect(review).toHaveCount(0);
      await expect(
        companion.getByText("保存された日誌はありません。"),
      ).toBeVisible();

      await tree
        .getByRole("button", { name: "同名の庭、未確認 0 ターン" })
        .click();
      await expect(
        companion.getByText("二角取りの遊びを再開した。"),
      ).toBeVisible();
      await companion
        .getByRole("button", { name: "出典 · 同名の庭 ターン 8" })
        .click();
      await expect(
        companion.getByRole("region", { name: "元の公開記録" }),
      ).toContainText("二角取りの遊びを再開した。");
      await companion
        .getByRole("button", { name: "この出来事について話す" })
        .click();
      await expect(companion.getByLabel("観察仲間に話す")).toHaveValue(
        /元の公開記録/,
      );
      await expect(
        companion.getByText("この対象のチャットはまだありません。"),
      ).toBeVisible();
      await companion.getByLabel("公開記録の検索語").fill("二角取り");
      await companion.getByRole("spinbutton", { name: "開始" }).fill("8");
      await companion.getByRole("spinbutton", { name: "終了" }).fill("8");
      await companion.getByRole("button", { name: "公開記録を検索" }).click();
      const search = companion.getByRole("region", {
        name: "公開記録の検索結果",
      });
      await expect(search).toContainText("二角取り");
      await expect(
        search.getByText("報告範囲 1 ターン · 検索区間内の抜粋"),
      ).toBeVisible();
      await expect(search).not.toContainText("欠測");
      await expect(search).toContainText(
        "検索上限に達しました。語や区間を絞ってください。",
      );
      expect(
        (await calls()).filter((call) => call.action === "approve"),
      ).toHaveLength(1);
      expect(externalRequests).toEqual([]);
      expect(
        await page.evaluate(() => document.documentElement.scrollWidth),
      ).toBeLessThanOrEqual(width + 2);

      await nav.getByRole("button", { name: "利用量", exact: true }).click();
      await page.getByRole("button", { name: "観察仲間の利用量" }).click();
      await expect(
        companion.getByRole("heading", { name: "観察仲間の利用実績" }),
      ).toBeVisible();
      await expect(companion.getByText("43 トークン")).toBeVisible();
    },
  );
}

test("companion correction preserves the exact previous usage", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=companion&usagePrecision=1",
  );
  const nav = page.getByRole("navigation", { name: "画面の切り替え" });
  await nav.getByRole("button", { name: "利用量", exact: true }).click();
  await page.getByRole("button", { name: "観察仲間の利用量" }).click();
  const usage = page.getByRole("region", { name: "観察仲間の利用実績" });
  const execution = usage.getByRole("article");
  await expect(execution).toContainText("9,007,199,254,740,993");
  await expect(execution).toContainText("精算保留");
  await execution.getByText("接続先の明細で実績を訂正").click();
  await execution
    .getByRole("spinbutton", { name: "確認できた総使用量（トークン）" })
    .fill("6");
  await execution.getByRole("checkbox", { name: /接続先の明細/ }).check();
  await execution.getByRole("button", { name: "この実績で精算する" }).click();
  await expect(execution).toContainText("精算済み");
  await expect(execution).toContainText("実績 6 · 計上 6");
  const args = await page.evaluate(() =>
    window.companionFixture.calls.filter(
      (call) => call.action === "correctUsage",
    ),
  );
  expect(args).toHaveLength(1);
  expect(args[0].review).toMatchObject({
    operationId: "companion-precision-fixture",
    previouslyKnown: "9007199254740993",
    previousRevision: 1,
    confirmedTotal: 6,
    providerEnded: true,
  });
});
