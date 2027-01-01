import { expect, test as base } from "@playwright/test";

const fixture = "/ui/tests/fixtures/resource-ui.html?scene=world-sets&memory";
const title = "ワールドセットを書き出す";
const roster = [
  ["架空の住人", "合成の庭"],
  ["架空の住人", "合成の庭"],
  ["架空の住人（2）", "合成の庭"],
  ["架空の住人", "合成の窓辺"],
];

const test = base.extend({
  guardNetwork: [
    async ({ context, baseURL }, use) => {
      const external = [];
      await context.route("**/*", (route) => {
        const { origin } = new URL(route.request().url());
        if (origin === baseURL) return route.continue();
        external.push(origin);
        return route.abort();
      });
      await use();
      expect(external).toEqual([]);
    },
    { auto: true },
  ],
});

async function openExport(page, query = "") {
  await page.goto(fixture + query);
  await page.getByRole("button", { name: "設定", exact: true }).click();
  await page
    .getByRole("navigation", { name: "設定の目次" })
    .getByRole("button", { name: "インポート・エクスポート" })
    .click();
  const opener = page.getByRole("button", { name: title, exact: true });
  await opener.click();
  const dialog = page.getByRole("dialog", { name: title });
  await dialog.getByRole("button", { name: "書き出す構成を確認" }).click();
  await expect(definitions(dialog)).toHaveCount(4);
  return { dialog, opener };
}

const definitions = (dialog) =>
  dialog.getByRole("checkbox", { name: /の住人の定義を含める$/ });
const memories = (dialog) =>
  dialog.getByRole("checkbox", { name: /の長期記憶本文を含める$/ });

test("world-set selections and a pending memory review keep the save boundary", async ({
  page,
}) => {
  const { dialog, opener } = await openExport(page, "&holdMemoryReview");
  const all = dialog.getByRole("button", { name: "住人を全選択" });
  const clear = dialog.getByRole("button", { name: "住人の選択を解除" });
  const preview = dialog.getByRole("button", { name: "書き出す構成を確認" });
  const save = dialog.getByRole("button", { name: "保存先を選ぶ" });
  const review = dialog.getByRole("button", { name: "共有する長期記憶を確認" });
  const close = dialog.getByRole("button", { name: `${title}を閉じる` });
  const checks = dialog.getByRole("checkbox");
  const calls = (command) =>
    page.evaluate(
      (command) =>
        window.worldSetCalls.filter((call) => call.command === command),
      command,
    );
  const definition = definitions(dialog).nth(1);
  const memory = memories(dialog).nth(1);
  const hold = async () => {
    await review.click();
    await expect
      .poll(() => page.evaluate(() => typeof window.finishWorldSetReview))
      .toBe("function");
    for (const check of await checks.all()) await expect(check).toBeDisabled();
    await expect(close).toBeDisabled();
    expect(await calls("export_reviewed_world_set")).toHaveLength(0);
    await page.evaluate(() => {
      window.finishWorldSetReview();
      delete window.finishWorldSetReview;
    });
    await expect(dialog.getByText(/保存先は平文 ZIP/)).toBeVisible();
  };

  for (const check of await definitions(dialog).all())
    await expect(check).not.toBeChecked();
  await expect(memories(dialog)).toHaveCount(0);
  await save.click();
  await expect(dialog).not.toBeVisible();
  await opener.click();
  await preview.click();
  await definition.check();
  await save.click();
  await expect(dialog).not.toBeVisible();
  expect(
    (await calls("export_world_set")).map(({ args }) => args.residentKeys),
  ).toEqual([[], ["world-set-resident-b"]]);

  await opener.click();
  await preview.click();
  await all.click();
  await expect(memories(dialog)).toHaveCount(4);
  for (const check of await memories(dialog).all())
    await expect(check).not.toBeChecked();
  await memory.check();
  await memories(dialog).first().check();
  await definition.uncheck();
  await expect(memories(dialog)).toHaveCount(3);
  await definition.check();
  await expect(memory).not.toBeChecked();
  await expect(memories(dialog).first()).toBeChecked();
  await clear.click();
  await expect(memories(dialog)).toHaveCount(0);
  await all.click();
  for (const check of await memories(dialog).all())
    await expect(check).not.toBeChecked();
  await memory.check();
  await hold();
  await close.click();
  await expect(opener).toBeFocused();
  expect(await calls("export_reviewed_world_set")).toHaveLength(0);

  await opener.click();
  await preview.click();
  await definition.check();
  await memories(dialog).check();
  await hold();
  expect(
    (await calls("review_world_set_export")).map(({ args }) => [
      args.residentKeys,
      args.memoryKeys,
    ]),
  ).toEqual([
    [
      [
        "world-set-resident-a",
        "world-set-resident-b",
        "world-set-resident-c",
        "world-set-resident-d",
      ],
      ["world-set-resident-b"],
    ],
    [["world-set-resident-b"], ["world-set-resident-b"]],
  ]);
  await dialog
    .getByRole("button", { name: "平文 ZIP の共有を確認して保存先を選ぶ" })
    .click();
  await expect(dialog).not.toBeVisible();
  const saves = await calls("export_reviewed_world_set");
  expect(saves).toHaveLength(1);
  expect(saves[0].args).toEqual({
    previewId: expect.stringMatching(/^memory-review-\d+$/),
  });
});

async function measure(checks) {
  return checks.evaluateAll((inputs) =>
    inputs.map((input) => {
      const label = input.labels[0];
      const walker = document.createTreeWalker(label, NodeFilter.SHOW_TEXT);
      let node = walker.nextNode();
      while (node && !node.textContent.trim()) node = walker.nextNode();
      const range = document.createRange();
      range.selectNodeContents(node);
      const boxes = [...range.getClientRects()];
      const first = boxes[0];
      const target = input.getBoundingClientRect();
      const labelBox = label.getBoundingClientRect();
      const css = getComputedStyle(label);
      const center = target.top + target.height / 2;
      return {
        width: target.width,
        leftOffset: target.left - labelBox.left - parseFloat(css.paddingLeft),
        gap: first.left - target.right,
        cssGap: parseFloat(css.columnGap) || 0,
        centerFromTop: center - first.top,
        centerToBottom: first.bottom - center,
        lineCount: boxes.length,
        lineOffset: Math.max(
          ...boxes.map((box) => Math.abs(box.left - first.left)),
        ),
        top: labelBox.top,
        bottom: labelBox.bottom,
        lastLineBottom: boxes.at(-1).bottom,
      };
    }),
  );
}

async function inspectAndClose(page, name, count) {
  const dialog = page.getByRole("dialog", { name });
  const checks = dialog.getByRole("checkbox");
  await expect(checks).toHaveCount(count);
  await expect(
    dialog.locator(".checkbox-field input[type=checkbox]:visible"),
  ).toHaveCount(count);
  const rows = await measure(checks);
  for (const row of rows) {
    expect(row.gap).toBeGreaterThan(0);
    expect(row.centerFromTop).toBeGreaterThanOrEqual(0);
    expect(row.centerToBottom).toBeGreaterThanOrEqual(0);
  }
  const fields = await dialog
    .locator(
      "input[type=text]:visible, input:not([type]):visible, select:visible, textarea:visible",
    )
    .evaluateAll((elements) =>
      elements.map((element) => {
        const { x, y, width, height } = element.getBoundingClientRect();
        return { tag: element.tagName, x, y, width, height };
      }),
    );
  console.log(JSON.stringify({ name, rows, fields }));
  await page.keyboard.press("Escape");
  await expect(dialog).toBeHidden();
}

test("existing registration and definition correction checkboxes use the shared layout", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=resident-files&cards",
  );
  const button = (name) => page.getByRole("button", { name, exact: true });
  const inspectCorrection = async (name) => {
    const dialog = page.getByRole("dialog", { name });
    await dialog.getByLabel("訂正後の本文").fill("合成の訂正文");
    await dialog.getByRole("button", { name: "差分を確認する" }).click();
    await inspectAndClose(page, name, 1);
  };
  await button("住人").click();
  await button("新しい住人を登録").click();
  await inspectAndClose(page, "新しい住人を登録", 2);
  const first = page.getByRole("article").first();
  await first.getByRole("button", { name: "操作" }).click();
  await first.getByRole("button", { name: "誤記を訂正する" }).click();
  await inspectCorrection("住人設定の誤記訂正");
  await button("箱庭").click();
  await button("誤記を訂正する").click();
  await inspectCorrection("世界の背景の誤記訂正");
});

test("existing model checkboxes use the shared layout", async ({ page }) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=onboarding-discovery&approved&format-check&existing-model",
  );
  await page.getByRole("button", { name: "設定", exact: true }).click();
  const models = page.getByRole("article", { name: "東の接続先" });
  for (const name of ["モデルを登録", "モデル情報を編集"]) {
    await models.getByRole("button", { name, exact: true }).click();
    await inspectAndClose(page, name, 1);
  }
  const name = "API形式とモデル情報を確認";
  await models.getByRole("button", { name, exact: true }).click();
  const dialog = page.getByRole("dialog", { name });
  await dialog
    .getByRole("combobox", { name: "API形式", exact: true })
    .selectOption("OpenAIResponses");
  await expect(
    dialog
      .getByRole("group", { name: "接続先の仕様で確認した推論強度" })
      .getByRole("checkbox"),
  ).toHaveCount(7);
  await expect(
    dialog.getByRole("checkbox", { name: /記憶整理向けの非推論も確認/ }),
  ).toBeVisible();
  await inspectAndClose(page, name, 8);
});

test("retired accounting controls are absent from usage and companion surfaces", async ({
  page,
}) => {
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=companion");
  const nav = page.getByRole("navigation").filter({
    has: page.getByRole("button", { name: "利用量", exact: true }),
  });
  await nav.getByRole("button", { name: "利用量", exact: true }).click();
  await expect(
    page.getByRole("heading", { name: "利用量を振り返る" }),
  ).toBeVisible();
  await expect(page.getByRole("checkbox")).toHaveCount(0);
  await nav.getByRole("button", { name: "観察仲間", exact: true }).click();
  const companion = page.getByRole("region", { name: "観察仲間", exact: true });
  await expect(companion).toBeVisible();
  await expect(companion.getByRole("checkbox")).toHaveCount(0);
  await companion.getByRole("button", { name: "観察仲間の設定" }).click();
  const settings = page.locator("#settings-companion");
  await expect(
    settings.getByRole("heading", { name: "観察仲間" }),
  ).toBeVisible();
  await expect(settings.getByRole("checkbox")).toHaveCount(0);
});

for (const [width, height, largeText] of [
  [1182, 832, false],
  [500, 650, false],
  [430, 650, false],
  [500, 650, true],
]) {
  test(`world-set checkbox layout at ${width}px${largeText ? " with 200% text" : ""}`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height });
    const { dialog, opener } = await openExport(page);
    await dialog.getByRole("button", { name: "住人を全選択" }).click();
    const checks = dialog.getByRole("checkbox");
    await expect(checks).toHaveCount(8);

    // Measure the browser's native width under the existing shared style.
    const nativeWidth = await dialog.evaluate((element) => {
      const label = document.createElement("label");
      label.className = "checkbox-field";
      const input = document.createElement("input");
      input.type = "checkbox";
      label.append(input, "合成の比較用ラベル");
      element.append(label);
      const width = input.getBoundingClientRect().width;
      label.remove();
      return width;
    });
    if (largeText) {
      await dialog.evaluate((element) => {
        element.style.fontSize = "200%";
      });
    }
    for (const [index, [name, place]] of roster.entries()) {
      const number = index + 1;
      for (const item of ["住人の定義", "長期記憶本文"]) {
        const check = dialog.getByRole("checkbox", {
          name: `一覧番号 ${number} の${item}を含める`,
          exact: true,
        });
        await expect(check).toHaveAccessibleDescription(
          `一覧番号 ${number} 名前 ${name} 場 ${place}`,
        );
      }
    }
    if (width < 1182) {
      // Exercise wrapping on translated/custom text without touching the fixture DTO.
      await memories(dialog)
        .first()
        .evaluate((input) => {
          const label = input.labels[0];
          const text =
            "合成の長い日本語ラベルを折り返して確認します".repeat(3) +
            "ContinuousSyntheticLabel".repeat(5);
          (label.querySelector("span") ?? label.lastChild).textContent = text;
        });
    }

    const rows = await measure(checks);
    const horizontalOverflow = await dialog.evaluate(
      (element) => element.scrollWidth - element.clientWidth,
    );
    console.log(
      JSON.stringify({
        width,
        largeText,
        nativeWidth,
        horizontalOverflow,
        rows,
      }),
    );
    for (const [index, row] of rows.entries()) {
      expect
        .soft(Math.abs(row.leftOffset), `row ${index + 1} left edge`)
        .toBeLessThanOrEqual(2);
      expect
        .soft(Math.abs(row.gap - row.cssGap), `row ${index + 1} gap`)
        .toBeLessThanOrEqual(2);
      expect
        .soft(row.centerFromTop, `row ${index + 1} first line top`)
        .toBeGreaterThanOrEqual(0);
      expect
        .soft(row.centerToBottom, `row ${index + 1} first line bottom`)
        .toBeGreaterThanOrEqual(0);
      expect
        .soft(
          Math.abs(row.width - nativeWidth),
          `row ${index + 1} native width`,
        )
        .toBeLessThanOrEqual(2);
      expect
        .soft(row.lineOffset, `row ${index + 1} wrapped indent`)
        .toBeLessThanOrEqual(2);
      expect
        .soft(row.lastLineBottom, `row ${index + 1} text bounds`)
        .toBeLessThanOrEqual(row.bottom + 2);
      if (index > 0)
        expect.soft(row.top).toBeGreaterThanOrEqual(rows[index - 1].bottom);
    }
    expect.soft(horizontalOverflow).toBeLessThanOrEqual(1);
    if (width < 1182) expect.soft(rows[1].lineCount).toBeGreaterThan(1);
    if (test.info().errors.length) return;

    const firstDefinition = definitions(dialog).first();
    const firstMemory = memories(dialog).first();
    await firstDefinition.focus();
    await page.keyboard.press("Tab");
    await expect(firstMemory).toBeFocused();
    expect(
      await firstMemory.evaluate((input) => {
        const css = getComputedStyle(input);
        return (
          input.matches(":focus-visible") &&
          css.outlineStyle !== "none" &&
          parseFloat(css.outlineWidth) > 0
        );
      }),
    ).toBe(true);
    await page.keyboard.press("Space");
    await expect(firstMemory).toBeChecked();
    await page.keyboard.press("Shift+Tab");
    await expect(firstDefinition).toBeFocused();

    const label = firstMemory.locator("xpath=..").locator("span");
    for (const line of width < 1182 ? ["last", "first"] : ["first"]) {
      const point = await label.evaluate((span, line) => {
        const range = document.createRange();
        range.selectNodeContents(span);
        const lineBox = () => {
          const boxes = [...range.getClientRects()];
          return line === "last" ? boxes.at(-1) : boxes[0];
        };
        const dialog = span.closest("dialog");
        const viewport = dialog.getBoundingClientRect();
        const target = lineBox();
        dialog.scrollTop += target.top - (viewport.top + viewport.height * 0.6);
        const { left, top, height } = lineBox();
        return {
          x: left + 2,
          y: top + height / 2,
        };
      }, line);
      const checked = await firstMemory.isChecked();
      await page.mouse.click(point.x, point.y);
      if (checked) await expect(firstMemory).not.toBeChecked();
      else await expect(firstMemory).toBeChecked();
    }
    await page.keyboard.press("Escape");
    await expect(dialog).not.toBeVisible();
    await expect(opener).toBeFocused();
  });
}
