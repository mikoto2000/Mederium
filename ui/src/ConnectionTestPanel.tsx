import { ActionDialog } from "./ActionDialog.js";
import { useState } from "react";
import type {
  ApplicationService,
  ConnectionTestReview,
  ConnectionTestReceipt,
  Profile,
} from "./application.js";
const scopes: Record<string, string> = {
  activity: "接続確認の活動予算",
  app_daily: "アプリの日次上限",
  app_monthly: "アプリの月次上限",
  world_daily: "世界の日次上限",
  world_monthly: "世界の月次上限",
};
const units: Record<string, string> = {
  money: "USD",
  tokens: "token",
  requests: "回",
};
export function ConnectionTestReviewForm({
  review,
  busy,
  canExecute,
  onApprove,
}: {
  review: ConnectionTestReview;
  busy: boolean;
  canExecute: boolean;
  onApprove: () => void;
}) {
  const [approved, setApproved] = useState(false);
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        if (approved) onApprove();
      }}
    >
      <p>送信先：{review.url}</p>
      <p>
        モデル：{review.modelId} · 最大出力 {review.maxOutput} token
      </p>
      <p>送信する架空の本文：</p>
      <blockquote>{review.sample}</blockquote>
      {review.previousExecutionId && (
        <p>
          保留からの復旧です。旧実行の保留は残し、新しい1回の通信と追加予約を行います。
        </p>
      )}
      {review.countedInputTokens != null && (
        <p>
          入力計数済み：{review.countedInputTokens}{" "}
          token。計数HTTPは無課金で、有限の接続確認枠を1回消費済みです。以下は別の生成1回の予約です。
        </p>
      )}
      {review.additionalMoney == null ? (
        <section>
          <h3>API利用料金について</h3>
          <p>この試験では、Mederiumの金額による利用制限は適用されません。</p>
          <p>
            利用料金を確認できない場合があります。API利用料金が発生する場合があります。利用料金や利用上限については、接続先のサービスをご確認ください。
          </p>
        </section>
      ) : (
        <p>今回1実行の追加金銭予約：{review.additionalMoney} USD</p>
      )}
      <ul>
        {review.reservations.map((row) => (
          <li key={row.scope}>
            {scopes[row.scope] ?? row.scope}：{row.amount}{" "}
            {units[row.unit] ?? row.unit}
          </li>
        ))}
      </ul>
      {review.additionalMoney != null && (
        <p>
          アプリと世界の両上限を適用します。合算した金額が請求されるわけではありません。
        </p>
      )}
      <p>承認期限：{new Date(review.expiresAtMs).toISOString()}</p>
      {!canExecute && (
        <p>
          この環境では接続確認を実行できません。デスクトップ版の起動と接続先の準備を確認してください。
        </p>
      )}
      <fieldset disabled={busy || !canExecute}>
        <label>
          <input
            name="approveExecution"
            type="checkbox"
            required
            checked={approved}
            onChange={(event) => setApproved(event.target.checked)}
          />
          この送信先への架空本文の送信と、上記の新しい予約を承認する
        </label>
        <button type="submit" disabled={!approved || busy || !canExecute}>
          承認して1回だけ接続確認する
        </button>
      </fieldset>
    </form>
  );
}
export function ConnectionTestPanel({
  service,
  worldId,
  profile,
  busy,
  canConfigure,
  canExecute,
  operationActive,
  counting = false,
}: {
  service: ApplicationService;
  worldId: string;
  profile: Profile;
  busy: boolean;
  canConfigure: boolean;
  canExecute: boolean;
  operationActive: boolean;
  counting?: boolean;
}) {
  const [countApproved, setCountApproved] = useState(false);
  const [review, setReview] = useState<ConnectionTestReview | null>(null);
  const [receipt, setReceipt] = useState<ConnectionTestReceipt | null>(null);
  const [working, setWorking] = useState(false);
  const [error, setError] = useState("");
  async function prepare() {
    setWorking(true);
    setError("");
    setReceipt(null);
    setReview(null);
    try {
      setReview(
        await service.reviewConnectionTest(
          worldId,
          profile.id,
          counting && countApproved,
        ),
      );
    } catch {
      setError(
        "確認内容を準備できませんでした。モデル・料金の根拠と期限、経路の承認、接続確認の活動予算・全体上限を確認してください。",
      );
    } finally {
      setWorking(false);
    }
  }
  async function execute() {
    if (!review || working) return;
    setWorking(true);
    setError("");
    try {
      setReceipt(await service.approveConnectionTest(review.reviewId));
      setReview(null);
    } catch {
      setReview(null);
      setError(
        "実行できませんでした。現在の設定と利用記録を確認してください。同じ実行の自動再送は行いません。",
      );
    } finally {
      setWorking(false);
    }
  }
  return (
    <ActionDialog
      title={`${profile.modelId}：接続確認`}
      busy={busy || working}
      disabled={!canConfigure}
    >
      {counting && !canExecute && (
        <p role="status">
          この環境では入力の長さの確認と接続確認を実行できません。デスクトップ版の起動と接続先の準備を確認してください。
        </p>
      )}
      <p>
        本文は固定の架空サンプル「架空の接続確認です。青い鳥が庭を歩いています。短い一文で答えてください。」だけです。人格や会話履歴は送信しません。送信先は登録した接続先、モデルは上記のIDです。
      </p>
      {counting && (
        <label>
          <input
            type="checkbox"
            checked={countApproved}
            disabled={busy || working || !canExecute || !canConfigure}
            onChange={(event) => setCountApproved(event.target.checked)}
          />
          公式OpenAIの入力計数APIへ固定の架空サンプルを先に送信することを承認する。計数は無課金ですが、接続確認枠を1回消費します。生成には別承認・別の1回分が必要です。自動再送はしません。
        </label>
      )}
      <button
        disabled={
          busy ||
          working ||
          !canConfigure ||
          (counting && (!countApproved || !canExecute))
        }
        onClick={() => void prepare()}
      >
        {counting
          ? "入力を1回計数して生成の追加予約を確認する"
          : "送信内容と追加予約を確認する"}
      </button>
      {error && <p role="alert">{error}</p>}
      {review && (
        <ConnectionTestReviewForm
          key={review.reviewId}
          review={review}
          busy={busy || working}
          canExecute={canExecute}
          onApprove={() => void execute()}
        />
      )}
      {operationActive && (
        <>
          <p role="status">
            接続確認中です。中断しても送信済みの料金は取り消されません。
          </p>
          <button
            onClick={() =>
              void service
                .cancelConnectionTest()
                .catch(() =>
                  setError(
                    "中断要求を送れませんでした。現在の進捗を確認してください。",
                  ),
                )
            }
          >
            実行中の接続確認を中断する
          </button>
        </>
      )}
      {receipt && (
        <div role="status">
          <p>
            {receipt.replayed
              ? "記録済みの操作です。再送していません。"
              : receipt.result === "Valid"
                ? "接続テストに成功しました。利用可能な活動予算方式は予算画面で確認できます。"
                : "接続確認は完了しませんでした。利用記録と保留を確認してください。"}
          </p>
          {receipt.methods && (
            <>
              <p>利用可能な活動予算方式</p>
              <ul>
                <li>
                  リクエスト回数：
                  {receipt.methods.requests
                    ? "利用できます"
                    : "確認できませんでした"}
                </li>
                <li>
                  トークン数：
                  {receipt.methods.tokens
                    ? "利用できます"
                    : "必要な使用量または安全な上限を確認できませんでした"}
                </li>
              </ul>
            </>
          )}
          {receipt.feeSource && (
            <p>
              API利用料金：
              {(
                {
                  Unknown: "確認できません",
                  VerifiedNoCharge: "無課金確認済み",
                  APIReported: "接続先の報告値を記録しました",
                  Calculated: "確認した料金から算出しました",
                  Estimated: "推定値を記録しました",
                } as Record<string, string>
              )[receipt.feeSource] ?? "確認できません"}
            </p>
          )}
        </div>
      )}
    </ActionDialog>
  );
}
