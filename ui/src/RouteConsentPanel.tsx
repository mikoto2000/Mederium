import { useRef, useState } from "react";
import type {
  ApplicationService,
  Connection,
  PlaintextConsent,
  RouteReview,
} from "./application.js";

export function RouteReviewForm({
  review,
  busy,
  onApprove,
}: {
  review: RouteReview;
  busy: boolean;
  onApprove: (consent: PlaintextConsent) => void;
}) {
  const [bodyConsent, setBodyConsent] = useState(false);
  const [keyConsent, setKeyConsent] = useState(false);
  const keyRequired = review.plaintext && review.authMode === "bearer";
  return (
    <form
      className="card"
      onSubmit={(e) => {
        e.preventDefault();
        if (
          busy ||
          (review.plaintext && (!bodyConsent || (keyRequired && !keyConsent)))
        )
          return;
        onApprove(
          review.plaintext
            ? keyRequired
              ? "DedicatedKeyAndBody"
              : "BodyOnly"
            : "Denied",
        );
      }}
    >
      <h3>送信経路の確認</h3>
      <p>
        この接続へSOUL・本人の記憶・会話を送信します。確認内容は2分で失効します。
      </p>
      <dl className="budget-facts">
        <dt>送信先</dt>
        <dd>{review.url}</dd>
        <dt>解決したIP</dt>
        <dd>{review.addresses.join(" / ")}</dd>
        <dt>認証</dt>
        <dd>{review.authMode === "bearer" ? "Bearerキー" : "認証なし"}</dd>
      </dl>
      <details>
        <summary>利用ネットワーク</summary>
        <p className="route-network">{review.network}</p>
        <p>インターフェース: {review.interface ?? "未確認"}</p>
      </details>
      <fieldset disabled={busy}>
        {review.plaintext ? (
          <>
            <p>HTTPでは本文やキーが盗聴・改ざんされるおそれがあります。</p>
            <label className="checkbox-field">
              <input
                type="checkbox"
                name="bodyConsent"
                checked={bodyConsent}
                onChange={(e) => setBodyConsent(e.target.checked)}
              />
              この経路で本文を平文送信するリスクを承認します。
            </label>
            {keyRequired && (
              <label className="checkbox-field">
                <input
                  type="checkbox"
                  name="keyConsent"
                  checked={keyConsent}
                  onChange={(e) => setKeyConsent(e.target.checked)}
                />
                このサーバー専用の制限キーを使用し、キーの平文送信を別途承認します。
              </label>
            )}
          </>
        ) : (
          <p>HTTPSの証明書とホスト名を検証して送信します。</p>
        )}
        <button
          type="submit"
          disabled={
            busy ||
            (review.plaintext && (!bodyConsent || (keyRequired && !keyConsent)))
          }
        >
          この経路を承認する
        </button>
      </fieldset>
    </form>
  );
}

export function RouteConsentPanel({
  connection,
  service,
  busy,
  canConfigure,
}: {
  connection: Connection;
  service: Pick<
    ApplicationService,
    "reviewConnectionRoute" | "approveConnectionRoute"
  >;
  busy: boolean;
  canConfigure: boolean;
}) {
  const [review, setReview] = useState<RouteReview | null>(null);
  const [working, setWorking] = useState(false);
  const [message, setMessage] = useState("");
  const lock = useRef(false);
  async function perform(action: () => Promise<void>) {
    if (lock.current || busy || !canConfigure) return;
    lock.current = true;
    setWorking(true);
    setMessage("");
    try {
      await action();
    } catch {
      setReview(null);
      setMessage(
        "経路を確認できませんでした。停止状態と設定を確認し、経路を確認し直してください。",
      );
    } finally {
      lock.current = false;
      setWorking(false);
    }
  }
  return (
    <section className="card">
      <h3>{connection.name}の送信経路</h3>
      <p>
        停止中に経路を確認・承認します。確認ではモデルへ本文を送信しません。
      </p>
      {!canConfigure && <p>一時停止または停止してから確認してください。</p>}
      <form
        onSubmit={(e) => {
          e.preventDefault();
          const value = String(
            new FormData(e.currentTarget).get("interface") ?? "",
          );
          void perform(async () => {
            setReview(null);
            setReview(
              await service.reviewConnectionRoute(
                connection.id,
                connection.revision,
                value === "" ? null : Number(value),
              ),
            );
          });
        }}
      >
        <fieldset disabled={busy || working || !canConfigure}>
          <details>
            <summary>高度な経路設定</summary>
            <label className="field">
              使用するインターフェース番号（省略時は自動）
              <input
                name="interface"
                type="number"
                min="1"
                max="4294967295"
                step="1"
              />
            </label>
          </details>
          <button type="submit">送信経路を確認する</button>
        </fieldset>
      </form>
      {review && (
        <RouteReviewForm
          key={review.reviewId}
          review={review}
          busy={busy || working || !canConfigure}
          onApprove={(consent) =>
            void perform(async () => {
              await service.approveConnectionRoute(review.reviewId, consent);
              setReview(null);
              setMessage(
                "送信経路の承認を保存しました。実LLMの利用条件は別途確認します。",
              );
            })
          }
        />
      )}
      {message && <p role="status">{message}</p>}
    </section>
  );
}
