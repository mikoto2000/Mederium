import { defineConfig } from "@playwright/test";

const baseURL = "http://127.0.0.1:4175";

export default defineConfig({
  testDir: "./ui/tests/e2e",
  outputDir: ".workflow-state/playwright-results",
  use: {
    baseURL,
    channel: process.env.MEDERIUM_PLAYWRIGHT_CHANNEL || undefined,
    screenshot: "off",
    serviceWorkers: "block",
    trace: "off",
    video: "off",
  },
  webServer: {
    command: "npm run dev -- --port 4175 --strictPort",
    url: `${baseURL}/ui/tests/fixtures/resource-ui.html`,
    reuseExistingServer: false,
  },
});
