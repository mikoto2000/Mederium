import { expect, test } from "@playwright/test";
import {
  numberedUsageWorlds,
  usageWorld,
} from "../fixtures/usage-regression.mjs";
import { setUsageDates, usageCommands, usageRow } from "./usage-review.mjs";

test("recorded usage and CSV selection exclude historical period adjustments", async ({
  page,
  context,
  baseURL,
}) => {
  const external = [];
  await context.route("**/*", (route) => {
    if (new URL(route.request().url()).origin === baseURL)
      return route.continue();
    external.push(route.request().url());
    return route.abort();
  });
  await page.setViewportSize({ width: 320, height: 740 });
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=usage-history&usageCase=legacy-adjustments",
  );
  await page.getByRole("button", { name: "利用量", exact: true }).click();
  const panel = page.getByRole("region", { name: "利用量を振り返る" });
  const before = await page.evaluate(
    () => window.usageRegression.legacyAdjustments,
  );
  expect(before).toEqual([
    { id: "previous-adjustment", difference: "-200", cancelled: true },
    { id: "active-adjustment", difference: "+200", cancelled: false },
  ]);
  await expect(
    panel.getByText(/過去の調整値は、実測の利用量とは区別して保存/),
  ).toBeVisible();
  await expect(
    panel.getByText(/APIの料金と請求明細は接続先で確認/),
  ).toBeVisible();
  await setUsageDates(panel);
  const search = panel.getByRole("button", { name: "記録を検索" });
  const csv = panel.getByRole("button", { name: "全件をCSVに保存" });
  for (const [kind, label, value, detail] of [
    ["Observation", "通常観察の合成モデル", "1,000", "1000"],
    ["Companion", "観察仲間の合成モデル", "40", "40"],
  ]) {
    await panel.getByLabel("用途", { exact: true }).selectOption(kind);
    await search.click();
    await expect(panel.getByText(/記録 1 件/)).toBeVisible();
    await expect(panel.locator(".reported-usage-total")).toHaveText(
      value + " トークン",
    );
    await expect(panel.getByRole("slider")).toHaveAttribute(
      "aria-valuetext",
      new RegExp(
        "判明分 " +
          value +
          " トークン · 報告・明細確認分 " +
          value +
          " トークン",
      ),
    );
    await expect(usageRow(panel, label).locator("summary")).toContainText(
      value + " トークン",
    );
    await csv.click();
    await expect(panel.getByText("CSVの保存を取り消しました。")).toBeVisible();
    expect(
      await page.evaluate(() => window.usageRegression.exports.at(-1)),
    ).toEqual([{ id: label, total: detail }]);
  }

  const [observation, observationCsv, companion, companionCsv] =
    await usageCommands(page);
  expect([
    observation.command,
    observationCsv.command,
    companion.command,
    companionCsv.command,
  ]).toEqual([
    "query_usage_history",
    "export_usage_history",
    "query_usage_history",
    "export_usage_history",
  ]);
  expect(observation.args.filter).toMatchObject({
    worldId: usageWorld,
    kind: "Observation",
  });
  expect(companion.args.filter).toMatchObject({
    worldId: usageWorld,
    kind: "Companion",
  });
  expect(observationCsv.args).toEqual(observation.args.filter);
  expect(companionCsv.args).toEqual(companion.args.filter);
  expect(
    await page.evaluate(() => window.usageRegression.legacyAdjustments),
  ).toEqual(before);
  expect(
    await page.evaluate(() =>
      window.usageRegression.commands.every(({ command }) =>
        [
          "snapshot",
          "garden_detail",
          "query_usage_history",
          "export_usage_history",
        ].includes(command),
      ),
    ),
  ).toBe(true);
  expect(external).toEqual([]);
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth),
  ).toBeLessThanOrEqual(322);
});

test("recorded usage distinguishes duplicate world names from a real numbered name", async ({
  page,
}) => {
  await page.goto(
    "/ui/tests/fixtures/resource-ui.html?scene=usage-history&usageCase=worlds",
  );
  await page.getByRole("button", { name: "利用量", exact: true }).click();
  const panel = page.getByRole("region", { name: "利用量を振り返る" });
  const world = panel.getByLabel("利用記録を探す世界");
  const search = panel.getByRole("button", { name: "記録を検索" });
  await expect(world.getByRole("option")).toHaveText([
    "庭の世界（2）",
    "庭の世界（3）",
    "庭の世界（1）",
    "世界に所属しない確認（接続確認）",
  ]);
  await setUsageDates(panel);
  const kinds = ["Observation", "Companion", "Observation"];
  for (const [index, { id }] of numberedUsageWorlds.entries()) {
    await world.selectOption(id);
    await panel.getByLabel("用途", { exact: true }).selectOption(kinds[index]);
    expect(await usageCommands(page)).toHaveLength(index);
    await search.click();
    await expect(panel.getByText(/記録 1 件/)).toBeVisible();
    await expect(panel.locator(".reported-usage-total")).toHaveText(
      String(10 + index) + " トークン",
    );
    await expect(
      usageRow(panel, "世界 " + (index + 1) + " の合成モデル").locator(
        "summary",
      ),
    ).toBeVisible();
  }
  expect(
    (await usageCommands(page)).map(({ command, args }) => [
      command,
      args.filter.worldId,
      args.filter.kind,
      args.after,
    ]),
  ).toEqual(
    numberedUsageWorlds.map(({ id }, index) => [
      "query_usage_history",
      id,
      kinds[index],
      null,
    ]),
  );
});
