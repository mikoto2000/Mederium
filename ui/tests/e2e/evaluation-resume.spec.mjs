import { expect, test } from "@playwright/test";

test.beforeEach(async ({ page, context, baseURL }) => {
  await context.route("**/*", (route) =>
    new URL(route.request().url()).origin === baseURL
      ? route.continue()
      : route.abort(),
  );
  await page.goto("/ui/tests/fixtures/evaluation-resume.html");
});

const calls = (page) => page.evaluate(() => window.resumeCalls);
const preview = (page, id) =>
  page.getByRole("button", { name: `再開条件を確認 ${id}` }).click();

test("history, paging, preview, and cancel never submit a resume", async ({
  page,
}) => {
  await expect(page.getByRole("heading", { name: "評価履歴" })).toBeVisible();
  expect(await calls(page)).toEqual([]);
  await page.getByRole("button", { name: "次のページ" }).click();
  await expect(page.getByText("single-done", { exact: true })).toBeVisible();
  await expect(page.getByText(/完了（結果第3世代）/)).toBeVisible();
  await page.getByRole("button", { name: "前のページ" }).click();
  await preview(page, "comparison-1");
  await expect(page.getByText("trial-b1", { exact: true })).toBeVisible();
  await expect(page.getByText("B1", { exact: true })).toBeVisible();
  await expect(
    page.getByText("2 正常ターン・残り 2", { exact: true }),
  ).toBeVisible();
  await expect(page.getByText("合成ローカル接続")).toBeVisible();
  await expect(page.getByText("2026-12-25T05:30:00Z")).toBeVisible();
  await page.getByRole("checkbox", { name: /非課金/ }).check();
  await page.getByRole("button", { name: "確認を取り消す" }).click();
  await preview(page, "comparison-1");
  await expect(
    page.getByRole("checkbox", { name: /非課金/ }),
  ).not.toBeChecked();
  expect(await calls(page)).toEqual([
    ["page", "next"],
    ["page", "previous"],
    ["preview", "comparison-1"],
    ["cancel"],
    ["preview", "comparison-1"],
  ]);
});

test("resume submits the selected reference and that preview's explicit confirmation", async ({
  page,
}) => {
  await preview(page, "comparison-1");
  const start = page.getByRole("button", { name: "この試行を再開" });
  await expect(start).toBeDisabled();
  await page.getByRole("checkbox", { name: /非課金/ }).check();
  await start.click();
  expect(await calls(page)).toEqual([
    ["preview", "comparison-1"],
    [
      "action",
      {
        kind: "resume",
        reference: { kind: "comparison", id: "comparison-1" },
        confirmationId: "review-b1",
        confirmedUnmetered: true,
      },
    ],
  ]);
});

test("blocking reasons stay visible and publication has a separate explicit action", async ({
  page,
}) => {
  await preview(page, "single-unknown");
  await expect(
    page.getByText("接続先から使用量が報告されていません。"),
  ).toBeVisible();
  await expect(
    page.getByRole("button", { name: "この試行を再開" }),
  ).toHaveCount(0);
  await page.getByRole("button", { name: "次のページ" }).click();
  await preview(page, "single-done");
  await expect(page.getByText("この試行は完了しています。")).toBeVisible();
  await expect(
    page.getByRole("button", { name: "この試行を再開" }),
  ).toHaveCount(0);
  await preview(page, "single-shortfall");
  await expect(
    page.getByText("続行に必要な枠が不足しています。"),
  ).toBeVisible();
  await expect(
    page.getByRole("button", { name: "この試行を再開" }),
  ).toHaveCount(0);
  await preview(page, "single-publish");
  await expect(
    page.getByRole("button", { name: "この試行を再開" }),
  ).toHaveCount(0);
  await expect(page.getByRole("checkbox", { name: /非課金/ })).toHaveCount(0);
  await page.getByRole("button", { name: "保存結果を確定" }).click();
  expect((await calls(page)).filter(([name]) => name === "action")).toEqual([
    [
      "action",
      {
        kind: "publish",
        reference: { kind: "single", id: "single-publish" },
        confirmationId: "review-publication",
      },
    ],
  ]);
});
