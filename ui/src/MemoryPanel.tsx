import { useEffect, useRef, useState } from "react";
import type {
  Agent,
  MemoryStatus,
  MemoryRecoveryChoice,
  MemoryRecoveryReview,
} from "./application.js";

function amount(value: string, unit: string) {
  if (!/^\d+$/.test(value)) return "確認が必要";
  if (unit !== "money" && unit !== "usdNano") return `${value} ${unit}`;
  const number = BigInt(value);
  const fraction = (number % 1000000000n)
    .toString()
    .padStart(9, "0")
    .replace(/0+$/, "");
  return `${number / 1000000000n}${fraction ? `.${fraction}` : ""} USD`;
}
export function MemoryRecoveryDialog({
  review,
  busy,
  onCancel,
  onApprove,
}: {
  review: MemoryRecoveryReview;
  busy: boolean;
  onCancel: () => void;
  onApprove: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [confirmed, setConfirmed] = useState(false);
  useEffect(() => {
    const node = dialog.current;
    if (node && !node.open) node.showModal();
  }, []);
  return (
    <dialog
      ref={dialog}
      className="theme-dialog memory-recovery-dialog"
      aria-labelledby="memory-recovery-title"
      onCancel={(event) => {
        event.preventDefault();
        if (!busy) onCancel();
      }}
    >
      <h2 id="memory-recovery-title">
        {review.action === "Continue"
          ? "記憶整理の有限継続を確認"
          : "設定を変えた後の再評価を確認"}
      </h2>
      <p>
        整理対象：{review.sourceTurnCount} 経験ターン（ターン{" "}
        {review.fromThrough} より後、{review.targetThrough} まで）
      </p>
      {review.action === "Continue" ? (
        <>
          <p>
            成功済みの中間要約を維持し、新しい世代で整理を続けます。受信済み候補は再生成せず後処理します。
          </p>
          {review.recipient && (
            <p>
              送信先：{review.recipient}
              <br />
              モデル：{review.model}
            </p>
          )}
          <dl>
            <dt>追加生成の上限</dt>
            <dd>{review.maxSteps} 段階</dd>
            <dt>今回の深さ上限</dt>
            <dd>{review.maxDepth}</dd>
            <dt>入力・出力計測の上限</dt>
            <dd>{review.maxMeasurements} 件</dd>
            <dt>補助計数通信の上限</dt>
            <dd>{review.maxAuxiliaryRequests} 回（記憶整理分）</dd>
            <dt>活動予算の最大量</dt>
            <dd>{amount(review.activityBound, review.activityUnit)}</dd>
            {review.worstMoneyNanoUsd !== null && (
              <>
                <dt>追加生成費用の安全側の上限</dt>
                <dd>{amount(review.worstMoneyNanoUsd, "money")}</dd>
              </>
            )}
            <dt>維持する中間要約</dt>
            <dd>{review.keptStages}</dd>
          </dl>
          <p>
            設定済みの本人予算と全体上限も適用します。この確認は記憶整理分の上限です。通常の判断・発話は別に計上されます。5分以内に確定してください。
          </p>
        </>
      ) : (
        <p>
          元の経験と確定済みの記憶を残し、旧整理を終了します。旧中間要約は検証記録に残ります。この操作では送信せず、明示的な再開後に新しい設定で必要な整理を再評価します。
        </p>
      )}
      <h3>維持する旧予約・Unknown</h3>
      {review.oldHolds.length === 0 ? (
        <p>この整理の未精算予約はありません。</p>
      ) : (
        <ul>
          {review.oldHolds.map((hold) => (
            <li key={`${hold.executionId}:${hold.accountId}`}>
              {hold.executionId} / {hold.accountId}：
              {amount(hold.amount, hold.unit)}（
              {hold.state === "Unknown" ? "Unknown" : "予約"}）
            </li>
          ))}
        </ul>
      )}
      <label>
        <input
          type="checkbox"
          checked={confirmed}
          disabled={busy}
          onChange={(event) => setConfirmed(event.target.checked)}
        />
        旧予約とUnknownを残し、表示された範囲で操作することを確認しました
      </label>
      <div className="dialog-actions">
        <button disabled={busy} onClick={onCancel}>
          取消
        </button>
        <button
          className="primary"
          disabled={busy || !confirmed}
          onClick={onApprove}
        >
          確認して確定する
        </button>
      </div>
    </dialog>
  );
}

const states: Record<string, string> = {
  Ready: "待機",
  Preparing: "整理の準備中",
  Running: "整理を継続可能",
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
  busy = false,
  canRecover = false,
  onReview,
  onApprove,
}: {
  agents: Pick<Agent, "id" | "name">[];
  records: MemoryStatus[];
  busy?: boolean;
  canRecover?: boolean;
  onReview?: (
    jobId: string,
    choice: MemoryRecoveryChoice,
  ) => Promise<MemoryRecoveryReview>;
  onApprove?: (reviewId: string) => Promise<boolean>;
}) {
  const [maxSteps, setMaxSteps] = useState(1);
  const [review, setReview] = useState<MemoryRecoveryReview | null>(null);
  const [working, setWorking] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const opener = useRef<HTMLButtonElement | null>(null);
  function closeReview() {
    setReview(null);
    requestAnimationFrame(() => opener.current?.focus());
  }
  async function prepare(jobId: string, choice: MemoryRecoveryChoice) {
    if (!onReview || working || busy || !canRecover) return;
    setWorking(true);
    setError("");
    setNotice("");
    try {
      setReview(await onReview(jobId, choice));
    } catch {
      setError(
        "復旧内容を確認できませんでした。設定・予算・処理状態を更新し、もう一度確認してください。",
      );
    } finally {
      setWorking(false);
    }
  }
  async function approve() {
    if (!review || !onApprove || working || busy || !canRecover) return;
    setWorking(true);
    setError("");
    try {
      if (!(await onApprove(review.reviewId)))
        setError(
          "復旧を確定できませんでした。現在の設定と利用明細を確認してください。",
        );
      else
        setNotice(
          "復旧を保存しました。整理を始めるには観察画面で明示的に再開してください。",
        );
    } catch {
      setError(
        "復旧を確定できませんでした。現在の設定と利用明細を確認してください。",
      );
    } finally {
      closeReview();
      setWorking(false);
    }
  }
  return (
    <section className="card" aria-label="記憶整理の運用情報">
      <h2>記憶整理の運用情報</h2>
      <p>整理の利用量と未確定の予約は、利用明細で確認できます。</p>
      <label className="field">
        続行時に許可する追加生成の上限
        <select
          value={maxSteps}
          disabled={busy || working || !canRecover}
          onChange={(event) => setMaxSteps(Number(event.target.value))}
        >
          {[1, 8, 32, 128].map((value) => (
            <option key={value} value={value}>
              {value} 段階
            </option>
          ))}
        </select>
      </label>
      {error && <p role="alert">{error}</p>}
      {notice && <p role="status">{notice}</p>}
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
            {record.jobId && (
              <div className="dialog-actions">
                <button
                  disabled={busy || working || !canRecover || !onReview}
                  onClick={(event) => {
                    opener.current = event.currentTarget;
                    void prepare(record.jobId!, {
                      action: "Continue",
                      maxSteps,
                    });
                  }}
                >
                  有限継続の内容を確認
                </button>
                <button
                  disabled={busy || working || !canRecover || !onReview}
                  onClick={(event) => {
                    opener.current = event.currentTarget;
                    void prepare(record.jobId!, { action: "Reevaluate" });
                  }}
                >
                  設定変更後の再評価を確認
                </button>
              </div>
            )}
          </article>
        ))
      )}
      {review && (
        <MemoryRecoveryDialog
          key={review.reviewId}
          review={review}
          busy={busy || working || !canRecover}
          onCancel={closeReview}
          onApprove={() => void approve()}
        />
      )}
    </section>
  );
}
