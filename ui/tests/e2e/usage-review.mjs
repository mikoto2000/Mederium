import { usageEnd, usageStart } from "../fixtures/usage-regression.mjs";

export async function setUsageDates(panel) {
  await panel.getByLabel("集計開始 UTC").fill(usageStart);
  await panel.getByLabel("集計終了 UTC").fill(usageEnd);
}

export function usageRow(panel, label) {
  return panel
    .getByRole("heading", { name: "受付順の明細" })
    .locator("+ ul > li > details")
    .filter({
      has: panel.page().locator("summary").filter({ hasText: label }),
    });
}

export function usageCommands(page) {
  return page.evaluate(() =>
    window.usageRegression.commands.filter(({ command }) =>
      ["query_usage_history", "export_usage_history"].includes(command),
    ),
  );
}
