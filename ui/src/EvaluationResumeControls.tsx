import { useId, useState } from "react";

const statusText = {
  stopped: "停止",
  interrupted: "中断",
  unconfirmed: "未確定",
  completed: "完了",
  running: "実行中",
};

const stopText = {
  manual: "手動停止",
  interrupted: "実行の中断",
  budget: "枠の上限",
  deadline: "期限到達",
  anomaly: "処理異常",
  unresolved: "未確定の処理",
  storage: "保存の問題",
};

const blockedText = {
  alreadyComplete: "この試行は完了しています。",
  inconsistentEvidence: "保存記録の一致を確認できません。",
  conditionsChanged: "定義・モデル・送信条件が開始時の条件と一致しません。",
  terminalUnconfirmed: "処理の終端を確認できません。",
  usageUnreported: "接続先から使用量が報告されていません。",
  settlementPending: "利用実績に未精算の処理が残っています。",
  memoryRecoveryPending: "記憶整理の復旧を先に完了してください。",
  handoffUnconfirmed: "先行試行からの引渡しを確認できません。",
  clockUntrusted: "現在時刻を確認できません。",
  deadlineReached: "開始時の期限を過ぎています。",
  capacityInsufficient: "続行に必要な枠が不足しています。",
  operationBusy: "ほかの評価または復旧を処理中です。",
  sendingNotAllowed: "送信許可と非課金条件を確認してください。",
};

export type EvaluationReference = Readonly<{
  kind: "single" | "comparison";
  id: string;
}>;
export type EvaluationHistoryEntry = EvaluationReference & {
  status: keyof typeof statusText;
  generation?: number | null;
};
export type EvaluationResumePreview = Readonly<{
  reference: EvaluationReference;
  trialId: string;
  slot: string | null;
  status: keyof typeof statusText;
  stopReason: keyof typeof stopText | null;
  progress: { normal: number; remaining: number } | null;
  frozenConditions: string | null;
  destination: string | null;
  remaining: {
    requests: number | null;
    tokens: number | null;
    deadlineUtc: string | null;
  } | null;
  decision:
    | { kind: "blocked"; reason: keyof typeof blockedText }
    | { kind: "resume" | "publish"; confirmationId: string };
}>;

export type EvaluationResumeAction = {
  reference: EvaluationReference;
  confirmationId: string;
} & ({ kind: "resume"; confirmedUnmetered: true } | { kind: "publish" });

export function EvaluationResumeControls({
  entries,
  previousPage,
  nextPage,
  pending,
  preview,
  onPage,
  onPreview,
  onCancel,
  onAction,
}: {
  entries: readonly EvaluationHistoryEntry[];
  previousPage: boolean;
  nextPage: boolean;
  pending: boolean;
  preview: EvaluationResumePreview | null;
  onPage(direction: "previous" | "next"): void;
  onPreview(reference: EvaluationReference): void;
  onCancel(): void;
  onAction(action: EvaluationResumeAction): void;
}) {
  const titleId = useId();
  return (
    <section
      aria-labelledby={titleId}
      aria-busy={pending}
      className="settings-card"
    >
      <h4 id={titleId}>評価履歴</h4>
      {entries.length ? (
        <ul>
          {entries.map(({ id, kind, status, generation }) => (
            <li key={`${kind}:${id}`}>
              {kind === "single" ? "単一評価" : "比較評価"} <span>{id}</span> ·{" "}
              {statusText[status]}
              {generation && generation > 1
                ? `（結果第${generation}世代）`
                : ""}{" "}
              <button
                type="button"
                aria-label={`再開条件を確認 ${id}`}
                disabled={pending}
                onClick={() => onPreview({ kind, id })}
              >
                再開条件を確認
              </button>
            </li>
          ))}
        </ul>
      ) : (
        <p>このページに保存済みの評価はありません。</p>
      )}
      {(previousPage || nextPage) && (
        <nav aria-label="評価履歴のページ">
          <button
            type="button"
            disabled={pending || !previousPage}
            onClick={() => onPage("previous")}
          >
            前のページ
          </button>{" "}
          <button
            type="button"
            disabled={pending || !nextPage}
            onClick={() => onPage("next")}
          >
            次のページ
          </button>
        </nav>
      )}
      {preview && (
        <section aria-label="再開条件">
          <h5>再開条件</h5>
          <dl>
            <dt>試行 ID</dt>
            <dd>{preview.trialId}</dd>
            {preview.slot && (
              <>
                <dt>比較スロット</dt>
                <dd>{preview.slot}</dd>
              </>
            )}
            <dt>状態</dt>
            <dd>{statusText[preview.status]}</dd>
            <dt>最後の停止理由</dt>
            <dd>
              {preview.stopReason ? stopText[preview.stopReason] : "記録なし"}
            </dd>
            <dt>進捗</dt>
            <dd>
              {preview.progress
                ? `${preview.progress.normal} 正常ターン・残り ${preview.progress.remaining}`
                : "確認できません"}
            </dd>
            <dt>開始時の条件</dt>
            <dd>{preview.frozenConditions ?? "確認できません"}</dd>
            <dt>送信先</dt>
            <dd>{preview.destination ?? "確認できません"}</dd>
            <dt>残り要求数</dt>
            <dd>{preview.remaining?.requests ?? "確認できません"}</dd>
            <dt>残りトークン数</dt>
            <dd>{preview.remaining?.tokens ?? "確認できません"}</dd>
            <dt>開始時に確定した期限（UTC）</dt>
            <dd>
              {preview.remaining?.deadlineUtc ? (
                <time dateTime={preview.remaining.deadlineUtc}>
                  {preview.remaining.deadlineUtc}
                </time>
              ) : (
                "確認できません"
              )}
            </dd>
          </dl>
          {preview.decision.kind === "blocked" ? (
            <p role="status">{blockedText[preview.decision.reason]}</p>
          ) : (
            <ConfirmAction
              key={JSON.stringify([
                preview.reference.kind,
                preview.reference.id,
                preview.trialId,
                preview.decision.kind,
                preview.decision.confirmationId,
              ])}
              reference={preview.reference}
              kind={preview.decision.kind}
              confirmationId={preview.decision.confirmationId}
              pending={pending}
              onAction={onAction}
            />
          )}
          <button type="button" disabled={pending} onClick={onCancel}>
            確認を取り消す
          </button>
        </section>
      )}
    </section>
  );
}

function ConfirmAction({
  reference,
  kind,
  confirmationId,
  pending,
  onAction,
}: {
  reference: EvaluationReference;
  kind: EvaluationResumeAction["kind"];
  confirmationId: string;
  pending: boolean;
  onAction(action: EvaluationResumeAction): void;
}) {
  const [confirmed, setConfirmed] = useState(false);
  if (kind === "publish") {
    return (
      <>
        <p>確定済みの記録を照合して保存します。生成要求は0件です。</p>
        <button
          type="button"
          disabled={pending}
          onClick={() => onAction({ kind, reference, confirmationId })}
        >
          保存結果を確定
        </button>{" "}
      </>
    );
  }
  return (
    <>
      <label>
        <input
          type="checkbox"
          checked={confirmed}
          disabled={pending}
          onChange={(event) => setConfirmed(event.target.checked)}
        />
        接続先が非課金であることと、表示された条件と残り枠での送信を確認しました。
      </label>
      <button
        type="button"
        disabled={pending || !confirmed}
        onClick={() => {
          if (pending || !confirmed) return;
          setConfirmed(false);
          onAction({
            kind,
            reference,
            confirmationId,
            confirmedUnmetered: true,
          });
        }}
      >
        この試行を再開
      </button>{" "}
    </>
  );
}
