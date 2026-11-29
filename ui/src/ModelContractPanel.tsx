import { useState } from "react";
import type { ReactNode } from "react";
import type {
  ContractEvidence,
  ContractPricing,
  ModelContractSetting,
  Profile,
} from "./application.js";
function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <label className="field">
      <span>{label}</span>
      {children}
    </label>
  );
}
function localDate(ms: number) {
  const date = new Date(ms);
  if (!Number.isFinite(date.getTime())) return "";
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`;
}
export function ModelContractForm({
  profile,
  connectionRevision,
  setting,
  busy,
  canConfigure,
  save,
}: {
  profile: Profile;
  connectionRevision: number;
  setting?: ModelContractSetting;
  busy: boolean;
  canConfigure: boolean;
  save: (value: ModelContractSetting) => void;
}) {
  const [adapter, setAdapter] = useState(
    setting?.spec.adapter ?? "CompatibleChatCompletions",
  );
  const exact = adapter === "OpenAIResponses";
  const [kind, setKind] = useState<ContractPricing["kind"]>(
    setting?.spec.pricing.kind ?? "Unknown",
  );
  const [cacheKind, setCacheKind] = useState(
    setting?.spec.pricing.kind === "Tokens"
      ? setting.spec.pricing.cache.kind
      : "NoDiscount",
  );
  const evidence = setting?.spec.capabilities;
  const pricing = setting?.spec.pricing;
  const stale =
    setting &&
    (setting.profileRevision !== profile.revision ||
      setting.connectionRevision !== connectionRevision);
  return (
    <details className="editor">
      <summary>{profile.modelId}：料金・能力の確認</summary>
      <p>
        資料または自己管理構成で確認した内容を記録します。保存だけでは実接続の検証済みになりません。
      </p>
      {stale && (
        <p role="status">
          接続先またはモデルが変更されています。能力と料金を確認し直してください。
        </p>
      )}
      <form
        onSubmit={(event) => {
          event.preventDefault();
          const data = new FormData(event.currentTarget);
          const text = (name: string) => String(data.get(name) ?? "");
          const basis: ContractEvidence = {
            source: text("source"),
            confirmedAtMs: Date.parse(text("confirmed")),
            expiresAtMs: Date.parse(text("expires")),
          };
          let price: ContractPricing;
          switch (kind) {
            case "VerifiedNoCharge":
              price = { kind, evidence: basis };
              break;
            case "FixedRequest":
              price = {
                kind,
                moneyPerRequest: text("moneyPerRequest"),
                evidence: basis,
              };
              break;
            case "Tokens":
              price = {
                kind,
                inputPerMillion: text("inputPerMillion"),
                outputPerMillion: text("outputPerMillion"),
                requestFee: text("requestFee"),
                cache:
                  cacheKind === "Discount"
                    ? { kind: "Discount", moneyPerMillion: text("cachePrice") }
                    : {
                        kind:
                          cacheKind === "UnknownDiscount"
                            ? "UnknownDiscount"
                            : "NoDiscount",
                      },
                rounding: "PerBucketCeilingNanoUsd",
                allChargedComponentsKnown: data.get("componentsKnown") === "on",
                evidence: basis,
              };
              break;
            default:
              return;
          }
          save({
            id: profile.id,
            profileRevision: profile.revision,
            connectionRevision,
            revision: setting?.revision ?? 0,
            spec: {
              adapter: text("adapter"),
              outputParameter: exact
                ? "max_output_tokens"
                : text("outputParameter"),
              capabilities: basis,
              estimation: {
                policy: exact
                  ? "OpenAIExactInputTokens"
                  : "UnverifiedUtf8Bytes",
                bytesPerToken: exact ? 0 : Number(text("bytesPerToken")),
                fixedOverheadTokens: exact ? 0 : Number(text("overhead")),
                safetyMarginTokens: exact ? 0 : Number(text("margin")),
                evidence: basis,
              },
              pricing: price,
            },
          });
        }}
      >
        <fieldset disabled={busy || !canConfigure}>
          <Field label="API形式">
            <select
              name="adapter"
              value={adapter}
              onChange={(event) => setAdapter(event.target.value)}
            >
              <option value="OpenAIResponses">
                OpenAI Responses · 公式入力計数
              </option>
              <option value="CompatibleChatCompletions">OpenAI互換</option>
              <option value="OpenAIChatCompletions">
                OpenAI Chat Completions
              </option>
              <option value="OpenRouterChatCompletions">
                OpenRouter Chat Completions
              </option>
            </select>
          </Field>
          {exact ? (
            <p>
              https://api.openai.com/v1
              専用です。日付付きの固定モデルIDと、その版の能力・料金資料が必要です。更新される別名は使えません。入力計数と生成へ同じ本文を送信します。計数だけで料金・出力対応や全予算方式の利用可否が保証されるわけではありません。出力上限は
              max_output_tokens（reasoning分を含む）です。
            </p>
          ) : (
            <Field label="最大出力のパラメーター">
              <select
                name="outputParameter"
                defaultValue={setting?.spec.outputParameter ?? "max_tokens"}
              >
                <option value="max_tokens">max_tokens</option>
                <option value="max_completion_tokens">
                  max_completion_tokens
                </option>
              </select>
            </Field>
          )}
          <Field label="料金の確認">
            <select
              name="pricing"
              value={kind}
              onChange={(e) =>
                setKind(e.target.value as ContractPricing["kind"])
              }
            >
              <option value="Unknown">料金未確認（利用不可）</option>
              <option value="VerifiedNoCharge">確認済み無課金</option>
              <option value="FixedRequest">応答1回の固定料金</option>
              <option value="Tokens">トークン従量料金</option>
            </select>
          </Field>
          {kind === "VerifiedNoCharge" && (
            <p>
              外部有料サービスへ転送しないことも含めて確認してください。モデルの課金区分も「確認済み無課金」である必要があります。
            </p>
          )}
          {kind === "FixedRequest" && (
            <>
              <p>
                エラー応答を含め、応答1回ごとにこの額が課金される契約に限ります。
              </p>
              <Field label="1回の料金（USD）">
                <input
                  name="moneyPerRequest"
                  inputMode="decimal"
                  required
                  defaultValue={
                    pricing?.kind === "FixedRequest"
                      ? pricing.moneyPerRequest
                      : ""
                  }
                />
              </Field>
            </>
          )}
          {kind === "Tokens" && (
            <>
              <Field label="入力100万tokenあたり（USD）">
                <input
                  name="inputPerMillion"
                  inputMode="decimal"
                  required
                  defaultValue={
                    pricing?.kind === "Tokens" ? pricing.inputPerMillion : ""
                  }
                />
              </Field>
              <Field label="出力100万tokenあたり（USD）">
                <input
                  name="outputPerMillion"
                  inputMode="decimal"
                  required
                  defaultValue={
                    pricing?.kind === "Tokens" ? pricing.outputPerMillion : ""
                  }
                />
              </Field>
              <Field label="リクエスト固定料金（USD、なければ0）">
                <input
                  name="requestFee"
                  inputMode="decimal"
                  required
                  defaultValue={
                    pricing?.kind === "Tokens" ? pricing.requestFee : "0"
                  }
                />
              </Field>
              <Field label="キャッシュ料金">
                <select
                  value={cacheKind}
                  onChange={(e) =>
                    setCacheKind(e.target.value as typeof cacheKind)
                  }
                >
                  <option value="NoDiscount">割引なし</option>
                  <option value="Discount">割引単価を確認済み</option>
                  <option value="UnknownDiscount">割引単価は未確認</option>
                </select>
              </Field>
              {cacheKind === "Discount" && (
                <Field label="キャッシュ入力100万tokenあたり（USD）">
                  <input
                    name="cachePrice"
                    inputMode="decimal"
                    required
                    defaultValue={
                      pricing?.kind === "Tokens" &&
                      pricing.cache.kind === "Discount"
                        ? pricing.cache.moneyPerMillion
                        : ""
                    }
                  />
                </Field>
              )}
              <label>
                <input type="checkbox" name="componentsKnown" required />
                reasoningなどを含む全課金項目と、区分ごとのnano
                USD切上げを確認した
              </label>
            </>
          )}
          <Field label="能力・料金・見積りの確認元">
            <input
              name="source"
              required
              maxLength={1000}
              defaultValue={evidence?.source ?? profile.source}
            />
          </Field>
          <Field label="確認日時（このPCの時刻）">
            <input
              type="datetime-local"
              name="confirmed"
              step="1"
              required
              defaultValue={localDate(
                evidence?.confirmedAtMs ?? Date.parse(profile.confirmedAt),
              )}
            />
          </Field>
          <Field label="再確認期限（このPCの時刻）">
            <input
              type="datetime-local"
              name="expires"
              step="1"
              required
              defaultValue={evidence ? localDate(evidence.expiresAtMs) : ""}
            />
          </Field>
          {!exact && (
            <details>
              <summary>入力tokenの見積り</summary>
              <p>
                UTF-8のbyte数からの未検証見積りです。上限保証ではありません。現在、この方式で厳密token口座や従量課金モデルの実行は許可されません。
              </p>
              <Field label="1tokenあたりのbyte数">
                <input
                  name="bytesPerToken"
                  type="number"
                  min="1"
                  step="1"
                  required
                  defaultValue={setting?.spec.estimation.bytesPerToken ?? 4}
                />
              </Field>
              <Field label="固定の追加token">
                <input
                  name="overhead"
                  type="number"
                  min="0"
                  step="1"
                  required
                  defaultValue={
                    setting?.spec.estimation.fixedOverheadTokens ?? 128
                  }
                />
              </Field>
              <Field label="余裕として加えるtoken">
                <input
                  name="margin"
                  type="number"
                  min="0"
                  step="1"
                  required
                  defaultValue={
                    setting?.spec.estimation.safetyMarginTokens ?? 256
                  }
                />
              </Field>
            </details>
          )}
          {exact && (
            <label>
              <input type="checkbox" name="countingConsent" required />
              開始後、判断・発話候補と同じ本文を公式入力計数APIへ送信し、有限の接続確認枠を消費することを承認する（生成の料金・活動予算は別）
            </label>
          )}
          <label>
            <input type="checkbox" name="confirmedFacts" required />
            この接続先・モデルの能力と料金を確認した
          </label>
          <button
            type="submit"
            disabled={kind === "Unknown" || busy || !canConfigure}
          >
            確認内容を保存
          </button>
        </fieldset>
      </form>
    </details>
  );
}
