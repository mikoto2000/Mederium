import { expect } from "@playwright/test";

export async function runPreparationJourney(page, fixtureOrigin) {
  await page.setViewportSize({ width: 520, height: 800 });
  await page.goto(
    `${fixtureOrigin}/ui/tests/fixtures/resource-ui.html?scene=onboarding-models&journey`,
  );
  const button = (area, name) =>
    area.getByRole("button", { name, exact: true });
  const guide = page.getByRole("region", { name: "観察をはじめる準備" });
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
  await button(page, "観察をはじめる準備").click();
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
  await button(guide, "場に招く").click();
  expect((await calls()).at(-1)).toBe("assess_memory_traits");
  await button(modal(), "招待する").click();
  await button(guide, "観察画面へ").click();
  expect(await calls()).toEqual([
    "review_connection_probe",
    "approve_connection_probe",
    "execute_connection_probe",
    "assess_stamina",
    "assess_memory_traits",
    "apply_change",
  ]);
  await button(page, "観察を始める").click();
  await expect(button(page, "一時停止")).toBeVisible();
  await button(page, "停止").click();
  await button(modal(), "停止を確定する").click();
  await expect(button(page, "観察を始める")).toBeEnabled();
  expect((await calls()).slice(-2)).toEqual([
    "simulation_control:Start",
    "simulation_control:Stop",
  ]);
}
