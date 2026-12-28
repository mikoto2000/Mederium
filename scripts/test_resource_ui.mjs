import { createServer } from "vite";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { access, mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const output = path.join(root, ".workflow-state");
const candidates = [
  process.env.MEDERIUM_LAYOUT_BROWSER,
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  "C:/Program Files (x86)/Google/Chrome/Application/chrome.exe",
  "/usr/bin/google-chrome",
  "/usr/bin/chromium",
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
].filter(Boolean);
let browser;
for (const candidate of candidates) {
  try {
    await access(candidate);
    browser = candidate;
    break;
  } catch {}
}
if (!browser)
  throw new Error(
    "Set MEDERIUM_LAYOUT_BROWSER to an installed Chromium browser for the layout regression.",
  );
await mkdir(output, { recursive: true });
const server = await createServer({
  configFile: false,
  root,
  logLevel: "silent",
  server: {
    host: "127.0.0.1",
    port: 0,
    watch: { ignored: ["**/.workflow-state/**"] },
  },
  optimizeDeps: { entries: ["ui/tests/fixtures/resource-ui.html"] },
});
const run = promisify(execFile);
try {
  await server.listen();
  // Prepare the real component modules before starting the browser's finite
  // virtual-time test window, including after npm ci clears Vite's cache.
  await server.warmupRequest("/ui/src/ResourceApp.tsx");
  await server.warmupRequest("/ui/src/platform/resourceTauri.ts");
  await server.warmupRequest("/ui/src/AgentAvatar.tsx");
  await server.waitForRequestsIdle();
  const port = server.httpServer.address().port;
  for (const [width, height, scene] of [
    [390, 760, "navigation"],
    [1182, 832, "navigation"],
    [1182, 832, "observation-search"],
    [500, 650, "observation-search"],
    [1182, 832, "observation-bookmarks"],
    [500, 650, "observation-bookmarks"],
    [1182, 832, "multi-scope"],
    [500, 650, "multi-scope"],
    [1182, 832, "observe"],
    [500, 650, "observe"],
    [1182, 832, "dormant"],
    [500, 650, "dormant"],
    [1182, 832, "manage"],
    [500, 650, "manage"],
    [1182, 832, "usage"],
    [500, 650, "usage"],
    [1182, 832, "setup"],
    [500, 650, "setup"],
    [1182, 832, "models"],
    [500, 650, "models"],
    [1182, 1000, "reasoning"],
    [500, 650, "reasoning"],
    [1182, 832, "recovery"],
    [500, 650, "recovery"],
  ]) {
    const suffix = `${width}-${scene}`;
    const profile = await mkdtemp(path.join(output, "resource-ui-browser-"));
    try {
      const { stdout, stderr } = await run(
        browser,
        [
          "--headless=new",
          "--disable-gpu",
          "--disable-background-networking",
          "--disable-default-apps",
          "--disable-extensions",
          "--disable-sync",
          "--no-first-run",
          "--no-default-browser-check",
          `--user-data-dir=${profile}`,
          `--window-size=${width},${height}`,
          "--virtual-time-budget=10000",
          ...(process.argv.includes("--capture")
            ? [`--screenshot=${path.join(output, `resource-ui-${suffix}.png`)}`]
            : []),
          "--dump-dom",
          width < 500
            ? `http://127.0.0.1:${port}/ui/tests/fixtures/resource-ui-narrow.html`
            : `http://127.0.0.1:${port}/ui/tests/fixtures/resource-ui.html?scene=${scene}`,
        ],
        { windowsHide: true, timeout: 45000, maxBuffer: 2 * 1024 * 1024 },
      );
      await writeFile(
        path.join(output, `resource-ui-dom-${suffix}.html`),
        stdout,
      );
      await writeFile(
        path.join(output, `resource-ui-browser-${suffix}.log`),
        stderr,
      );
      const value = stdout.match(
        /<pre id="resource-ui-result"[^>]*>([^<]+)<\/pre>/,
      )?.[1];
      if (!value)
        throw new Error("The browser did not return a layout result.");
      const result = JSON.parse(
        value.replaceAll("&quot;", '"').replaceAll("&amp;", "&"),
      );
      console.log(JSON.stringify({ window: [width, height], ...result }));
      if (!result.passed)
        throw new Error("Resource UI interaction regression failed.");
    } finally {
      // Delete only the fresh isolated browser profile created inside this workspace.
      if (
        path.dirname(path.resolve(profile)) !== output ||
        !path.basename(profile).startsWith("resource-ui-browser-")
      )
        throw new Error("Unexpected browser profile path");
      await rm(profile, { recursive: true, maxRetries: 5, retryDelay: 200 });
    }
  }
} finally {
  await server.close();
}
