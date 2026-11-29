import type { PlaySetupIssue } from "./application.js";
export type SetupTarget = PlaySetupIssue["target"];
const messages: Record<string, string> = {
  WorldMissing: "世界を用意してください。",
  PlaceMissing: "場所を用意してください。",
  ResidentsMissing: "住人を場へ招いてください。登録だけでは参加になりません。",
  ModelMissing: "利用するモデルを住人に選んでください。",
  ConnectionMissing: "モデルの接続先を登録してください。",
  CredentialMissing: "接続先のAPIキーを登録してください。",
  RouteMissing: "接続先への送信を確認・承認してください。",
  ModelConditionsMissing: "モデルの料金・能力を設定してください。",
  BudgetUnavailable: "活動予算・全体上限・入力計数用の予算を確認してください。",
  BudgetNeedsSetup: "活動予算と全体上限、時計の確認を設定してください。",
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
  onNavigate: (target: SetupTarget) => void;
}) {
  if (enabled && issues.length === 0) return null;
  const groups = new Map<string, { issue: PlaySetupIssue; names: string[] }>();
  for (const issue of issues) {
    const key = issue.code + issue.target;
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
          <li key={issue.code + issue.target}>
            <div>
              <strong>{names.length ? `${names.join("・")}：` : ""}</strong>
              <span>{messages[issue.code] ?? "設定を確認してください。"}</span>
            </div>
            <button onClick={() => onNavigate(issue.target)}>
              {actions[issue.target]}
            </button>
          </li>
        ))}
      </ol>
    </section>
  );
}
