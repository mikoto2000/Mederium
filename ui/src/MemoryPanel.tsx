import type { Agent, MemoryStatus } from "./application.js";

const states: Record<string, string> = {
  Ready: "待機",
  Preparing: "整理の準備中",
  Running: "整理中",
  BudgetWaiting: "予算・計数待ち",
  ResultMissing: "復旧の確認が必要",
  NoProgress: "整理の進捗を確認できません",
  LimitReached: "今回の整理上限に到達",
  ConfigurationBlocked: "設定の確認が必要",
};
const causes: Record<string, string> = {
  MemoryBudgetWaiting: "本人の活動予算と全体上限を確認してください。",
  MemoryInputCountUnavailable:
    "入力計数の補助予算と接続設定を確認してください。受信済みの要約候補は保持します。",
  MemoryResultMissing:
    "処理結果を確認できません。利用明細の未確定額を残して、復旧方法を確認してください。",
  MemoryNoProgress:
    "設定された計測方法で記憶が短くなったことを確認できません。モデルと入力・出力の設定を確認してください。",
  MemoryLimitReached:
    "有限の深さ・生成段階・計数の上限で停止しました。続行前に範囲と追加予算を確認してください。",
  MemoryConfigurationBlocked:
    "人格・場・モデル・計測条件などの変更を確認してください。",
  MemoryInterrupted:
    "中断しました。再開前に処理状態と利用明細を確認してください。",
  MemoryProviderFailed:
    "応答を採用できませんでした。接続設定と利用明細を確認してください。",
};
export function MemoryPanel({
  agents,
  records,
}: {
  agents: Pick<Agent, "id" | "name">[];
  records: MemoryStatus[];
}) {
  return (
    <section className="card" aria-label="記憶整理の運用情報">
      <h2>記憶整理の運用情報</h2>
      <p>整理の利用量と未確定の予約は、利用明細で確認できます。</p>
      {records.length === 0 ? (
        <p>住人を登録すると整理の状態を確認できます。</p>
      ) : (
        records.map((record) => (
          <article key={record.agentId} className="card">
            <h3>
              {agents.find((agent) => agent.id === record.agentId)?.name ??
                "住人"}
            </h3>
            <p role="status">{states[record.status] ?? "復旧の確認が必要"}</p>
            <dl>
              <dt>未圧縮の経験ターン</dt>
              <dd>{record.retainedTurns}</dd>
              <dt>整理済み範囲</dt>
              <dd>
                {record.compactedThrough > 0
                  ? `ターン ${record.compactedThrough} まで`
                  : "未整理"}
              </dd>
              <dt>今回の生成段階</dt>
              <dd>{record.startedSteps}</dd>
            </dl>
            {record.failure && (
              <p>
                {causes[record.failure] ??
                  "利用明細と設定を確認し、復旧方法を選んでください。"}
              </p>
            )}
          </article>
        ))
      )}
    </section>
  );
}
