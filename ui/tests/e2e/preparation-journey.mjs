import { expect } from "@playwright/test";

export async function runPreparationJourney(page, fixtureOrigin) {
  await page.setViewportSize({ width: 520, height: 800 });
  await page.goto(
    `${fixtureOrigin}/ui/tests/fixtures/resource-ui.html?scene=onboarding-models&journey`,
  );
  const button = (area, name) =>
    area.getByRole("button", { name, exact: true });
  const guide = page.getByRole("region", { name: "観察をはじめる準備" });
  const entry = button(page, "観察をはじめる準備");
  const expectEntryOnBothTabs = async () => {
    for (const tab of ["箱庭", "観察"]) {
      await button(page, tab).click();
      await expect(entry).toBeVisible();
    }
  };
  const modal = () => page.getByRole("dialog").filter({ visible: true });
  const calls = () =>
    page.evaluate(() =>
      window.onboardingCalls.map(({ command, args }) =>
        command === "simulation_control"
          ? `${command}:${args.action}`
          : command,
      ),
    );

  await expect(button(page, "観察を始める")).toBeDisabled();
  for (const tab of ["箱庭", "観察"]) {
    await button(page, tab).click();
    await entry.click();
    await expect(guide.getByRole("heading", { level: 2 })).toBeFocused();
    await expect(button(guide, "モデルの応答確認へ")).toBeVisible();
  }
  expect(await calls()).toEqual([]);
  await button(guide, "モデルの応答確認へ").click();
  await modal().getByLabel("今回だけ許可するトークン上限").fill("4096");
  await button(modal(), "今回の内容と上限を確認").click();
  await button(modal(), "状態を読み込み直す").click();
  expect(await calls()).toEqual(["review_connection_probe"]);
  await button(modal(), "表示した上限で承認して実行").click();

  await button(guide, "持続力を評価").click();
  expect(await calls()).toEqual([
    "review_connection_probe",
    "approve_connection_probe",
    "execute_connection_probe",
  ]);
  await button(modal(), "1回だけ評価する").click();
  await button(guide, "記憶特性を評価").click();
  expect((await calls()).at(-1)).toBe("assess_stamina");
  await button(modal(), "送信先を確認して評価する").click();
  await button(guide, "場に配置する").click();
  expect((await calls()).at(-1)).toBe("assess_memory_traits");
  const placement = page.getByRole("dialog", { name: "アリスの所属・配置" });
  await button(placement, "庭").click();
  await button(placement, "変更を確定").click();
  await expect(placement).toBeHidden();
  await expect(guide).toContainText("開始前の条件が揃いました");
  await expectEntryOnBothTabs();
  await expect(button(page, "観察を始める")).toBeEnabled();
  await entry.click();
  await button(guide, "観察画面へ").click();
  await expectEntryOnBothTabs();
  expect(await calls()).toEqual([
    "review_connection_probe",
    "approve_connection_probe",
    "execute_connection_probe",
    "assess_stamina",
    "assess_memory_traits",
    "change_resident_membership",
  ]);
  await button(page, "観察を始める").click();
  await expect(button(page, "一時停止")).toBeVisible();
  await expectEntryOnBothTabs();
  await button(page, "一時停止").click();
  await button(page, "再開する").click();
  await expect(button(page, "一時停止")).toBeVisible();
  await button(page, "停止").click();
  await button(modal(), "停止を確定する").click();
  await expect(button(page, "観察を始める")).toBeEnabled();
  expect((await calls()).slice(-4)).toEqual([
    "simulation_control:Start",
    "simulation_control:Pause",
    "simulation_control:Start",
    "simulation_control:Stop",
  ]);
  const beforeRemount = await calls();
  await page.evaluate(() => window.remountPreparationJourney());
  await expect(button(page, "観察を始める")).toBeEnabled();
  await expectEntryOnBothTabs();
  expect(await calls()).toEqual(beforeRemount);

  await button(page, "住人").click();
  await button(page, "所属・配置を変更").click();
  const removal = page.getByRole("dialog", { name: "アリスの所属・配置" });
  await button(removal, "庭の世界").click();
  await button(removal, "変更を確定").click();
  await expect(removal).toBeHidden();
  await expectEntryOnBothTabs();
  await expect(button(page, "観察を始める")).toBeDisabled();
  expect(await calls()).toEqual([
    ...beforeRemount,
    "change_resident_membership",
  ]);
}
