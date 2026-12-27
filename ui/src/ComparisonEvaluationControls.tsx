import { useEffect, useRef, useState } from "react";
import { ComparisonDefinitionBody } from "./ComparisonDefinitionBody.js";
import { evaluationSizeProblem } from "./evaluationDefinitionSize.js";
import {
  EvaluationRetryLimits,
  evaluationStopText,
} from "./EvaluationRetryLimits.js";
import type {
  Catalog,
  ComparisonEvaluationImport,
  ComparisonEvaluationPreview,
  ComparisonEvaluationRun,
  ComparisonEvaluationSelection,
  EvaluationDefinition,
  ResourceApplicationService,
} from "./resourceApplication.js";

const scopes = ["world", "place"] as const;
const conditions = ["A", "B"] as const;
const fields = { world: "WORLD", place: "PLACE" };
const status = {
  unstarted: "未開始",
  unconfirmed: "終了を確認できません",
  running: "評価中",
  stopping: "停止処理中",
  completed: "完了",
  stopped: "手動停止",
  interrupted: "中断",
  budget: "上限で停止",
  missing: "欠測",
  anomaly: "異常で停止",
  storageFailed: "保存を確認できません",
};
const problems: Record<string, string> = {
  InvalidInput: "定義、宣言した差分、反復数とターン数を確認してください。",
  EvaluationConfirmationChanged:
    "設定が変更されました。条件を確認し直してください。",
  EvaluationPriceEvidenceRequired:
    "この接続には確認可能な費用上限がありません。",
  EvaluationLocalCountingRequired:
    "ローカルで入力長を測定するモデルを選んでください。",
  EvaluationWorldBudgetRequired:
    "世界トークン予算に計上するモデルを選んでください。",
  EvaluationComparisonUnresolved:
    "先行する比較の終了を確認できないため、開始できません。",
  EvaluationAlreadyRunning: "ほかの評価を実行中です。",
  EvaluationUnavailable: "現在は評価を開始できません。",
  ApproveRoute: "接続設定で送信経路を確認してください。",
  RegisterCredential: "接続設定で認証を準備してください。",
  CheckResponse: "接続設定で応答確認を済ませてください。",
  EnableSending: "設定で通常の送信を有効にしてください。",
};

const planFields: Record<string, string> = {
  plan: "計画ファイル",
  model: "登録モデル",
  "model.connectionId": "登録接続 ID",
  "model.modelId": "モデル ID",
  "model.destination": "送信先",
  "model.adapter": "API 形式",
  "model.contextLimit": "文脈上限",
  "model.maxOutput": "出力上限",
  "model.generationTimeoutSeconds": "生成タイムアウト",
  "expectedLimits.totalRequests": "比較全体の要求数",
  "expectedLimits.totalTokens": "比較全体のトークン上限",
  "expectedLimits.deadlineSeconds": "比較全体の製品期限",
  "expectedLimits.costCeiling": "費用上限",
  plannedEndAt: "運用上の終了予定",
  "A.world": "条件 A の WORLD",
  "A.place": "条件 A の PLACE",
  "B.world": "条件 B の WORLD",
  "B.place": "条件 B の PLACE",
  "residents[0].soul": "住人 1 の SOUL",
  "residents[1].soul": "住人 2 の SOUL",
  "residents[2].soul": "住人 3 の SOUL",
};
const planErrors: Record<string, string> = {
  Missing: "ファイルが見つかりません。",
  UnsafeOrUnreadable: "安全なローカルファイルとして開けません。",
  UnknownVersion: "種類または版に対応していません。",
  InvalidFormat: "必須項目、値の型、重複項目や未対応の項目を確認してください。",
  InvalidUtf8: "UTF-8 で保存してください。",
  TooLarge:
    "読込上限を超えています。計画は 64 KiB、定義本文は各 1 MiB までです。",
  InvalidDigest: "照合値は小文字の SHA-256（64 桁）で指定してください。",
  DigestMismatch: "本文と照合値が一致しません。",
  UnsafeReference: "計画フォルダー内の相対パスで指定してください。",
  InvalidDefinition: "名前と本文を確認してください。",
  InvalidTimestamp: "タイムゾーン付きの日時を指定してください。",
  InvalidDestination:
    "認証情報やクエリを含まない API ベース URL を指定してください。",
  InvalidCost: "費用上限には 0 を指定してください。",
  ModelUnavailable: "指定された登録モデルまたはモデル設定を利用できません。",
  InvalidSelection: problems.InvalidInput,
  PreviewUnavailable: "現在の設定からプレビューを作成できません。",
  Expired: "計画ファイルを読み込み直してください。",
  DraftChanged:
    "確認した実効定義と一致しません。計画ファイルを読み込み直してください。",
};

function planError(failure: unknown): string | undefined {
  if (typeof failure !== "string") return;
  const [prefix, field, reason] = failure.split(":");
  if (
    prefix === "ComparisonImport" &&
    Object.hasOwn(planFields, field) &&
    Object.hasOwn(planErrors, reason)
  ) {
    return planFields[field] + " — " + planErrors[reason];
  }
}

function blank(): EvaluationDefinition {
  return { name: "", markdown: "" };
}

function initialDraft(): ComparisonEvaluationSelection {
  return {
    formatVersion: 1,
    conditions: [
      { world: blank(), place: blank() },
      { world: blank(), place: blank() },
    ],
    residents: [
      { residentKey: "resident-1", soul: blank() },
      { residentKey: "resident-2", soul: blank() },
      { residentKey: "resident-3", soul: blank() },
    ],
    differences: ["place"],
    profileId: "",
    repetitions: 1,
    maxTurns: 2,
    turnIntervalSeconds: 1,
  };
}

function DefinitionEditor({
  title,
  value,
  change,
}: {
  title: string;
  value: EvaluationDefinition;
  change(value: EvaluationDefinition): void;
}) {
  return (
    <fieldset>
      <legend>{title}</legend>
      <label>
        {title} の名前
        <input
          maxLength={100}
          value={value.name}
          onChange={(e) => change({ ...value, name: e.target.value })}
        />
      </label>
      <ComparisonDefinitionBody
        title={title}
        markdown={value.markdown}
        change={(markdown) => change({ ...value, markdown })}
      />
    </fieldset>
  );
}

export function ComparisonEvaluationControls({
  service,
  catalog,
}: {
  service: ResourceApplicationService;
  catalog: Catalog;
}) {
  const [draft, setDraft] = useState(initialDraft);
  const [preview, setPreview] = useState<ComparisonEvaluationPreview | null>(
    null,
  );
  const [imported, setImported] = useState<Omit<
    ComparisonEvaluationImport,
    "preview"
  > | null>(null);
  const requestVersion = useRef(0);
  const [run, setRun] = useState<ComparisonEvaluationRun | null>(null);
  const [approved, setApproved] = useState(false);
  const [pending, setPending] = useState(false);
  const [loaded, setLoaded] = useState(false);
  const [error, setError] = useState("");
  const active = run?.state === "running" || run?.state === "stopping";
  const blocked = run?.state === "unconfirmed";
  const mismatches = imported?.mismatches ?? [];
  const canApprove = preview && !preview.problem && mismatches.length === 0;
  const latestEnd =
    imported && preview
      ? new Date(Date.now() + preview.plan.total.deadlineSeconds * 1_000)
      : null;

  useEffect(() => {
    setPending(false);
    setPreview(null);
    setApproved(false);
    setImported(null);
    return () => {
      requestVersion.current += 1;
    };
  }, [service]);

  useEffect(() => {
    if (loaded && !active) return;
    let disposed = false;
    let timer: number | undefined;
    async function refresh() {
      try {
        const current = await service.comparisonEvaluationStatus();
        if (disposed) return;
        setRun(current);
        setLoaded(true);
        if (current?.state === "running" || current?.state === "stopping") {
          timer = window.setTimeout(() => void refresh(), 300);
        }
      } catch {
        if (!disposed) setError("比較評価の状態を読み込めませんでした。");
      }
    }
    void refresh();
    return () => {
      disposed = true;
      window.clearTimeout(timer);
    };
  }, [active, loaded, service]);

  function clearConfirmation() {
    setPreview(null);
    setApproved(false);
  }
  function edit(value: ComparisonEvaluationSelection) {
    setDraft(value);
    clearConfirmation();
    setError("");
  }
  function copyCatalog() {
    if (!catalog.world || !catalog.place || catalog.agents.length !== 3) return;
    const copy = ({ name, markdown }: EvaluationDefinition) => ({
      name,
      markdown,
    });
    const condition = {
      world: copy(catalog.world),
      place: copy(catalog.place),
    };
    const [first, second, third] = catalog.agents;
    edit({
      ...draft,
      conditions: [condition, condition],
      residents: [
        { ...draft.residents[0], soul: copy(first) },
        { ...draft.residents[1], soul: copy(second) },
        { ...draft.residents[2], soul: copy(third) },
      ],
    });
  }
  function applyImportedPreview(result: ComparisonEvaluationImport) {
    const { preview: confirmed, ...details } = result;
    setDraft(confirmed.plan.definition);
    setImported(details);
    setPreview(confirmed);
  }

  async function action(kind: "import" | "preview" | "start" | "stop") {
    if (pending) return;
    const version = ++requestVersion.current;
    const current = () => version === requestVersion.current;
    setPending(true);
    setError("");
    if (kind === "import" || kind === "preview") clearConfirmation();
    try {
      if (kind === "import") {
        const result = await service.importComparisonEvaluationPlan();
        if (current() && result) applyImportedPreview(result);
      } else if (kind === "preview") {
        if (imported) {
          const result = await service.recheckComparisonEvaluationPlan(
            imported.importId,
            draft,
          );
          if (current()) applyImportedPreview(result);
        } else {
          const result = await service.previewComparisonEvaluation(draft);
          if (current()) setPreview(result);
        }
      } else if (kind === "start" && preview && canApprove && approved) {
        const started = await service.startComparisonEvaluation(
          draft,
          preview.confirmation,
          approved,
        );
        if (current()) {
          setRun(started);
          clearConfirmation();
        }
      } else if (kind === "stop") {
        const stopped = await service.stopComparisonEvaluation();
        if (current()) setRun(stopped);
      }
    } catch (failure) {
      if (!current()) return;
      if (failure === "EvaluationConfirmationChanged") clearConfirmation();
      setError(
        evaluationSizeProblem(failure) ??
          planError(failure) ??
          problems[String(failure)] ??
          "比較評価を操作できませんでした。",
      );
    } finally {
      if (current()) setPending(false);
    }
  }

  return (
    <div>
      {error && <p role="alert">{error}</p>}
      {!active && !blocked && (
        <fieldset disabled={pending || !loaded} aria-label="比較計画ファイル">
          <button type="button" onClick={() => void action("import")}>
            計画ファイルを読み込む
          </button>
          {imported && (
            <button
              type="button"
              onClick={() => {
                setImported(null);
                clearConfirmation();
                setError("");
              }}
            >
              手入力として編集
            </button>
          )}
        </fieldset>
      )}
      {!active && !blocked && (
        <fieldset disabled={pending || !loaded || !!imported}>
          <legend>比較評価の定義</legend>
          {catalog.world && catalog.place && catalog.agents.length === 3 && (
            <button type="button" onClick={copyCatalog}>
              現在の定義を転記
            </button>
          )}
          {conditions.map((condition, index) => (
            <details key={condition}>
              <summary>条件 {condition} の世界と場</summary>
              {scopes.map((field) => (
                <DefinitionEditor
                  key={field}
                  title={condition + " " + fields[field]}
                  value={draft.conditions[index][field]}
                  change={(value) => {
                    const next = [
                      ...draft.conditions,
                    ] as ComparisonEvaluationSelection["conditions"];
                    next[index] = { ...next[index], [field]: value };
                    edit({ ...draft, conditions: next });
                  }}
                />
              ))}
            </details>
          ))}
          <fieldset>
            <legend>条件間で変える定義</legend>
            {scopes.map((field) => (
              <label key={field}>
                <input
                  type="checkbox"
                  checked={draft.differences.includes(field)}
                  onChange={(event) => {
                    const differences = event.target.checked
                      ? [...draft.differences, field]
                      : draft.differences.filter((entry) => entry !== field);
                    edit({ ...draft, differences });
                  }}
                />
                {fields[field]}
              </label>
            ))}
          </fieldset>
          <details>
            <summary>共通の3住人</summary>
            {draft.residents.map((resident, index) => (
              <DefinitionEditor
                key={resident.residentKey}
                title={"住人 " + (index + 1) + " SOUL"}
                value={resident.soul}
                change={(soul) => {
                  const residents = [
                    ...draft.residents,
                  ] as ComparisonEvaluationSelection["residents"];
                  residents[index] = { ...resident, soul };
                  edit({ ...draft, residents });
                }}
              />
            ))}
          </details>
          <label>
            比較で使う共通モデル
            <select
              value={draft.profileId}
              onChange={(event) =>
                edit({ ...draft, profileId: event.target.value })
              }
            >
              <option value="">モデルを選ぶ</option>
              {catalog.profiles.map((profile) => (
                <option key={profile.id} value={profile.id}>
                  {profile.modelId}
                </option>
              ))}
            </select>
          </label>
          <label>
            条件ごとの反復
            <select
              value={draft.repetitions}
              onChange={(event) =>
                edit({ ...draft, repetitions: Number(event.target.value) })
              }
            >
              <option value={1}>1回</option>
              <option value={2}>2回</option>
            </select>
          </label>
          <label>
            各試行の正常ターン数
            <input
              type="number"
              min={1}
              max={100}
              value={draft.maxTurns}
              onChange={(event) =>
                edit({ ...draft, maxTurns: Number(event.target.value) })
              }
            />
          </label>
          <label>
            ターン間隔（秒）
            <input
              type="number"
              min={1}
              max={86400}
              value={draft.turnIntervalSeconds}
              onChange={(event) =>
                edit({
                  ...draft,
                  turnIntervalSeconds: Number(event.target.value),
                })
              }
            />
          </label>
          <button
            type="button"
            hidden={!!imported}
            disabled={!draft.profileId}
            onClick={() => void action("preview")}
          >
            比較条件を確認
          </button>
        </fieldset>
      )}
      {imported && !active && !blocked && (
        <button
          type="button"
          disabled={pending || !loaded}
          onClick={() => void action("preview")}
        >
          取込条件を再確認
        </button>
      )}
      {preview && !active && !blocked && (
        <section aria-label="比較の開始確認">
          <dl>
            <dt>実行順と正常ターン数</dt>
            <dd>
              {preview.plan.order
                .map(({ condition, repetition }) => condition + repetition)
                .join(" → ")}{" "}
              · 各{preview.plan.definition.maxTurns}ターン
            </dd>
            <dt>共通モデルと送信先</dt>
            <dd>
              {preview.plan.model.name} · {preview.plan.model.adapter} ·{" "}
              <code>{preview.plan.model.destination}</code>
            </dd>
            <dt>宣言した条件差分</dt>
            <dd>
              {preview.plan.definition.differences
                .map((field) => fields[field])
                .join("、")}
            </dd>
            <dt>用途別の推論設定</dt>
            <dd>
              判断 {preview.plan.reasoning.decision} · 発話{" "}
              {preview.plan.reasoning.utterance} · 記憶{" "}
              {preview.plan.reasoning.summary}
            </dd>
            <dt>入力の計数方式</dt>
            <dd>
              {preview.plan.measurementMethod === "LocalApproximation"
                ? "ローカル概算"
                : "比較に利用できる方式なし"}
            </dd>
            <dt>モデルの上限</dt>
            <dd>
              文脈 {preview.plan.model.contextLimit} tokens · 出力{" "}
              {preview.plan.model.maxOutput} tokens · 生成タイムアウト{" "}
              {preview.plan.model.generationTimeoutSeconds}秒
            </dd>
            <dt>確認した版</dt>
            <dd>
              モデル {preview.plan.model.revision} · 接続{" "}
              {preview.plan.model.connectionRevision} · 契約{" "}
              {preview.plan.model.contractRevision} · 定義{" "}
              <code>{preview.plan.definitionId}</code>
            </dd>
            <dt>送信内容</dt>
            <dd>{preview.dataScope.join("、")}</dd>
            <dt>試行の上限</dt>
            <dd>
              準備 {preview.plan.perTrial.preparationRequests} · ターン{" "}
              {preview.plan.perTrial.turnRequests} · 記憶{" "}
              {preview.plan.perTrial.memoryRequests} 要求。
              {preview.plan.perTrial.tokens} tokens ·{" "}
              {preview.plan.perTrial.deadlineSeconds}秒
            </dd>
            <EvaluationRetryLimits policy={preview.plan.retryPolicy} />
            <dt>比較全体の上限</dt>
            <dd>
              {preview.plan.total.requests} 要求 · {preview.plan.total.tokens}{" "}
              tokens · {preview.plan.total.deadlineSeconds}秒
            </dd>
            {imported && latestEnd && (
              <>
                <dt>運用上の終了予定</dt>
                <dd>
                  <time dateTime={imported.plannedEndAt}>
                    {imported.plannedEndAt}
                  </time>
                  。自動停止には製品期限を使います。
                  {latestEnd.getTime() > imported.plannedEndUtcMs && (
                    <p>
                      今開始した場合、上限まで実行すると予定の終了時刻を過ぎます
                      （最長 {latestEnd.toLocaleString("ja-JP")}）。
                    </p>
                  )}
                </dd>
              </>
            )}
            <dt>成果物</dt>
            <dd>
              実効定義と、発話・行動・参加・退出・沈黙の公開イベントを保存。{" "}
              <code>{preview.storageRoot}</code>
            </dd>
            <dt>費用上限</dt>
            <dd>
              {preview.plan.costCeiling === 0
                ? "0（自己管理・非課金の場合）"
                : "算定不可"}
            </dd>
          </dl>
          <details>
            <summary>実効の WORLD・PLACE・SOUL</summary>
            {preview.plan.definition.conditions.map((entry, index) => (
              <div key={conditions[index]}>
                <h4>条件 {conditions[index]}</h4>
                {scopes.map((field) => (
                  <p key={field}>
                    {entry[field].name} · {entry[field].markdown}
                  </p>
                ))}
              </div>
            ))}
            {preview.plan.definition.residents.map(({ residentKey, soul }) => (
              <p key={residentKey}>
                {soul.name} · {soul.markdown}
              </p>
            ))}
          </details>
          {mismatches.length > 0 && (
            <div role="alert">
              <p>計画の期待値と現在の条件が一致しません。</p>
              <ul>
                {mismatches.map(({ field, expected, actual }) => (
                  <li key={field}>
                    {planFields[field]}
                    {expected !== null && (
                      <>
                        （計画 {expected}、実効 {actual ?? "算定不可"}）
                      </>
                    )}
                  </li>
                ))}
              </ul>
            </div>
          )}
          {preview.problem && (
            <p role="alert">
              {problems[preview.problem] ??
                "モデルと接続の設定を確認してください。"}
            </p>
          )}
          {canApprove && (
            <label>
              <input
                type="checkbox"
                disabled={pending}
                checked={approved}
                onChange={(event) => setApproved(event.target.checked)}
              />
              この自己管理接続と転送先で課金されないことを確認しました
            </label>
          )}
          <button type="button" disabled={pending} onClick={clearConfirmation}>
            取消
          </button>
          <button
            type="button"
            disabled={pending || !canApprove || !approved}
            onClick={() => void action("start")}
          >
            この条件で比較評価を開始
          </button>
        </section>
      )}
      {active && (
        <button
          type="button"
          disabled={pending || run?.state === "stopping"}
          onClick={() => void action("stop")}
        >
          比較評価を停止
        </button>
      )}
      {run && (
        <div>
          <p role="status">
            {evaluationStopText(run.stopReason) ?? status[run.state]}
          </p>
          {run.trials.length > 0 && (
            <ol aria-label="比較試行">
              {run.trials.map((trial) => (
                <li key={trial.trialId}>
                  {trial.condition}
                  {trial.repetition} · {status[trial.state]} ·{" "}
                  {trial.normalTurns}/{trial.maxTurns}ターン
                </li>
              ))}
            </ol>
          )}
          {!active && (
            <p>
              保存先 <code>{run.resultPath ?? run.directory}</code>
            </p>
          )}
        </div>
      )}
    </div>
  );
}
