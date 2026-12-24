import { useEffect, useRef, useState } from "react";
import type { ResourceCommand } from "./ResourceManagement.js";
import type {
  ModelFormatAttempt,
  ModelFormatCandidate,
  ModelFormatRequest,
  ModelFormatResult,
  ModelFormatReview,
  ResourceApplicationService,
} from "./resourceApplication.js";

const trialName = {
  responses: "Responses",
  chatCompletions: "Chat Completions",
  responsesNone: "Responses（推論強度 none）",
};
const resultText = {
  accepted: "確認用の応答を受理しました。",
  formatUnsupported: "対象のモデルと送信形式について非対応が明示されました。",
  authentication: "接続先が認証または権限を拒否しました。",
  endpointOrModelUnknown: "送信先の経路またはモデルを確認できませんでした。",
  rateLimited: "接続先で利用頻度の制限に達しました。",
  providerUnavailable: "接続先でエラーが発生しました。",
  providerRejected: "接続先が確認リクエストを拒否しました。",
  invalidResponse: "応答が確認に必要な形式を満たしませんでした。",
  securityRejected: "送受信の安全性を確認できませんでした。",
  timeout: "応答が制限時間内に完了しませんでした。",
  interrupted: "通信が完了しませんでした。",
  conditionsChanged: "送信条件が変わったため停止しました。",
};
const accountingText = {
  settled: "確定",
  unknown: "未確定・保留",
  overrun: "上限超過を記録済み",
  unavailable: "確定値なし",
};
export const modelFormatName = (adapter: ModelFormatCandidate["adapter"]) =>
  adapter === "OpenAIResponses" ? "Responses" : "Chat Completions";

export function ModelFormatCheck({
  service,
  command,
  target,
  binding,
  unavailable,
  busy,
  open,
  onCandidate,
}: {
  service: ResourceApplicationService;
  command: ResourceCommand;
  target: Omit<ModelFormatRequest, "tryChat" | "tryNone">;
  binding: string;
  unavailable?: string;
  busy: boolean;
  open: boolean;
  onCandidate: (candidate: ModelFormatCandidate) => void;
}) {
  const current = useRef(binding);
  current.current = binding;
  const [tryChat, setTryChat] = useState(false);
  const [tryNone, setTryNone] = useState(false);
  const [preview, setPreview] = useState<{
    binding: string;
    value: ModelFormatReview;
  }>();
  const [outcome, setOutcome] = useState<{
    binding: string;
    value: ModelFormatResult;
  }>();
  const review = preview?.binding === binding ? preview.value : undefined;
  const result = outcome?.binding === binding ? outcome.value : undefined;
  useEffect(() => {
    if (open || !preview) return;
    setPreview(undefined);
    // The dialog has closed. Discard the review if it is still current.
    void service
      .cancelModelFormatReview(preview.value.reviewId)
      .catch(() => {});
  }, [open, preview, service]);
  return (
    <section aria-label="モデルのAPI形式確認">
      {unavailable && <p>{unavailable}</p>}
      <label className="checkbox-field">
        <input
          type="checkbox"
          checked={tryChat}
          disabled={busy || !!unavailable}
          onChange={(event) => {
            setTryChat(event.currentTarget.checked);
            setPreview(undefined);
          }}
        />
        Responses の形式非対応と利用量が確定した場合に Chat Completions も確認
      </label>
      <label className="checkbox-field">
        <input
          type="checkbox"
          checked={tryNone}
          disabled={busy || !!unavailable}
          onChange={(event) => {
            setTryNone(event.currentTarget.checked);
            setPreview(undefined);
          }}
        />
        Responses の確認後に、記憶整理向けの非推論も確認
      </label>
      <button
        type="button"
        disabled={busy || !!unavailable}
        onClick={() =>
          void command(
            async () => {
              setPreview(undefined);
              setOutcome(undefined);
              const value = await service.reviewModelFormat({
                ...target,
                tryChat,
                tryNone,
              });
              if (current.current === binding) setPreview({ binding, value });
            },
            "",
            undefined,
            false,
          )
        }
      >
        API形式を確認
      </button>
      {preview && !review && (
        <p>対象の設定が変わりました。確認内容を作り直してください。</p>
      )}
      {review && (
        <section aria-label="API形式の送信承認">
          <dl>
            <dt>送信先</dt>
            <dd>
              {review.connectionName} — {review.baseUrl}/responses
              {review.tryChat && <> または {review.baseUrl}/chat/completions</>}
            </dd>
            <dt>モデルID</dt>
            <dd>{review.modelId}</dd>
            <dt>固定の合成入力</dt>
            <dd>
              {review.instructions} {review.input}
            </dd>
            <dt>今回の上限</dt>
            <dd>
              最大 {review.maxGenerations} 回。各回の要求出力{" "}
              {review.outputLimit} トークン、 予約 {review.perTrialTokens}{" "}
              トークン。全体の予約上限 {review.maxTokens} トークン。
            </dd>
          </dl>
          <p>
            接続先によっては料金が発生します。初回は推論強度を指定せず Responses
            へ送ります。
          </p>
          {review.tryChat && (
            <p>
              対象の形式非対応と利用量が確定した場合だけ Chat Completions
              へ送ります。
            </p>
          )}
          {review.tryNone && (
            <p>
              Responses が成立し利用量が確定した場合だけ、推論強度 none
              で確認します。
            </p>
          )}
          {review.maxGenerations === 2 && (
            <p>追加で送るのは条件を満たした一方の試行だけです。</p>
          )}
          <button
            type="button"
            disabled={busy || !!unavailable}
            onClick={() => {
              setPreview(undefined);
              void command(
                async () => {
                  const value = await service.executeModelFormat(
                    review.reviewId,
                  );
                  if (current.current !== binding) return;
                  setOutcome({ binding, value });
                  if (value.candidate) onCandidate(value.candidate);
                },
                "",
                undefined,
                false,
              );
            }}
          >
            送信を承認して確認
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={() =>
              void command(
                async () => {
                  await service.cancelModelFormatReview(review.reviewId);
                  setPreview(undefined);
                },
                "",
                undefined,
                false,
              )
            }
          >
            送信承認を取り消す
          </button>
        </section>
      )}
      {outcome && !result && (
        <p>対象の設定が変わりました。現在の設定で確認してください。</p>
      )}
      {result && (
        <section aria-label="API形式の確認結果" role="status">
          <ol>
            {result.attempts.map((attempt) => (
              <Attempt key={attempt.executionId} value={attempt} />
            ))}
          </ol>
          {result.stoppedBeforeSecond && (
            <p>送信条件が変わったため追加確認を停止しました。</p>
          )}
          {result.candidate ? (
            <p>
              今回の確認結果は {modelFormatName(result.candidate.adapter)}。
              記憶整理の候補は「
              {result.candidate.summaryNonReasoning ? "非推論" : "既定"}」です。
            </p>
          ) : (
            <p>
              API形式は未確認です。接続先の仕様を確認し、形式を手動で選べます。
            </p>
          )}
          {result.attempts.some(
            (attempt) => attempt.accounting !== "settled" || !attempt.accepted,
          ) && (
            <p>
              保留や接続先の復旧が必要になった場合は「利用実績と復旧」または「モデルの応答を確認」を開いてください。
            </p>
          )}
        </section>
      )}
    </section>
  );
}

function Attempt({ value }: { value: ModelFormatAttempt }) {
  return (
    <li>
      <strong>{trialName[value.trial]}</strong> {resultText[value.reason]}
      {value.httpStatus !== null && <>（HTTP {value.httpStatus}）</>}
      <br />
      利用量 {accountingText[value.accounting]}
      {value.total !== null && <>、合計 {value.total} トークン</>}
      {value.reportedInput !== null && <>、報告入力 {value.reportedInput}</>}
      {value.reportedOutput !== null && <>、報告出力 {value.reportedOutput}</>}
      {value.trial === "responsesNone" && (
        <>、推論 {value.reasoningTokens ?? "未確認"}</>
      )}
    </li>
  );
}
