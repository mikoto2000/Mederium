import { expect, test } from "@playwright/test";

const fixture = "/ui/tests/fixtures/resource-ui.html";
const explanation =
  "時代や文化、自然の法則、暮らしの習わしなど、この世界の住人が広く知っていることを書きます。";
const examples = [
  ["世界の背景", "満月の夜は潮が空へ昇り、港では鐘を鳴らす習わしがある。"],
  ["場の様子", "岬の灯台には青い灯りと古い鐘がある。"],
  ["住人設定", "灯台守のミナは慎重で、初対面の人には口数が少ない。"],
];
const longBackground = Array.from(
  { length: 20 },
  (_, i) =>
    `${i + 1}章。雲海を渡る船は、季節ごとに変わる風を読み、島々を巡る。旅人は港の案内板で次に吹く風を確かめる。`,
).join("\n\n");
const button = (scope, name) =>
  scope.getByRole("button", { name, exact: true });

async function expectReadable(text, dialog) {
  await expect(text).toBeVisible();
  await text.evaluate((element) =>
    element.scrollIntoView({ block: "center", inline: "nearest" }),
  );
  const layout = await text.evaluate((element) => {
    const dialog = element.closest("dialog");
    const bounds = dialog.getBoundingClientRect();
    const heading = dialog
      .querySelector(".dialog-heading")
      .getBoundingClientRect();
    const range = document.createRange();
    range.selectNodeContents(element);
    return {
      visibleTop: Math.max(bounds.top, heading.bottom) - 1,
      visibleBottom: bounds.bottom + 1,
      visibleLeft: bounds.left,
      visibleRight: bounds.right,
      lines: Array.from(
        range.getClientRects(),
        ({ left, right, top, bottom }) => ({
          left,
          right,
          top,
          bottom,
        }),
      ),
    };
  });
  expect(layout.lines.length).toBeGreaterThan(0);
  const label = await text.innerText();
  for (const { left, right, top, bottom } of layout.lines) {
    expect(left, label).toBeGreaterThanOrEqual(layout.visibleLeft);
    expect(right, label).toBeLessThanOrEqual(layout.visibleRight);
    expect(top, label).toBeGreaterThanOrEqual(layout.visibleTop);
    expect(bottom, label).toBeLessThanOrEqual(layout.visibleBottom);
  }
  expect(
    await dialog.evaluate(
      (element) => element.scrollWidth - element.clientWidth,
    ),
  ).toBe(0);
}

for (const [width, textPercent] of [
  [1182, 100],
  [860, 100],
  [320, 100],
  [320, 200],
]) {
  for (const registered of [false, true]) {
    const title = registered ? "世界の設定" : "自分で世界を登録";
    test(`${title}の背景欄を読む（${width}px、文字${textPercent}%）`, async ({
      page,
      context,
      baseURL,
    }, testInfo) => {
      const external = [];
      await context.route("**/*", (route) => {
        const { origin } = new URL(route.request().url());
        if (origin === baseURL) return route.continue();
        external.push(origin);
        return route.abort();
      });
      await page.setViewportSize({ width, height: 832 });
      const scene = registered ? "garden-additions-management" : "onboarding";
      await page.goto(`${fixture}?scene=${scene}`);
      if (registered) {
        await button(page, "箱庭").click();
        await page.evaluate((markdown) => {
          const world = window.gardenManagement.snapshot.observationWorlds[1];
          world.markdown = markdown;
        }, longBackground);
        await page
          .getByRole("button", { name: /^長い世界の名前.*（2）/ })
          .click();
      }
      const opener = button(page, title);
      await expect(opener).toBeVisible();
      await page.evaluate((percent) => {
        document.documentElement.style.fontSize = `${percent}%`;
        return document.fonts.ready.then(() => undefined);
      }, textPercent);
      const ipcCalls = () =>
        page.evaluate(() =>
          (window.gardenManagement?.calls ?? window.onboardingCalls).filter(
            ({ command }) => command !== "world_usage_chart",
          ),
        );
      const before = await ipcCalls();

      await opener.press("Enter");
      const dialog = page.getByRole("dialog", { name: title, exact: true });
      const background = dialog.getByRole("textbox", {
        name: "世界の背景",
        exact: true,
      });
      await expect(background).toBeVisible();
      const name = dialog.getByRole("textbox", {
        name: "世界の名前",
        exact: true,
      });
      await expect(name).toBeFocused();
      await page.keyboard.press("Tab");
      await expect(background).toBeFocused();
      await expect(background).toHaveValue(registered ? longBackground : "");
      if (registered) await expect(background).toHaveAttribute("readonly", "");
      else await expect(background).toBeEditable();
      const note = registered
        ? /登録後の背景は閲覧専用/
        : /背景は空欄でも登録できます/;
      await expect(background).toHaveAccessibleDescription(
        new RegExp(`${explanation}.*${note.source}`),
      );
      const guide = dialog.getByText(explanation, { exact: true });
      expect(
        await guide.evaluate((element) => getComputedStyle(element).fontSize),
      ).toBe(`${16 * (textPercent / 100)}px`);
      await expectReadable(guide, dialog);
      await expectReadable(dialog.getByText("記入例（架空）"), dialog);
      for (const [term, example] of examples) {
        await expectReadable(
          dialog.getByText(term, { exact: true }).and(dialog.locator("dt")),
          dialog,
        );
        await expectReadable(
          dialog.getByText(example, { exact: true }),
          dialog,
        );
      }
      await expectReadable(dialog.getByText(note), dialog);
      const dimensions = await guide.evaluate((element) => ({
        viewportWidth: window.innerWidth,
        pageContentWidth: document.documentElement.scrollWidth,
        descriptionWidth: element.clientWidth,
        descriptionFontSize: getComputedStyle(element).fontSize,
      }));
      expect(dimensions.viewportWidth).toBe(width);
      expect(dimensions.pageContentWidth).toBeLessThanOrEqual(width);
      await testInfo.attach("world-background-layout", {
        body: JSON.stringify(dimensions),
        contentType: "application/json",
      });
      expect(
        await background.evaluate((field) =>
          new FormData(field.form).get("markdown"),
        ),
      ).toBe(registered ? longBackground : "");
      await page.keyboard.press("Escape");
      await expect(dialog).toBeHidden();
      await expect(opener).toBeFocused();
      expect(await ipcCalls()).toEqual(before);
      expect(external).toEqual([]);
    });
  }
}
