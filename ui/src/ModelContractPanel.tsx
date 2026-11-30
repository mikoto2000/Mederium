import { ActionDialog } from "./ActionDialog.js";
import { useId, useState } from "react";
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
  const sourceHelpId = useId();
  const [capabilityEdited, setCapabilityEdited] = useState(false);
  const [pricingEdited, setPricingEdited] = useState(false);
  const needsCapabilities =
    !setting || setting.review?.capabilitiesRequired || capabilityEdited;
  const needsPricing =
    !setting || setting.review?.pricingRequired || pricingEdited;
  const changedLabels: Record<string, string> = {
    url: "接続先URL",
    authMode: "認証方式",
    modelId: "モデルID",
    contextLimit: "コンテキスト上限",
    maxOutput: "最大出力",
    billingClass: "課金特性",
    InitialOrLegacyConfirmation: "初回確認または旧設定の比較情報",
    ObservedTariffRejected: "実応答で検出した料金の想定外",
    ObservedBoundRejected: "実応答で検出したトークン上限の想定外",
  };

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
  const requiredBilling =
    kind === "Unknown"
      ? null
      : kind === "VerifiedNoCharge"
        ? "VerifiedNoCharge"
        : "Paid";
  const billingProblem =
    requiredBilling !== null && requiredBilling !== profile.billingClass;
  return (
    <ActionDialog
      title={`${profile.modelId}：料金・能力を設定`}
      busy={busy}
      disabled={!canConfigure}
    >
      <p>
        資料または自己管理構成で確認した内容を記録します。保存だけでは実接続の検証済みになりません。
      </p>
      {billingProblem && (
        <p className="error" role="alert">
          この画面を閉じ、対象モデルの「モデル情報を確認・変更」で「課金特性」を今回の料金区分と合わせて保存してください。
          {requiredBilling === "VerifiedNoCharge"
            ? "自己管理・無課金を確認済みを選びます。"
            : requiredBilling === "Paid"
              ? "有料を選びます。"
              : ""}
        </p>
      )}
      {!!setting?.review?.reasons.length && (
        <p role="status">
          確認が必要な変更：
          {setting.review.reasons
            .map((r) => changedLabels[r] ?? "設定")
            .join("・")}
          。必要な確認欄だけを下に表示しています。
        </p>
      )}
      <p>
        確認日時は保存時に自動記録します。日数の経過だけで利用を停止することはありません。
      </p>
      <form
        onChange={(event) => {
          const name = event.target.getAttribute("name") ?? "";
          if (["adapter", "outputParameter"].includes(name))
            setCapabilityEdited(true);
          if (
            [
              "pricing",
              "moneyPerRequest",
              "inputPerMillion",
              "outputPerMillion",
              "requestFee",
              "cacheKind",
              "cachePrice",
            ].includes(name)
          )
            setPricingEdited(true);
        }}
        onSubmit={(event) => {
          event.preventDefault();
          if (billingProblem) return;
          const data = new FormData(event.currentTarget);
          const text = (name: string) => String(data.get(name) ?? "");
          const basis: ContractEvidence = {
            source:
              text("source") ||
              "利用者の接続形式・モデル設定（実応答は未確認）",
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
              price = { kind: "Unknown" };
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
                bytesPerToken: exact
                  ? 0
                  : setting?.spec.estimation.bytesPerToken || 4,
                fixedOverheadTokens: exact
                  ? 0
                  : (setting?.spec.estimation.fixedOverheadTokens ?? 128),
                safetyMarginTokens: exact
                  ? 0
                  : (setting?.spec.estimation.safetyMarginTokens ?? 256),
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
              <option value="Unknown">
                料金を確認できない（上限なしで利用可能）
              </option>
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
                  name="cacheKind"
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
                <input
                  type="checkbox"
                  name="componentsKnown"
                  required
                  defaultChecked={
                    pricing?.kind === "Tokens" &&
                    pricing.allChargedComponentsKnown
                  }
                />
                内部推論などを含む全課金項目を確認した（料金は項目ごとに10億分の1
                USD単位で切り上げて予約します）
              </label>
            </>
          )}
          <Field label="料金・仕様を確認した資料やメモ（1,000バイト以内）">
            <input
              name="source"
              aria-describedby={sourceHelpId}
              required={kind !== "Unknown"}
              maxLength={1000}
              defaultValue={evidence?.source ?? profile.source ?? ""}
            />
          </Field>
          <p id={sourceHelpId}>
            数値ではなく、料金やAPIの対応仕様を何で確認したかを記入します。
            例：自己管理サーバーの設定を確認。外部有料サービスへの転送なし。OpenAI互換・max_tokens対応。
            または、公式の料金表・モデル仕様のURL。確認した事実だけを記入してください。
            このメモの内容をアプリが自動検証するわけではありません。
          </p>
          {!exact && (
            <p>
              この接続方式では入力トークン数の上限保証が未確認のため、厳密なトークン予算と金額上限を保証する従量課金予約は利用できません。上限なし・回数方式では、確認できた利用量や料金を引き続き記録します。
            </p>
          )}
          {exact && (
            <label>
              <input type="checkbox" name="countingConsent" required />
              開始後、判断・発話候補と同じ本文を公式入力計数APIへ送信し、有限の接続確認枠を消費することを承認する（生成の料金・活動予算は別）
            </label>
          )}
          {needsCapabilities && (
            <label>
              <input type="checkbox" name="confirmedCapabilities" required />
              API形式・最大出力のパラメーターと、変更されたモデル・上限の対応を確認しました（実際の応答は接続テストで確認します）
            </label>
          )}
          {needsPricing && (
            <label>
              <input type="checkbox" name="confirmedPricing" required />
              料金の確認と、選んだ料金方式・課金特性を確認しました
            </label>
          )}
          <button
            type="submit"
            disabled={billingProblem || busy || !canConfigure}
          >
            確認内容を保存
          </button>
        </fieldset>
      </form>
    </ActionDialog>
  );
}
