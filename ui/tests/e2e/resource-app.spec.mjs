import { expect, test } from "@playwright/test";

const scenes = [
  "navigation",
  "observe",
  "dormant",
  "manage",
  "usage",
  "setup",
  "models",
  "reasoning",
  "recovery",
];

for (const width of [500, 1182]) {
  for (const scene of scenes) {
    test(`${scene} at ${width}px`, async ({ page, context, baseURL }) => {
      const externalRequests = [];
      await context.route("**/*", (route) => {
        const url = new URL(route.request().url());
        if (url.origin === baseURL) return route.continue();
        externalRequests.push(url.origin);
        return route.abort();
      });
      await page.setViewportSize({ width, height: 832 });
      await page.goto(`/ui/tests/fixtures/resource-ui.html?scene=${scene}`);

      const output = page.locator("#resource-ui-result");
      await expect(output).not.toBeEmpty({ timeout: 20_000 });
      const result = JSON.parse(await output.textContent());
      expect(result.scene).toBe(scene);
      expect(result.errors).toEqual([]);
      expect(result.passed).toBe(true);
      expect(externalRequests).toEqual([]);
    });
  }
}
