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

for (const width of [320, 1182]) {
  test(`the envelope keeps both mail forms usable at ${width}px without a destination row`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height: 700 });
    await open(page, "&history=3");
    const envelope = page.getByRole("button", {
      name: "話題の種や情景を届ける",
    });
    const dialog = page.getByRole("dialog");
    const kind = dialog.getByLabel("届けるもの");
    const close = dialog.getByRole("button", { name: "閉じる" });
    const send = dialog.getByRole("button", { name: "届ける", exact: true });
    await envelope.press("Enter");
    await expect(kind).toBeFocused();
    for (const mail of [
      {
        value: "Theme",
        name: "話題の種を届ける",
        label: "話題",
        guidance:
          "受け付けた話題はすぐに記録に表示され、住人には次の会話から届きます。",
      },
      {
        value: "Scene",
        name: "情景を届ける",
        label: "情景",
        guidance: "次のターンで住人に届き、正常に終わると記録に表示されます。",
      },
    ]) {
      await kind.selectOption(mail.value);
      await expect(dialog).toHaveAccessibleName(mail.name);
      await expect(dialog).not.toContainText("届け先");
      await expect(dialog).not.toContainText("庭の世界");
      await expect(dialog.locator(":scope > p")).toHaveText([mail.guidance]);
      await expect(dialog.getByText("0 / 4000 文字")).toBeVisible();
      const body = dialog.getByRole("textbox", {
        name: mail.label,
        exact: true,
      });
      await expect(body).toBeInViewport();
      await expect(send).toBeInViewport();
      await expect(close).toBeInViewport();
      expect(
        await dialog.evaluate(
          (element) => element.scrollWidth <= element.clientWidth,
        ),
      ).toBe(true);
    }
    await page.keyboard.press("Tab");
    const body = dialog.getByRole("textbox", { name: "情景", exact: true });
    await expect(body).toBeFocused();
    await body.fill("霧が流れこんだ。");
    await page.keyboard.press("Tab");
    await expect(send).toBeFocused();
    await page.keyboard.press("Tab");
    await expect(close).toBeFocused();
    // Native dialog traversal can pass through browser chrome before returning.
    await page.keyboard.press("Tab");
    if (!(await kind.evaluate((element) => element === document.activeElement)))
      await page.keyboard.press("Tab");
    await expect(kind).toBeFocused();
    await page.keyboard.press("Escape");
    await expect(dialog).toBeHidden();
    await expect(envelope).toBeFocused();
    expect(
      await page.evaluate(() => window.observationFixture.writes()),
    ).toEqual([]);
  });
}

test("the envelope shows the accepted topic immediately", async ({ page }) => {
  await open(page, "&history=3");
  const envelope = page.getByRole("button", { name: "話題の種や情景を届ける" });
  const dialog = page.getByRole("dialog", { name: "話題の種を届ける" });
  const topic = "次の休日の過ごし方";
  await envelope.press("Enter");
  await dialog.getByRole("textbox", { name: "話題", exact: true }).fill(topic);
  await dialog.getByRole("button", { name: "届ける", exact: true }).click();
  await expect(dialog).toBeHidden();
  await expect(page.locator(".success-toast [role=status]")).toContainText(
    "次の会話から届きます",
  );
  const record = log(page).locator("article").filter({ hasText: topic });
  await expect(record).toHaveCount(1);
  await expect(record).toContainText("テーマを届けました");
  const writes = await page.evaluate(() => window.observationFixture.writes());
  expect(writes).toHaveLength(1);
  expect(writes[0]).toMatchObject({
    command: "apply_change",
    args: { value: { kind: "Theme", value: { text: topic } } },
  });
});

test("the envelope scopes scene submission and shows its text only after publication", async ({
  page,
}) => {
  await open(page, "&history=3");
  const envelope = page.getByRole("button", { name: "話題の種や情景を届ける" });
  const dialog = page.getByRole("dialog", { name: "情景を届ける" });
  const send = dialog.getByRole("button", { name: "届ける", exact: true });
  const text = dialog.getByRole("textbox", { name: "情景", exact: true });
  await envelope.press("Enter");
  await page.getByLabel("届けるもの").selectOption("Scene");
  await expect(send).toBeDisabled();
  await text.fill("  ");
  await expect(send).toBeDisabled();
  await text.fill("字".repeat(4001));
  await expect(send).toBeDisabled();
  const description = "淡い霧が庭に流れこんだ。".padEnd(4000, "字");
  const input = `  ${description}  `;
  await text.fill(input);
  await expect(dialog.getByText("4000 / 4000 文字")).toBeVisible();
  await expect(send).toBeEnabled();

  await page.evaluate(() => {
    window.observationFixture.advanceOperationEpoch();
    window.observationFixture.refresh();
  });
  await expect(dialog.getByRole("alert")).toContainText("封筒を開き直して");
  await expect(send).toBeDisabled();
  await dialog.getByRole("button", { name: "閉じる" }).click();
  await expect(envelope).toBeFocused();
  await envelope.press("Enter");
  await page.evaluate(() => {
    window.observationFixture.replaceWorld();
    window.observationFixture.refresh();
  });
  await expect(dialog).toBeHidden();
  expect(await page.evaluate(() => window.observationFixture.writes())).toEqual(
    [],
  );
  await envelope.press("Enter");
  await page.getByLabel("届けるもの").selectOption("Scene");
  await text.fill(input);
  await page.evaluate(() => window.observationFixture.loseSceneReceipt());
  await send.click();
  await expect(dialog.getByRole("alert")).toBeVisible();
  await expect(page.locator(".timeline")).not.toContainText(description);
  await dialog.getByRole("button", { name: "閉じる" }).click();
  await tab(page, "住人").click();
  await expect(log(page)).toHaveCount(0);
  await tab(page, "観察").click();
  await envelope.press("Enter");
  await page.getByLabel("届けるもの").selectOption("Scene");
  await text.fill(description);
  await send.click();
  await expect(dialog).toBeHidden();
  await expect(page.locator(".success-toast [role=status]")).toContainText(
    "情景を預かりました。",
  );
  await expect(log(page)).not.toContainText(description);
  await page.evaluate(() => {
    window.observationFixture.publishScenes();
    window.observationFixture.refresh();
  });
  const published = log(page)
    .locator("article")
    .filter({ hasText: description });
  await expect(published).toHaveCount(1);
  await expect(published).toContainText("· 情景");
  const writes = await page.evaluate(() => window.observationFixture.writes());
  expect(writes).toHaveLength(2);
  expect(writes[1]).toEqual(writes[0]);
  expect(writes[0].args.value.value).toEqual({
    worldId: "replacement-world",
    placeId: "replacement-place",
    text: description,
  });
  expect(writes[0].args.worldScope.operationContext).toMatchObject({
    epoch: "1",
  });

  await envelope.press("Enter");
  await page.getByLabel("届けるもの").selectOption("Scene");
  await text.fill(description);
  await send.click();
  await expect(dialog).toBeHidden();
  const repeated = await page.evaluate(() =>
    window.observationFixture.writes(),
  );
  expect(repeated).toHaveLength(3);
  expect(repeated[2].args.commandId).not.toBe(writes[0].args.commandId);
  await page.evaluate(() => {
    window.observationFixture.publishScenes();
    window.observationFixture.refresh();
  });
  await expect(published).toHaveCount(2);
});

test("unconfirmed scenes keep distinct identities for each place and text", async ({
  page,
}) => {
  await open(page, "&history=3");
  const envelope = page.getByRole("button", { name: "話題の種や情景を届ける" });
  const dialog = page.getByRole("dialog", { name: "情景を届ける" });
  async function loseReceipt(text) {
    await envelope.press("Enter");
    await page.getByLabel("届けるもの").selectOption("Scene");
    await dialog.getByRole("textbox", { name: "情景", exact: true }).fill(text);
    await page.evaluate(() => window.observationFixture.loseSceneReceipt());
    await dialog.getByRole("button", { name: "届ける", exact: true }).click();
    await expect(dialog.getByRole("alert")).toBeVisible();
    await dialog.getByRole("button", { name: "閉じる" }).click();
  }

  await loseReceipt("霧が流れこんだ。");
  await loseReceipt("遠くで鐘が鳴った。");
  await loseReceipt("霧が流れこんだ。");
  await envelope.press("Enter");
  await expect(dialog).toBeVisible();
  await page.evaluate(() => {
    window.observationFixture.replacePlace();
    window.observationFixture.refresh();
  });
  await expect(dialog).toBeHidden();
  await loseReceipt("霧が流れこんだ。");

  const writes = await page.evaluate(() => window.observationFixture.writes());
  expect(writes).toHaveLength(4);
  const [original, differentText, retry, differentPlace] = writes.map(
    ({ args }) => args,
  );
  expect(retry).toEqual(original);
  expect(differentText.value.value.placeId).toBe(original.value.value.placeId);
  expect(differentText.value.value.text).not.toBe(original.value.value.text);
  expect(differentPlace.value.value.text).toBe(original.value.value.text);
  expect(differentPlace.value.value.placeId).not.toBe(
    original.value.value.placeId,
  );
  expect(
    new Set([
      original.commandId,
      differentText.commandId,
      differentPlace.commandId,
    ]).size,
  ).toBe(3);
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
