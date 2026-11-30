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

const causes: Record<
  string,
  { message: string; next: string; target: "接続先" | "予算" }
> = {
  OutputTruncated: {
    message: "要約が出力上限に達して途中で終了しました。",
    next: "同じ条件での続行を繰り返さず、接続先・モデルの出力条件と利用明細を確認してください。設定を変えた場合は「変更した設定でやり直す」を使います。出力枠を増やしても完了は保証されず、記憶整理の処理側の確認が必要な場合があります。",
    target: "接続先",
  },
  EmptyResponse: {
    message: "接続先の応答に、利用できる要約本文がありませんでした。",
    next: "接続先・モデルが要約本文を返せる設定か確認してください。変更した場合は「変更した設定でやり直す」を使います。",
    target: "接続先",
  },
  InvalidResponse: {
    message: "接続先の応答を、必要な形式の要約として利用できませんでした。",
    next: "接続先とモデルの応答形式を確認してください。変更した場合は「変更した設定でやり直す」を使います。",
    target: "接続先",
  },
  Refused: {
    message: "接続先が要約の生成を断りました。",
    next: "接続先の利用条件と、モデルが扱える内容を確認してください。同じ条件での続行を繰り返さないでください。",
    target: "接続先",
  },
  UnsafeResponse: {
    message: "安全に扱えない応答だったため、要約を採用しませんでした。",
    next: "接続先の設定と利用明細を確認してください。応答本文はこの画面には表示しません。",
    target: "接続先",
  },
  Authentication: {
    message: "接続先で認証が通りませんでした。",
    next: "接続先のAPIキーと利用権限を確認してください。",
    target: "接続先",
  },
  RateLimited: {
    message: "接続先の利用制限で、要約を生成できませんでした。",
    next: "提供元の利用枠を確認し、時間を置いてから続行条件を確認してください。",
    target: "接続先",
  },
  ProviderUnavailable: {
    message: "接続先のサーバーでエラーが発生しました。",
    next: "接続先の稼働状況を確認し、復旧後に続行条件を確認してください。",
    target: "接続先",
  },
  RequestRejected: {
    message: "接続先が要約の要求を受け付けませんでした。",
    next: "接続先・モデルの設定と対応する形式を確認してください。",
    target: "接続先",
  },
  ProcessingLimit: {
    message: "今回許可された整理の回数では、記憶整理を完了できませんでした。",
    next: "「続行に必要な利用上限を確認」で追加利用の上限を確認できます。内容に同意した場合だけ承認してください。",
    target: "予算",
  },
  NoProgress: {
    message: "以前の整理条件では要約の短縮を確認できず、処理を止めました。",
    next: "同じ条件での続行を繰り返さず、接続先・モデルの条件を確認してください。記憶整理の処理側の確認が必要な場合があります。",
    target: "接続先",
  },
  ValidationFailed: {
    message: "返された要約を検証できなかったため、採用しませんでした。",
    next: "接続先・モデルの条件と利用明細を確認してください。元の記憶は保持しています。同じ条件での続行を繰り返さないでください。",
    target: "接続先",
  },
  Settings: {
    message: "現在の設定では記憶整理に必要な条件を満たせません。",
    next: "接続先・モデルの設定を確認し、変更した場合は「変更した設定でやり直す」を使ってください。",
    target: "接続先",
  },
  Budget: {
    message: "記憶整理に使う予算が不足しているか、利用状況の確認が必要です。",
    next: "予算・利用明細で残量と未確定の利用状況を確認してください。解消後に続行条件を確認できます。",
    target: "予算",
  },
  InputCount: {
    message: "入力の長さを確認するための利用枠が不足しています。",
    next: "予算画面で接続確認用の活動予算と利用明細を確認してください。",
    target: "予算",
  },
  Interrupted: {
    message: "記憶整理の処理または通信が中断されました。",
    next: "接続先の状態と利用明細を確認してください。未確定の利用は残ります。復旧後に続行条件を確認できます。",
    target: "接続先",
  },
  ResponseUnknown: {
    message:
      "要約を利用できませんでしたが、詳細な停止理由が記録されていません。",
    next: "利用明細で送信結果・保留などの利用状況を確認してください。古い記録の原因は推測で断定できません。",
    target: "予算",
  },
};
export function MemoryPanel({
  agents,
  records,
  busy = false,
  canRecover = false,
  onReview,
  onApprove,
  onNavigate,
}: {
  agents: Pick<Agent, "id" | "name">[];
  records: MemoryNotice[];
  onNavigate?: (target: "接続先" | "予算") => void;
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
      {!canRecover && (
        <p role="status">
          設定や続行条件を確認するには、まず一時停止または停止してください。確認・承認の後も、整理を始めるには観察画面で再開が必要です。
        </p>
      )}
      {records.map((record) => (
        <article key={record.agentId}>
          <h3>
            {agents.find((agent) => agent.id === record.agentId)?.name ??
              "住人"}
          </h3>
          <p>
            {
              (causes[record.reason ?? record.kind] ?? causes.ResponseUnknown)
                .message
            }
          </p>
          <p>
            {
              (causes[record.reason ?? record.kind] ?? causes.ResponseUnknown)
                .next
            }
          </p>
          {onNavigate && (
            <div className="dialog-actions">
              <button
                onClick={() =>
                  onNavigate(
                    (
                      causes[record.reason ?? record.kind] ??
                      causes.ResponseUnknown
                    ).target,
                  )
                }
              >
                {(
                  causes[record.reason ?? record.kind] ?? causes.ResponseUnknown
                ).target === "接続先"
                  ? "接続先・モデルを確認"
                  : "予算を確認"}
              </button>
              <button onClick={() => onNavigate("予算")}>
                予算・利用明細を確認
              </button>
            </div>
          )}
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
