import {
  modelContractMessages,
  modelContractIssueCodes,
  modelInformationIssueCodes,
} from "./modelContractMessages.js";
import type { PlaySetupIssue } from "./application.js";
export type SetupTarget = PlaySetupIssue["target"];
const messages: Record<string, string> = {
  ...modelContractMessages,
  ClockReview: "予算の期間更新を確認してください。",
  AccountingReviewRequired: "未確定の利用を利用明細で確認してください。",
  MoneyProtectionUnavailable:
    "金額上限を保証する料金情報が不足しています。接続先で料金を設定するか、API利用料金の設定で上限なしの利用を確認してください。",
  MoneyPolicyMissing:
    "API利用料金の上限を設定するか、上限なしで利用するかを確認してください。",
  MoneyConsentMissing:
    "このモデルの現在の接続・料金条件で、上限なしの利用を確認してください。",
  LegacyActivityBudget:
    "旧金額方式の活動予算です。新しい方式と容量を設定してください。",
  ActivityMethodUnavailable:
    "このモデルで利用できる活動予算方式を接続テストで確認してください。",
  GlobalBudgetMissing: "全体予算が未設定です。全体予算を設定してください。",
  ActivityBudgetMissing: "活動予算が未設定です。活動予算を設定してください。",
  AppDailyBudgetUnavailable:
    "アプリの日次上限が、会話に必要な利用量・条件を満たしていません。",
  AppMonthlyBudgetUnavailable:
    "アプリの月次上限が、会話に必要な利用量・条件を満たしていません。",
  WorldDailyBudgetUnavailable:
    "世界の日次上限が、会話に必要な利用量・条件を満たしていません。",
  WorldMonthlyBudgetUnavailable:
    "世界の月次上限が、会話に必要な利用量・条件を満たしていません。",
  CountBudgetUnavailable:
    "入力の長さを確認するための接続確認予算が不足しています。",
  WorldMissing: "世界を用意してください。",
  PlaceMissing: "場所を用意してください。",
  ResidentsMissing: "住人を場へ招いてください。登録だけでは参加になりません。",
  ModelMissing: "利用するモデルを住人に選んでください。",
  ConnectionMissing: "モデルの接続先を登録してください。",
  CredentialMissing: "接続先のAPIキーを登録してください。",
  ConnectionRecoveryRequired:
    "接続先または応答の問題で停止しています。接続先のURL（ポート番号を含む）とサーバーの起動状態を確認し、接続確認で復旧してください。未確定の利用は保留しています。",
  RouteMissing: "接続先への送信を確認・承認してください。",
  ModelInputCapacityUnavailable:
    "最大出力が大きすぎて、会話の入力が入りません。モデル設定で最大出力を推奨値に変更してください。",
  ModelConditionsMissing: "モデルの料金・能力を設定してください。",
  BudgetUnavailable: "活動予算が、会話に必要な利用量・条件を満たしていません。",
  BudgetNeedsSetup: "活動予算とAPI利用料金の設定を確認してください。",
};
const actions: Record<SetupTarget, string> = {
  world: "世界と場所を用意",
  residents: "住人を設定",
  connections: "接続・モデルを設定",
  budget: "予算を設定",
};
export function setupMessage(issue: PlaySetupIssue) {
  return `${issue.agentName ? `${issue.agentName}：` : ""}${messages[issue.code] ?? "設定を確認してください。"}`;
}
export function PlaySetupPanel({
  issues,
  enabled,
  onNavigate,
}: {
  issues: PlaySetupIssue[];
  enabled: boolean;
  onNavigate: (target: SetupTarget, issue?: PlaySetupIssue) => void;
}) {
  if (enabled && issues.length === 0) return null;
  const groups = new Map<string, { issue: PlaySetupIssue; names: string[] }>();
  for (const issue of issues) {
    const key = issue.code + issue.target + (issue.targetId ?? "");
    const group = groups.get(key) ?? { issue, names: [] };
    if (issue.agentName) group.names.push(issue.agentName);
    groups.set(key, group);
  }
  return (
    <section className="setup-panel" aria-label="開始前の準備">
      <h2>会話を始める準備</h2>
      {!enabled && (
        <p role="status">
          この環境では実LLMとの会話を開始できません。対応するWindows
          x64版から起動してください。
        </p>
      )}
      <ol>
        {[...groups.values()].map(({ issue, names }) => (
          <li
            key={issue.code + issue.target + (issue.targetId ?? "")}
            data-setup-target={issue.targetId ?? undefined}
          >
            <div>
              <strong>{names.length ? `${names.join("・")}：` : ""}</strong>
              <span>{messages[issue.code] ?? "設定を確認してください。"}</span>
            </div>
            <button onClick={() => onNavigate(issue.target, issue)}>
              {(
                {
                  ModelInputCapacityUnavailable: "モデルの最大出力を変更",
                  ModelConditionsMissing: "料金・能力を設定",
                  CredentialMissing: "APIキーを設定",
                  ConnectionRecoveryRequired: "接続確認で復旧",
                  RouteMissing: "送信先を確認",
                  GlobalBudgetMissing: "全体予算を設定",
                  ActivityBudgetMissing: "活動予算を設定",
                  ClockReview: "予算の期間を確認",
                  AccountingReviewRequired: "未確定の利用を確認",
                } as Record<string, string>
              )[issue.code] ??
                (modelInformationIssueCodes.includes(issue.code)
                  ? "モデル情報を確認・変更"
                  : modelContractIssueCodes.includes(issue.code)
                    ? "料金・能力を設定"
                    : actions[issue.target])}
            </button>
          </li>
        ))}
      </ol>
    </section>
  );
}
