import { createServer } from "vite";
import { execFile } from "node:child_process";
import { parseArgs, promisify } from "node:util";
import { access, mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
  layoutResult,
  localLayoutPath,
  rejectLayoutConnect,
} from "./resource_ui_diagnostics.mjs";
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const output = path.join(root, ".workflow-state");
const cases = [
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
];
const { values } = parseArgs({
  options: {
    capture: { type: "boolean" },
    scene: { type: "string" },
    width: { type: "string" },
  },
});
const focused = values.scene !== undefined || values.width !== undefined;
const selectedCases = focused
  ? cases.filter(
      ([width, , scene]) =>
        values.width === String(width) && values.scene === scene,
    )
  : cases;
if (focused && selectedCases.length !== 1) {
  throw new Error("Select one existing layout case with --scene and --width.");
}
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
let origin;
let active;
const recordIssue = (issue) => active?.issues.push(issue);
const isolation = {
  name: "resource-ui-loopback-only",
  configureServer(vite) {
    vite.middlewares.use((request, response, next) => {
      const requestPath = localLayoutPath(request.url, origin);
      if (!requestPath || request.headers.host !== new URL(origin).host) {
        if (active) active.denied++;
        response.writeHead(403).end();
        return;
      }
      request.url = requestPath;
      if (requestPath === active?.document) {
        response.once("close", () => {
          if (!response.writableFinished)
            recordIssue({ phase: "fixture-document", code: "response-closed" });
        });
      }
      next();
    });
  },
};
const server = await createServer({
  configFile: false,
  root,
  logLevel: "silent",
  server: {
    host: "127.0.0.1",
    port: 0,
    ...(focused ? { hmr: false } : {}),
    watch: { ignored: ["**/.workflow-state/**"] },
  },
  optimizeDeps: { entries: ["ui/tests/fixtures/resource-ui.html"] },
  plugins: focused ? [isolation] : [],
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
  origin = `http://127.0.0.1:${port}`;
  if (focused) {
    server.httpServer.on("connect", (_request, socket) => {
      if (active) active.denied++;
      rejectLayoutConnect(socket, recordIssue);
    });
  }
  for (const [width, height, scene] of selectedCases) {
    const suffix = `${width}-${scene}`;
    const profile = await mkdtemp(path.join(output, "resource-ui-browser-"));
    const document =
      width < 500
        ? "/ui/tests/fixtures/resource-ui-narrow.html"
        : "/ui/tests/fixtures/resource-ui.html?scene=" + scene;
    active = { document, denied: 0, issues: [] };
    const started = performance.now();
    try {
      const { stdout, stderr, error } = await run(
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
          ...(focused
            ? [
                `--proxy-server=${origin}`,
                "--proxy-bypass-list=<-loopback>",
                "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1",
              ]
            : []),
          ...(values.capture
            ? [`--screenshot=${path.join(output, `resource-ui-${suffix}.png`)}`]
            : []),
          "--dump-dom",
          origin + document,
        ],
        {
          windowsHide: true,
          timeout: focused ? 44000 : 45000,
          maxBuffer: 2 * 1024 * 1024,
        },
      ).catch((error) => ({
        stdout: error.stdout ?? "",
        stderr: error.stderr ?? "",
        error,
      }));
      const elapsedMs = Math.round(performance.now() - started);
      await writeFile(
        path.join(output, `resource-ui-dom-${suffix}.html`),
        stdout,
      );
      await writeFile(
        path.join(output, `resource-ui-browser-${suffix}.log`),
        stderr,
      );
      const result = layoutResult(scene, stdout, error, active.issues);
      const evidence = {
        window: [width, height],
        elapsedMs,
        ...result,
        ...(focused
          ? {
              deniedProxyRequests: active.denied,
              connectionIssues: active.issues,
            }
          : {}),
      };
      await writeFile(
        path.join(output, `resource-ui-result-${suffix}.json`),
        JSON.stringify(evidence, null, 2) + "\n",
      );
      console.log(JSON.stringify(evidence));
      if (!result.passed)
        throw new Error("Resource UI interaction regression failed.");
    } finally {
      active = undefined;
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
