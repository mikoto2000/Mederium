// Design-only interaction/visual regression. No product database or LLM is used.
const { chromium } = require(
  process.env.MEDERIUM_PLAYWRIGHT_ROOT || "playwright",
);
const { pathToFileURL } = require("node:url");
const path = require("node:path");
const fs = require("node:fs");
const assert = require("node:assert/strict");
(async () => {
  const root = path.resolve(__dirname, "../docs/ui/wireframes");
  const browser = await chromium.launch({
    headless: true,
    executablePath: process.env.MEDERIUM_CHROMIUM || undefined,
  });
  const page = await browser.newPage({
    viewport: { width: 1280, height: 900 },
  });
  page.setDefaultTimeout(5000);
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.route(/^https?:/, (route) => {
    errors.push("Unexpected network: " + route.request().url());
    return route.abort();
  });
  await page.goto(pathToFileURL(path.join(root, "index.html")).href);
  const go = async (id) => {
    if (!(await page.locator("nav").isVisible()))
      await page.locator(".mock-index > summary").click();
    await page.locator(`nav [data-go="${id}"]`).click();
  };
  await go("O01");
  assert.equal(
    await page.locator("#O01 textarea:visible, #O01 input:visible").count(),
    0,
  );
  assert.equal(await page.locator("aside").isVisible(), false);
  assert.equal(
    await page.locator('[data-go="O03"], [data-go="O04"]').count(),
    0,
  );
  const mail = page.getByRole("button", {
    name: "話題の種を届ける",
    exact: true,
  });
  const size = await mail.boundingBox();
  assert.equal(size.width, size.height);
  assert.ok(size.width >= 40 && size.width <= 48);
  const luminance = (hex) => {
    const c = hex
      .replace("#", "")
      .match(/../g)
      .map((x) => parseInt(x, 16) / 255)
      .map((x) => (x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4));
    return c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722;
  };
  const tokens = await page.evaluate(() => {
    const css = getComputedStyle(document.documentElement);
    return Object.fromEntries(
      ["ink", "muted", "paper", "surface", "milk", "lavender", "focus"].map(
        (key) => [key, css.getPropertyValue(`--${key}`).trim()],
      ),
    );
  });
  for (const foreground of ["ink", "muted"]) {
    for (const background of ["paper", "surface", "milk", "lavender"]) {
      const ratio =
        (luminance(tokens[background]) + 0.05) /
        (luminance(tokens[foreground]) + 0.05);
      assert.ok(ratio >= 4.5, `${foreground}/${background}: ${ratio}`);
    }
  }
  await mail.click();
  assert.equal(
    await page.locator("[data-theme-dialog]").getAttribute("aria-modal"),
    "false",
  );
  await page.getByRole("button", { name: "届ける", exact: true }).focus();
  await page.keyboard.press("Tab");
  assert.equal(
    await page
      .getByRole("button", { name: "停止", exact: true })
      .evaluate((el) => el === document.activeElement),
    true,
  );
  await page.locator("[data-theme-input]").fill("もし3人で旅行に行くなら？");
  await page.keyboard.press("Escape");
  assert.equal(
    await mail.evaluate((el) => el === document.activeElement),
    true,
  );
  await mail.click();
  await page.locator("[data-theme-input]").fill("もし3人で旅行に行くなら？");
  await page.getByRole("button", { name: "届ける", exact: true }).click();
  assert.match(
    await page.locator("[data-theme-status]").innerText(),
    /受付済み/,
  );
  assert.equal(await page.locator("[data-public-theme]").count(), 0);
  await page.getByText("設計確認用の操作", { exact: true }).click();
  await page.locator("[data-demo-turn]").click();
  assert.match(await page.locator("[data-public-theme]").innerText(), /旅行/);
  await go("M00");
  await page.locator('#M00 [data-go="M01"]').click();
  await page
    .locator('#M01 [name="name"]')
    .fill("長い日本語の世界設定とA-very-long-English-world-name");
  await page.locator('#M01 button[type="submit"]').click();
  await go("M04");
  await page.getByRole("button", { name: "サンプル", exact: true }).click();
  await page.locator("[data-sample]").click();
  assert.equal(await page.locator('#M04 [name="name"]').inputValue(), "アンネ");
  await page
    .getByRole("button", { name: "ファイル読み込み", exact: true })
    .click();
  await page.locator('#M04 input[type="file"]').setInputFiles({
    name: "SOUL.md",
    mimeType: "text/markdown",
    buffer: Buffer.from("本と旅が好き。"),
  });
  await page.waitForFunction(
    () =>
      document.querySelector('#M04 [name="soul"]').value === "本と旅が好き。",
  );
  await page.locator(".individual-settings > summary").click();
  await page.locator('[data-llm-mode][value="custom"]').check();
  assert.equal(await page.locator("[data-custom-llm]").isVisible(), true);
  await page.locator('[data-budget-mode][value="custom"]').check();
  assert.equal(await page.locator("[data-custom-budget]").isVisible(), true);
  await go("M06");
  for (const [scenario, text] of [
    ["paid", "利用可能"],
    ["missing", "使用量を確定できません"],
    ["bound", "安全な予約上限"],
    ["unknown", "課金特性が不明"],
  ]) {
    await page.locator("[data-scenario]").selectOption(scenario);
    await page.locator("[data-test-demo]").click();
    assert.match(
      await page.locator("[data-test-result]").innerText(),
      new RegExp(text),
    );
  }
  await go("M08");
  await page.locator('#M08 button[type="submit"]').click();
  assert.equal(await page.locator("#M08 [data-impact]").isVisible(), true);
  if (process.argv.includes("--screenshots")) {
    const dest = path.join(root, "screenshots-v06");
    fs.mkdirSync(dest, { recursive: true });
    await go("O01");
    await page.screenshot({
      path: path.join(dest, "O01-theme-published.png"),
      fullPage: true,
    });
    await page.reload();
    await go("M04");
    await page.getByRole("button", { name: "サンプル", exact: true }).click();
    await page.locator("[data-sample]").click();
    await page.screenshot({
      path: path.join(dest, "M04-sample.png"),
      fullPage: true,
    });
    await page
      .getByRole("button", { name: "ファイル読み込み", exact: true })
      .click();
    await page.locator('#M04 input[type="file"]').setInputFiles({
      name: "SOUL.md",
      mimeType: "text/markdown",
      buffer: Buffer.from("本と旅が好き。"),
    });
    await page.waitForFunction(
      () =>
        document.querySelector('#M04 [name="soul"]').value === "本と旅が好き。",
    );
    await page.screenshot({
      path: path.join(dest, "M04-file.png"),
      fullPage: true,
    });
    await page.locator(".individual-settings > summary").click();
    await page.locator('[data-llm-mode][value="custom"]').check();
    await page.locator('[data-budget-mode][value="custom"]').check();
    await page.screenshot({
      path: path.join(dest, "M04-custom.png"),
      fullPage: true,
    });
    await go("M00");
    await page.locator('#M00 [data-edit="リゼリア"]').click();
    assert.equal(
      await page.locator("[data-initial-memory]").isVisible(),
      false,
    );
    await page.screenshot({
      path: path.join(dest, "M04-edit.png"),
      fullPage: true,
    });
    await go("M06");
    for (const scenario of ["paid", "missing", "bound", "unknown", "timeout"]) {
      await page.locator("[data-scenario]").selectOption(scenario);
      await page.locator("[data-test-demo]").click();
      await page.screenshot({
        path: path.join(dest, `M06-${scenario}.png`),
        fullPage: true,
      });
    }
    await page.locator("[data-scenario]").selectOption("free");
    await page.locator("[data-test-demo]").click();
    for (const id of [
      "O01",
      "O02",
      "M00",
      "M01",
      "M02",
      "M03",
      "M04",
      "M05",
      "M06",
      "M07",
      "M08",
      "M09",
      "I01",
      "I02",
    ]) {
      await go(id);
      await page.screenshot({
        path: path.join(dest, `${id}.png`),
        fullPage: true,
      });
    }
    await go("O01");
    await mail.click();
    await page.locator("[data-theme-input]").fill("もし3人で旅行に行くなら？");
    await page.screenshot({ path: path.join(dest, "D01.png"), fullPage: true });
    await page.keyboard.press("Escape");
    await page.setViewportSize({ width: 390, height: 844 });
    await page.screenshot({
      path: path.join(dest, "O01-narrow.png"),
      fullPage: true,
    });
  }
  for (const width of [390, 640]) {
    await page.setViewportSize({ width, height: 900 });
    for (const id of ["O01", "M00", "M04", "M06", "M08", "I02"]) {
      await go(id);
      assert.equal(
        await page.evaluate(
          () => document.documentElement.scrollWidth <= window.innerWidth + 1,
        ),
        true,
        `${id} overflows ${width}`,
      );
    }
  }
  // A 640px CSS viewport models the available layout space at 200% on 1280px.
  await page.goto(pathToFileURL(path.join(root, "developer.html")).href);
  await page.locator('[data-dev-tab="LLM"]').click();
  assert.match(
    await page.locator("[data-dev-content]").innerText(),
    /revision/,
  );
  await page.locator("[data-dev-agent]").selectOption("luna");
  assert.match(await page.locator("[data-dev-content]").innerText(), /イヌリ/);
  if (process.argv.includes("--screenshots")) {
    await page.setViewportSize({ width: 1280, height: 900 });
    await page.screenshot({
      path: path.join(root, "screenshots-v06/DEV.png"),
      fullPage: true,
    });
  }
  assert.deepEqual(errors, []);
  await browser.close();
  console.log(
    "PASS: mock navigation, file/sample/default toggles, theme queue/publication, dialog focus, capability examples, DEV filters, narrow/200% layout; no network.",
  );
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
