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
  optimizeDeps: { entries: ["ui/tests/fixtures/model-confirmation.html"] },
});
const run = promisify(execFile);
try {
  await server.listen();
  // Prepare the real component modules before starting the browser's finite
  // virtual-time test window, including after npm ci clears Vite's cache.
  await server.warmupRequest("/ui/src/ModelContractPanel.tsx");
  await server.warmupRequest("/ui/src/ActionDialog.tsx");
  await server.waitForRequestsIdle();
  const port = server.httpServer.address().port;
  for (const [width, height, scene] of [
    [1182, 832, "capabilities"],
    [1182, 832, "pricing"],
    [800, 600, "error"],
  ]) {
    const suffix = `${width}-${scene}`;
    const profile = await mkdtemp(path.join(output, "confirmation-browser-"));
    try {
      const { stdout, stderr } = await run(
        browser,
        [
          "--headless=new",
          "--disable-gpu",
          "--disable-background-networking",
          "--no-first-run",
          "--no-default-browser-check",
          `--user-data-dir=${profile}`,
          `--window-size=${width},${height}`,
          "--virtual-time-budget=5000",
          ...(process.argv.includes("--capture")
            ? [
                `--screenshot=${path.join(output, `confirmation-${suffix}.png`)}`,
              ]
            : []),
          "--dump-dom",
          `http://127.0.0.1:${port}/ui/tests/fixtures/model-confirmation.html?scene=${scene}`,
        ],
        { windowsHide: true, timeout: 45000, maxBuffer: 2 * 1024 * 1024 },
      );
      await writeFile(
        path.join(output, `confirmation-dom-${suffix}.html`),
        stdout,
      );
      await writeFile(
        path.join(output, `confirmation-browser-${suffix}.log`),
        stderr,
      );
      const value = stdout.match(
        /<pre id="confirmation-result"[^>]*>([^<]+)<\/pre>/,
      )?.[1];
      if (!value)
        throw new Error("The browser did not return a layout result.");
      const result = JSON.parse(
        value.replaceAll("&quot;", '"').replaceAll("&amp;", "&"),
      );
      console.log(JSON.stringify({ window: [width, height], ...result }));
      if (!result.passed)
        throw new Error("Model confirmation regression failed.");
    } finally {
      // Delete only the fresh isolated browser profile created inside this workspace.
      if (
        path.dirname(path.resolve(profile)) !== output ||
        !path.basename(profile).startsWith("confirmation-browser-")
      )
        throw new Error("Unexpected browser profile path");
      await rm(profile, { recursive: true, maxRetries: 5, retryDelay: 200 });
    }
  }
} finally {
  await server.close();
}
