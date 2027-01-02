import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { extname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";
import { build, normalizePath } from "vite";

// Run against an isolated git archive of the #389 candidate, not its worktree.
const snapshot = "c109a845f7b1fad8a6b5f55f26415427ec319c17";
assert.ok(process.argv[2], "Pass the isolated #389 archive directory");
const archive = resolve(process.argv[2]);
const worktree = fileURLToPath(new URL("../../../", import.meta.url));
assert.notEqual(archive, resolve(worktree));
const output = resolve(
  process.argv[3] ??
    join(
      worktree,
      "docs/verification/issue-418/evidence/short-observation-revised",
    ),
);
const dist = join(archive, "static-build");
const entry = "/ui/tests/fixtures/observation-density.html";
const source = normalizePath(join(archive, "ui/src/ResourceObserver.tsx"));
const defaultCollapsed =
  "const [participantsCollapsed, setParticipantsCollapsed] = useState(false);";

// Preset both display states during the initial render. Invoke no UI handler.
await build({
  root: archive,
  configFile: false,
  plugins: [
    {
      name: "static-observation-folded-state",
      enforce: "pre",
      transform(code, id) {
        if (id !== source) return;
        assert.equal(code.split(defaultCollapsed).length, 2);
        return code.replace(
          defaultCollapsed,
          'const [participantsCollapsed, setParticipantsCollapsed] = useState(() => new URLSearchParams(location.search).has("folded"));',
        );
      },
    },
  ],
  build: { outDir: dist, rolldownOptions: { input: join(archive, entry) } },
});

async function cssFor(directory, addDensity) {
  const src = join(directory, "ui", "src");
  let css = await readFile(join(src, "style.css"), "utf8");
  if (addDensity) {
    css = css.replace(
      '@import "./preparationLoading.css";',
      '@import "./observationLogDensity.css";\n@import "./preparationLoading.css";',
    );
  }
  for (const [rule, name] of css.matchAll(/^@import "\.\/(.+)";\r?$/gm)) {
    const folder =
      name === "observationLogDensity.css" ? join(archive, "ui", "src") : src;
    css = css.replace(rule, await readFile(join(folder, name), "utf8"));
  }
  return css;
}

const stylesheets = {
  branch389: await cssFor(archive, false),
  with418: await cssFor(worktree, true),
};
const origin = "https://fixture.invalid";
const mime = {
  ".html": "text/html",
  ".js": "text/javascript",
  ".css": "text/css",
};
const results = {};
await mkdir(output, { recursive: true });
const browser = await chromium.launch({
  channel: "msedge",
  args: [
    "--disable-background-networking",
    "--host-resolver-rules=MAP * ~NOTFOUND",
  ],
});
try {
  for (const [version, css] of Object.entries(stylesheets)) {
    const samples = (results[version] = []);
    for (const height of [499, 555]) {
      for (const folded of [false, true]) {
        for (const warning of [false, true]) {
          const page = await browser.newPage({
            viewport: { width: 500, height },
            deviceScaleFactor: 1,
            offline: true,
          });
          try {
            const unexpected = [];
            page.on("pageerror", (error) => unexpected.push(error.message));
            await page.route("**/*", async (route) => {
              const url = new URL(route.request().url());
              const type = extname(url.pathname);
              if (url.origin !== origin || !mime[type]) {
                unexpected.push(url.href);
                return route.abort();
              }
              return route.fulfill({
                contentType: mime[type],
                body:
                  type === ".css"
                    ? css
                    : await readFile(join(dist, url.pathname)),
                headers: {
                  "Content-Security-Policy":
                    "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'",
                },
              });
            });
            const query = new URLSearchParams({
              lifecycle: warning ? "Paused" : "Running",
            });
            if (warning) query.set("warning", "");
            if (folded) query.set("folded", "");
            await page.goto(origin + entry + "?" + query);
            await page
              .getByRole("log", { name: "場の出来事" })
              .locator("article")
              .last()
              .waitFor({ state: "attached" });
            await page.evaluate(
              () =>
                new Promise((done) =>
                  requestAnimationFrame(() => requestAnimationFrame(done)),
                ),
            );
            const measured = await page.evaluate(() => {
              const main = document.querySelector("main");
              const toolbar = document.querySelector(".observer-toolbar");
              const log = document.querySelector('[role="log"]');
              const settings = document.querySelector(
                ".observation-display-controls select",
              );
              const participants = document.querySelector(
                ".observer-participants",
              );
              const box = (element) => {
                const { x, y, width, height, bottom } =
                  element.getBoundingClientRect();
                return { x, y, width, height, bottom };
              };
              const inView = (element) => {
                const { x, y, width, height, bottom } = box(element);
                if (y < 0 || bottom > innerHeight || !width || !height)
                  return false;
                return [y + 2, y + height / 2, bottom - 2].every((sample) =>
                  element.contains(
                    document.elementFromPoint(x + width / 2, sample),
                  ),
                );
              };
              const logBottom = Math.min(
                box(log).bottom,
                box(toolbar).y,
                innerHeight,
              );
              const scrollStart = box(main).y - main.scrollTop;
              const scrollEnd = scrollStart + main.scrollHeight;
              const completeRows = [
                ...log.querySelectorAll("article.utterance"),
              ].filter((row) => {
                const { y, bottom } = box(row);
                return y >= box(log).y && bottom <= logBottom && inView(row);
              }).length;
              const labels = [
                ...document.querySelectorAll(
                  ".simulation button, .simulation [role=alert], .observer-preparation-note",
                ),
              ]
                .filter((item) => item.getClientRects().length)
                .map((item) => ({
                  text:
                    item.getAttribute("aria-label") || item.textContent.trim(),
                  inView: inView(item),
                  inScrollRange:
                    box(item).y >= scrollStart && box(item).bottom <= scrollEnd,
                  box: box(item),
                }))
                .filter(({ text }) => text);
              return {
                settings: box(settings),
                settingsInView: inView(settings),
                log: box(log),
                visibleLogHeight: Math.max(
                  0,
                  logBottom - Math.max(0, box(main).y, box(log).y),
                ),
                toolbar: box(toolbar),
                toolbarPosition: getComputedStyle(toolbar).position,
                scrollEnd,
                overlap: Math.max(
                  0,
                  box(log).bottom - Math.max(box(log).y, box(toolbar).y),
                ),
                completeRows,
                participantsHidden: participants.hidden,
                labels,
              };
            });
            assert.deepEqual(unexpected, []);
            assert.equal(measured.participantsHidden, folded);
            assert.equal(measured.toolbarPosition, "static");
            assert.equal(measured.overlap, 0);
            assert.ok(measured.settingsInView);
            assert.ok(measured.visibleLogHeight > 0);
            assert.ok(
              measured.labels.every(({ inScrollRange }) => inScrollRange),
            );
            const labels = measured.labels.map(({ text }) => text);
            assert.ok(labels.includes("停止"));
            assert.ok(labels.includes(warning ? "再開する" : "一時停止"));
            if (warning) {
              assert.ok(labels.includes("利用実績・復旧へ"));
              assert.ok(
                labels.some((label) => label.startsWith("停止した理由")),
              );
              assert.ok(
                labels.some((label) => label.startsWith("評価を中断しました")),
              );
            }
            samples.push({ width: 500, height, folded, warning, ...measured });
            if (folded && warning)
              await page.screenshot({
                path: join(
                  output,
                  `short-observation-${height}-${version}.png`,
                ),
              });
          } finally {
            await page.close();
          }
        }
      }
    }
  }
  const cssSha256 = Object.fromEntries(
    Object.entries(stylesheets).map(([name, css]) => [
      name,
      createHash("sha256").update(css).digest("hex"),
    ]),
  );
  await writeFile(
    join(output, "short-observation.json"),
    JSON.stringify(
      {
        snapshot,
        browser: browser.version(),
        cssSha256,
        ...results,
      },
      null,
      2,
    ) + "\n",
  );
  assert.deepEqual(
    results.branch389,
    results.with418,
    "#418 must preserve #389 dimensions and visible labels",
  );
} finally {
  await browser.close();
}
