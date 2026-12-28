import { expect, test } from "@playwright/test";

test("resident portrait paste previews, preserves existing images and saves once", async ({
  page,
  context,
  baseURL,
}) => {
  await context.route("**/*", (route) =>
    new URL(route.request().url()).origin === baseURL
      ? route.continue()
      : route.abort(),
  );
  await page.goto("/ui/tests/fixtures/resource-ui.html?scene=avatar-paste");
  const output = page.locator("#resource-ui-result");
  await expect(output).not.toBeEmpty({ timeout: 20_000 });
  expect(JSON.parse(await output.textContent())).toMatchObject({
    scene: "avatar-paste",
    errors: [],
    passed: true,
  });
});
