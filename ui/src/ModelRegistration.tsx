import { useEffect, useId, useRef, useState } from "react";
import type { Connection, Profile, DiscoveredModel } from "./application.js";
const MAX = 4294967295;
const DEFAULT_CONTEXT = 512000;
const DEFAULT_OUTPUT = 256000;
// A generation preference, never a claim about the model's capability.
export function recommendedModelOutput(
  capability: {
    maxOutput?: number | null;
    contextLimit?: number | null;
  } = {},
) {
  const limits = [DEFAULT_OUTPUT];
  if (Number.isInteger(capability.maxOutput) && capability.maxOutput! > 0)
    limits.push(capability.maxOutput!);
  if (Number.isInteger(capability.contextLimit) && capability.contextLimit! > 1)
    limits.push(capability.contextLimit! - 1);
  return Math.min(...limits);
}
export function profileProblem(
  value: Pick<Profile, "modelId" | "contextLimit" | "maxOutput" | "source">,
) {
  const bytes = (text: string) => new TextEncoder().encode(text).length;
  if (!value.modelId.trim() || bytes(value.modelId) > 200)
    return {
      field: "model",
      message: "モデルIDは必須です。200バイト以内で入力してください。",
    };
  if (
    !Number.isInteger(value.contextLimit) ||
    value.contextLimit < 2 ||
    value.contextLimit > MAX
  )
    return {
      field: "context",
      message:
        "コンテキスト上限は2〜4,294,967,295 tokenの整数で入力してください。",
    };
  if (
    !Number.isInteger(value.maxOutput) ||
    value.maxOutput < 1 ||
    value.maxOutput >= value.contextLimit
  )
    return {
      field: "output",
      message: `最大出力は1〜${(value.contextLimit - 1).toLocaleString("ja-JP")} tokenにしてください。コンテキストには入力文と出力の両方が入ります。`,
    };
  if (bytes(value.source) > 1000)
    return {
      field: "source",
      message:
        "メモ・参照元は1,000バイト以内にしてください。空欄でも保存できます。",
    };
  return null;
}
export function ModelRegistration({
  value,
  connections,
  busy,
  listModels,
  save,
}: {
  value?: Profile;
  connections: Connection[];
  busy: boolean;
  listModels: (id: string, revision: number) => Promise<DiscoveredModel[]>;
  save: (value: Profile) => void;
}) {
  const helpId = useId();
  const [connectionId, setConnectionId] = useState(
    value?.connectionId ?? connections[0]?.id ?? "",
  );
  const [model, setModel] = useState(value?.modelId ?? "");
  const [context, setContext] = useState(
    (value?.contextLimit ?? DEFAULT_CONTEXT).toString(),
  );
  const [output, setOutput] = useState(
    (value?.maxOutput ?? DEFAULT_OUTPUT).toString(),
  );
  const [models, setModels] = useState<DiscoveredModel[]>([]);
  const [manual, setManual] = useState(true);
  const [loading, setLoading] = useState(false);
  const [fetchError, setFetchError] = useState("");
  const [problem, setProblem] =
    useState<ReturnType<typeof profileProblem>>(null);
  const version = useRef(0);
  useEffect(
    () => () => {
      version.current++;
    },
    [],
  );
  async function discover() {
    const connection = connections.find((c) => c.id === connectionId);
    if (!connection || loading || busy) return;
    const current = ++version.current;
    setLoading(true);
    setFetchError("");
    try {
      const found = await listModels(connection.id, connection.revision);
      if (current !== version.current) return;
      setModels(found);
      setManual(
        found.length === 0 ||
          (!!model && !found.some((item) => item.id === model)),
      );
      if (found.length === 0)
        setFetchError(
          "この接続先にはモデル一覧がありません。モデルIDを手入力できます。",
        );
    } catch {
      if (current === version.current)
        setFetchError(
          "一覧を取得できませんでした。接続先の確認・APIキーを確認するか、モデルIDを手入力してください。",
        );
    } finally {
      if (current === version.current) setLoading(false);
    }
  }
  const selected = models.find((item) => item.id === model);
  const outputMax =
    Number(context) > 1 ? Math.min(Number(context) - 1, MAX) : null;
  const fieldError = (field: string) =>
    problem?.field === field ? (
      <p id={`${helpId}-${field}`} role="alert" className="error">
        {problem.message}
      </p>
    ) : null;
  return (
    <form
      className="card model-registration"
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        if (busy || loading) return;
        const data = new FormData(event.currentTarget);
        const next: Profile = {
          id: value?.id ?? "",
          revision: value?.revision ?? 0,
          connectionId,
          modelId: model.trim(),
          contextLimit: Number(context),
          maxOutput: Number(output),
          billingClass: String(data.get("billing") ?? "Unknown"),
          verification: "Manual",
          source: String(data.get("source") ?? ""),
          confirmedAt: new Date().toISOString(),
        };
        const failure = !connectionId
          ? { field: "connection", message: "最初に接続先を登録してください。" }
          : profileProblem(next);
        setProblem(failure);
        if (failure) {
          (
            event.currentTarget.elements.namedItem(
              failure.field,
            ) as HTMLElement | null
          )?.focus();
          return;
        }
        save(next);
      }}
    >
      <h2>{value ? `${value.modelId}の情報入力` : "モデルの情報入力"}</h2>
      <fieldset disabled={busy || loading}>
        <label className="field">
          接続先
          <select
            name="connection"
            aria-describedby={`${helpId}-hint-connection`}
            value={connectionId}
            disabled={!!value || connections.length === 0}
            onChange={(event) => {
              version.current++;
              setConnectionId(event.currentTarget.value);
              setModels([]);
              setManual(true);
              setModel("");
              setContext(DEFAULT_CONTEXT.toString());
              setOutput(DEFAULT_OUTPUT.toString());
              setFetchError("");
              setProblem(null);
              setLoading(false);
            }}
          >
            <option value="" disabled>
              接続先を選択
            </option>
            {connections.map((c) => (
              <option key={c.id} value={c.id}>
                {c.name}
              </option>
            ))}
          </select>
        </label>
        <p id={`${helpId}-hint-connection`} className="hint">
          このモデルへの要求を送る接続先です。登録済みのサービスや自己管理サーバーを選びます。編集時は接続先を変更できません。
        </p>
        {fieldError("connection")}
        <button
          type="button"
          disabled={!connectionId || busy || loading}
          onClick={() => void discover()}
        >
          {loading ? "モデル一覧を取得中…" : "接続先からモデル一覧を取得"}
        </button>
        <p className="hint">
          接続先の /models
          を取得します。人格や会話は送信せず、生成も行いません。
        </p>
        {fetchError && <p role="status">{fetchError}</p>}
        {models.length > 0 && (
          <label className="field">
            モデルIDを選ぶ
            <select
              aria-describedby={`${helpId}-hint-model-list`}
              value={manual ? "manual" : model ? `model:${model}` : ""}
              onChange={(event) => {
                if (event.currentTarget.value === "manual") {
                  setManual(true);
                  return;
                }
                const choice = models.find(
                  (item) => `model:${item.id}` === event.currentTarget.value,
                );
                if (!choice) return;
                setManual(false);
                setModel(choice.id);
                setContext((choice.contextLimit ?? DEFAULT_CONTEXT).toString());
                setOutput(recommendedModelOutput(choice).toString());
                setProblem(null);
              }}
            >
              <option value="" disabled>
                モデルを選択
              </option>
              {models.map((item) => (
                <option key={item.id} value={`model:${item.id}`}>
                  {item.id}
                </option>
              ))}
              <option value="manual">モデルIDを手入力する</option>
            </select>
          </label>
        )}
        {models.length > 0 && (
          <p id={`${helpId}-hint-model-list`} className="hint">
            接続先が返したモデルIDを選びます。上限の情報も返された場合は入力へ反映します。能力情報がない場合は初期値になるため、仕様を確認してください。
          </p>
        )}
        {manual && (
          <label className="field">
            モデルID（必須・200バイト以内）
            <input
              name="model"
              value={model}
              onChange={(event) => setModel(event.currentTarget.value)}
              aria-describedby={`${helpId}-hint-model ${helpId}-model`}
              maxLength={200}
              aria-invalid={problem?.field === "model"}
            />
          </label>
        )}
        {manual && (
          <p id={`${helpId}-hint-model`} className="hint">
            接続先がモデルを識別する正式なIDです。表示用の愛称ではなく、提供元やサーバーで指定された文字列を入力します。
          </p>
        )}
        {fieldError("model")}
        <div className="model-limits">
          <div>
            <label className="field">
              コンテキスト上限（2〜4,294,967,295 token）
              <input
                name="context"
                type="text"
                inputMode="numeric"
                min="2"
                max={MAX}
                value={context}
                onChange={(event) => setContext(event.currentTarget.value)}
                aria-invalid={problem?.field === "context"}
                aria-describedby={`${helpId}-hint-context ${helpId}-context`}
              />
            </label>
            <p id={`${helpId}-hint-context`} className="hint">
              接続先で実際に利用できる、入力と出力を合わせた量の上限です。会話履歴・人格・要約の指示なども含みます。接続先の仕様値を入力してください。初期値512,000
              tokenは対応能力の保証ではありません。
            </p>
            {fieldError("context")}
          </div>
          <div>
            <label className="field">
              最大出力（1〜
              {outputMax?.toLocaleString("ja-JP") ?? "コンテキスト上限−1"}{" "}
              token）
              <input
                name="output"
                type="text"
                inputMode="numeric"
                min="1"
                max={outputMax ?? MAX}
                value={output}
                onChange={(event) => setOutput(event.currentTarget.value)}
                aria-invalid={problem?.field === "output"}
                aria-describedby={`${helpId}-hint-output ${helpId}-output`}
              />
            </label>
            <p id={`${helpId}-hint-output`} className="hint">
              Mederiumが1回の生成で許す出力量の上限です。接続先が対応する最大出力以下にしてください。この値を変えてもモデルの能力は変わりません。記憶整理では工程ごとにさらに小さな枠になる場合があり、この枠内で要約を完成できる保証はありません。
            </p>
            <button
              type="button"
              onClick={() => {
                setOutput(
                  recommendedModelOutput({
                    maxOutput: selected?.maxOutput,
                    contextLimit: Number(context),
                  }).toString(),
                );
                setProblem(null);
              }}
            >
              推奨値を使う
            </button>
            <p className="hint">
              最大出力の初期値は256,000
              tokenです。取得できたモデルの上限が小さい場合は、その範囲に収めます。
            </p>
            {fieldError("output")}
          </div>
        </div>
        <p id={helpId} className="hint">
          コンテキスト上限の初期値は512,000
          tokenです。初期値はモデルの対応能力を保証しません。ラベルの数値はアプリで入力できる範囲です。コンテキスト上限にはモデルの仕様値を設定してください。入力文と出力は同じコンテキストを使います。大きな出力上限は予約予算も増やします。
        </p>
        {selected && (
          <p className="hint">
            接続先が返した上限：コンテキスト{" "}
            {selected.contextLimit?.toLocaleString("ja-JP") ?? "取得できません"}{" "}
            / 出力{" "}
            {selected.maxOutput?.toLocaleString("ja-JP") ?? "取得できません"}
            。取得できない値には初期値が入ります。モデルの仕様を確認して修正してください。
          </p>
        )}
        <label className="field">
          課金特性
          <select
            name="billing"
            aria-describedby={`${helpId}-hint-billing`}
            defaultValue={value?.billingClass ?? "Unknown"}
          >
            <option value="Unknown">料金不明</option>
            <option value="Paid">有料</option>
            <option value="VerifiedNoCharge">自己管理・無課金を確認済み</option>
          </select>
        </label>
        <p id={`${helpId}-hint-billing`} className="hint">
          この接続先での料金の確認状況です。「料金不明」は無課金という意味ではありません。金額による利用上限は、予算画面で別に選択します。
        </p>
        <label className="field">
          メモ・参照元（任意・1,000バイト以内）
          <textarea
            name="source"
            rows={2}
            defaultValue={value?.source ?? ""}
            aria-describedby={`${helpId}-hint-source ${helpId}-source`}
            maxLength={1000}
          />
        </label>
        <p className="hint">
          登録後に料金・能力と予算を設定してください。モデル登録だけでは会話を開始しません。
        </p>
        <p id={`${helpId}-hint-source`} className="hint">
          モデルの仕様書のURLや、確認した内容を残す任意のメモです。空欄でも登録できます。
        </p>
        {fieldError("source")}
        <button className="primary" disabled={!connectionId || busy || loading}>
          {value ? "変更を保存" : "モデルを登録する"}
        </button>
      </fieldset>
    </form>
  );
}
