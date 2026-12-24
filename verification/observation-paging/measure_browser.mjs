import assert from "node:assert/strict";
import { writeFile } from "node:fs/promises";
import { resolve } from "node:path";
import { chromium } from "playwright";
import { createServer } from "vite";

const [baseline, output] = process.argv.slice(2);
if (!baseline || !output)
  throw new Error(
    "Pass the baseline checkout with the shared fixture and the JSON output path.",
  );

const fixture = "/ui/tests/fixtures/resource-ui.html";
const repetitions = 5;
const modes = [
  { name: "baseline", root: resolve(baseline), size: 1000 },
  { name: "candidate-100", root: process.cwd(), size: 100 },
  { name: "candidate-50", root: process.cwd(), size: 50 },
];
const layouts = [
  { width: 1182, height: 832 },
  { width: 500, height: 832 },
  { width: 500, height: 555 },
];

async function serve(root) {
  const server = await createServer({
    root,
    configFile: false,
    logLevel: "error",
    server: {
      host: "127.0.0.1",
      port: 0,
      hmr: false,
      watch: null,
      fs: { allow: [process.cwd(), root] },
    },
    optimizeDeps: { entries: [fixture.slice(1)] },
  });
  await server.listen();
  return server;
}

async function metrics(page) {
  return page.getByRole("log", { name: "場の出来事" }).evaluate((log) => {
    const entries = [...log.querySelectorAll("article")];
    const first = entries[0]?.dataset.sequence;
    const last = entries.at(-1)?.dataset.lastSequence;
    const box = log.getBoundingClientRect();
    return {
      ...window.observationFixture.measure(),
      visibleEvents:
        first && last ? Number((BigInt(last) - BigInt(first)) / 3n) + 1 : null,
      rows: entries.length,
      scrollHeight: log.scrollHeight,
      clientHeight: log.clientHeight,
      distanceToBottom: log.scrollHeight - log.clientHeight - log.scrollTop,
      scrollWidth: log.scrollWidth,
      clientWidth: log.clientWidth,
      fitsViewport:
        box.bottom <= innerHeight + 1 &&
        box.left >= 0 &&
        box.right <= innerWidth + 1,
    };
  });
}

async function probe(browser, origin, mode, viewport, history) {
  const context = await browser.newContext({
    viewport,
    serviceWorkers: "block",
  });
  try {
    await context.route("**/*", (route) =>
      new URL(route.request().url()).origin === origin
        ? route.continue()
        : route.abort(),
    );
    const page = await context.newPage();
    const log = page.getByRole("log", { name: "場の出来事" });
    const tab = (name) =>
      page.getByRole("navigation").getByRole("button", { name, exact: true });
    const started = performance.now();
    await page.goto(
      `${origin}${fixture}?scene=observation-paging&history=${history}&limit=${mode.size}`,
    );
    await log
      .locator("article")
      .last()
      .filter({ hasText: `記録 ${history} ·` })
      .waitFor();
    const initialMs = performance.now() - started;
    const initial = await metrics(page);
    assert(initial.fitsViewport && initial.clientHeight >= 30);
    assert(initial.scrollWidth <= initial.clientWidth + 1);
    assert(initial.distanceToBottom < 2 && initial.latestEvents === mode.size);
    assert(await page.getByText("ひと休み", { exact: true }).isVisible());
    assert(
      await page.getByRole("button", { name: "世界の予算設定" }).isVisible(),
    );
    const updateMs = [];
    for (let i = 1; i <= 3; i++) {
      const startUpdate = performance.now();
      await page.evaluate(() => {
        window.observationFixture.append(3);
        window.observationFixture.refresh();
      });
      await log
        .locator("article")
        .last()
        .filter({ hasText: `記録 ${history + 3 * i} ·` })
        .waitFor();
      updateMs.push(performance.now() - startUpdate);
    }
    const updated = await metrics(page);
    assert(updated.distanceToBottom < 2 && updated.latestEvents === mode.size);

    const earlierMs = [];
    const windows = [];
    await log.evaluate((el) => {
      el.scrollTop = 0;
    });
    if (mode.name !== "baseline") {
      const earlier = log.getByRole("button", { name: "以前の会話を表示" });
      for (let i = 0; i < 4; i++) {
        await log.evaluate((el) => {
          el.scrollTop = 0;
        });
        const before = await log
          .locator("article")
          .first()
          .getAttribute("data-sequence");
        const startPage = performance.now();
        await earlier.click();
        await page.waitForFunction(
          (before) =>
            document.querySelector(".timeline article").dataset.sequence !==
            before,
          before,
        );
        earlierMs.push(performance.now() - startPage);
        const window = await metrics(page);
        assert(
          window.latestEvents === mode.size && window.visibleEvents <= 150,
        );
        windows.push(window);
      }
    }
    const startTab = performance.now();
    await tab("住人").click();
    await tab("観察").click();
    await log.waitFor();
    const returned = await metrics(page);
    const tabMs = performance.now() - startTab;
    assert.deepEqual(
      returned,
      windows.at(-1) ?? {
        ...updated,
        distanceToBottom: updated.scrollHeight - updated.clientHeight,
      },
    );
    assert.deepEqual(
      await page.evaluate(() => window.observationFixture.writes()),
      [],
    );
    return {
      initial,
      initialMs,
      updated,
      updateMs,
      windows,
      earlierMs,
      returned,
      tabMs,
    };
  } finally {
    await context.close();
  }
}

const browser = await chromium.launch({
  channel: "chrome",
  args: ["--disable-background-networking"],
});
const servers = new Map();
try {
  for (const { root } of modes) {
    if (!servers.has(root)) servers.set(root, await serve(root));
  }
  const results = [];
  for (const viewport of layouts) {
    for (const history of [2042, 20042]) {
      for (const mode of modes) {
        const port = servers.get(mode.root).httpServer.address().port;
        const origin = `http://127.0.0.1:${port}`;
        const samples = [];
        for (let i = 0; i <= repetitions; i++) {
          const sample = await probe(browser, origin, mode, viewport, history);
          if (i !== 0) samples.push(sample);
        }
        results.push({ mode: mode.name, viewport, history, samples });
        await writeFile(
          output,
          JSON.stringify(
            { chromium: browser.version(), repetitions, results },
            null,
            2,
          ),
        );
        console.log(mode.name, viewport.width, viewport.height, history);
      }
    }
  }
} finally {
  await browser.close();
  await Promise.all([...servers.values()].map((server) => server.close()));
}
