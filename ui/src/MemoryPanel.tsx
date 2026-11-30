import { useEffect, useRef, useState } from "react";
import type {
  Agent,
  MemoryNotice,
  MemoryRecoveryChoice,
  MemoryRecoveryReview,
} from "./application.js";

function amount(value: string, unit: string) {
  if (!/^\d+$/.test(value)) return "確認が必要";
  if (unit !== "money" && unit !== "usdNano")
    return `${value} ${{ requests: "回", tokens: "トークン" }[unit] ?? "（単位の確認が必要）"}`;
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
          ? "記憶整理の続行を確認"
          : "変更した設定でやり直す"}
      </h2>
      <p>これまでの記憶と、未確定の利用額をそのまま残します。</p>
      {review.action === "Continue" ? (
        <>
          {review.recipient && (
            <p>
              送信先：{review.recipient}
              <br />
              モデル：{review.model}
            </p>
          )}
          <dl>
            <dt>追加の生成リクエスト</dt>
            <dd>最大 {review.maxRequests} 回</dd>
            {review.maxAuxiliaryRequests > 0 && (
              <>
                <dt>入力の長さを確認する通信（生成なし）</dt>
                <dd>
                  最大 {review.maxAuxiliaryRequests} 回（接続確認枠から消費）
                </dd>
              </>
            )}
            <dt>活動予算から使う上限</dt>
            <dd>{amount(review.activityBound, review.activityUnit)}</dd>
            {review.worstMoneyNanoUsd !== null && (
              <>
                <dt>追加費用の上限</dt>
                <dd>{amount(review.worstMoneyNanoUsd, "money")}</dd>
              </>
            )}
          </dl>
          {review.worstMoneyNanoUsd === null && review.recipient && (
            <p>
              この接続先では、Mederiumの金額による利用制限は適用されません。API利用料金が発生する場合があります。利用料金や利用上限については、接続先のサービスをご確認ください。
            </p>
          )}
          <p>
            本人の活動予算と、有効にした金額上限を適用します。この承認は記憶整理分だけです。通常の会話は別に計上されます。5分以内に確定してください。
          </p>
        </>
      ) : (
        <p>
          この操作では送信しません。観察画面で再開すると、変更後の設定と予算の範囲で処理します。
        </p>
      )}
      {review.oldHolds.length > 0 && (
        <>
          <h3>そのまま残す予約・未確定の利用額</h3>
          <p>
            各予算の保留額です。同じ利用に複数の上限が適用されるため、合算しません。
          </p>
          <ul>
            {review.oldHolds.map((hold, index) => (
              <li key={index}>
                {amount(hold.amount, hold.unit)}（
                {hold.state === "Unknown" ? "未確定（Unknown）" : "予約中"}）
              </li>
            ))}
          </ul>
        </>
      )}
      <label>
        <input
          type="checkbox"
          checked={confirmed}
          disabled={busy}
          onChange={(event) => setConfirmed(event.target.checked)}
        />
        未確定の利用額を残し、表示された追加利用の上限を承認します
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

const causes: Record<string, string> = {
  Budget:
    "予算が不足しているか、利用状況の確認が必要です。予算と利用明細を確認してください。",
  Settings:
    "現在の設定では記憶整理を完了できませんでした。接続先やモデルの設定を確認してください。",
  Connection:
    "接続先から利用できる応答を受け取れませんでした。接続設定と利用明細を確認してください。",
  Review:
    "記憶整理を完了できませんでした。続行する前に利用状況を確認してください。",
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
  records: MemoryNotice[];
  busy?: boolean;
  canRecover?: boolean;
  onReview?: (
    jobId: string,
    choice: MemoryRecoveryChoice,
  ) => Promise<MemoryRecoveryReview>;
  onApprove?: (reviewId: string) => Promise<boolean>;
}) {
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
  if (records.length === 0) return null;
  return (
    <section className="card" aria-label="記憶整理のお知らせ">
      <h2>記憶整理のお知らせ</h2>
      {error && <p role="alert">{error}</p>}
      {notice && <p role="status">{notice}</p>}
      {records.map((record) => (
        <article key={record.agentId}>
          <h3>
            {agents.find((agent) => agent.id === record.agentId)?.name ??
              "住人"}
          </h3>
          <p>{causes[record.kind] ?? causes.Review}</p>
          <p>これまでの記憶は保存されています。</p>
          {record.jobId && (
            <div className="dialog-actions">
              <button
                disabled={busy || working || !canRecover || !onReview}
                onClick={(event) => {
                  opener.current = event.currentTarget;
                  void prepare(record.jobId!, { action: "Continue" });
                }}
              >
                続行に必要な利用上限を確認
              </button>
              {
                <button
                  disabled={busy || working || !canRecover || !onReview}
                  onClick={(event) => {
                    opener.current = event.currentTarget;
                    void prepare(record.jobId!, { action: "Reevaluate" });
                  }}
                >
                  変更した設定でやり直す
                </button>
              }
            </div>
          )}
        </article>
      ))}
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
