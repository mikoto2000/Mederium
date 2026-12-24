import { useEffect, useState } from "react";
import {
  EvaluationRetryLimits,
  evaluationStopText,
} from "./EvaluationRetryLimits.js";
import { ComparisonEvaluationControls } from "./ComparisonEvaluationControls.js";
import type {
  Catalog,
  ResourceApplicationService,
  SelectedEvaluationPreview,
  SelectedEvaluationRun,
} from "./resourceApplication.js";

const stateText = {
  running: "評価中",
  stopping: "停止を受け付けました",
  completed: "完了",
  stopped: "手動停止",
  budget: "上限で停止",
  anomaly: "異常で停止",
  interrupted: "中断",
  missing: "確定結果に欠測",
  storageFailed: "結果を保存できませんでした",
};

const problemText: Record<string, string> = {
  EvaluationPriceEvidenceRequired:
    "この接続には確認可能な費用上限がありません。",
  ApproveRoute: "接続設定で送信経路を確認してください。",
  RegisterCredential: "接続設定で認証を準備してください。",
  CheckResponse: "接続設定で応答確認を済ませてください。",
  EnableSending: "設定で通常の送信を有効にしてください。",
  EvaluationConfirmationChanged:
    "設定が変更されました。条件を確認し直してください。",
  EvaluationAlreadyRunning: "ほかの評価を実行中です。",
  EvaluationUnavailable: "現在は評価を開始できません。",
};

function formatDuration(seconds: number) {
  return [
    [Math.floor(seconds / 86400), "日"],
    [Math.floor(seconds / 3600) % 24, "時間"],
    [Math.floor(seconds / 60) % 60, "分"],
    [seconds % 60, "秒"],
  ]
    .filter(([value]) => value !== 0)
    .map(([value, unit]) => value + String(unit))
    .join("");
}

export function SelectedEvaluationPanel({
  service,
  catalog,
}: {
  service: ResourceApplicationService;
  catalog: Catalog;
}) {
  const [open, setOpen] = useState(false);
  const [comparison, setComparison] = useState(false);
  return (
    <section className="settings-card">
      <h3>
        <button
          type="button"
          aria-expanded={open}
          aria-controls="selected-evaluation-content"
          onClick={() => setOpen(!open)}
        >
          設定済みの箱庭で評価
        </button>
      </h3>
      {open && (
        <div id="selected-evaluation-content">
          <label>
            評価方法
            <select
              value={comparison ? "comparison" : "single"}
              onChange={(event) =>
                setComparison(event.target.value === "comparison")
              }
            >
              <option value="single">単一住人の評価</option>
              <option value="comparison">2条件の比較評価</option>
            </select>
          </label>
          {comparison ? (
            <ComparisonEvaluationControls service={service} catalog={catalog} />
          ) : (
            <Controls service={service} catalog={catalog} />
          )}
        </div>
      )}
    </section>
  );
}

function Controls({
  service,
  catalog,
}: {
  service: ResourceApplicationService;
  catalog: Catalog;
}) {
  const [residentId, setResidentId] = useState("");
  const [profileId, setProfileId] = useState("");
  const [target, setTarget] = useState("2");
  const [preview, setPreview] = useState<SelectedEvaluationPreview | null>(
    null,
  );
  const [confirmedUnmetered, setConfirmedUnmetered] = useState(false);
  const [run, setRun] = useState<SelectedEvaluationRun | null>(null);
  const [loaded, setLoaded] = useState(false);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");
  const active = run?.state === "running" || run?.state === "stopping";
  const { world, place } = catalog;
  const selectedResident = catalog.agents.some(
    (entry) => entry.id === residentId,
  )
    ? residentId
    : "";
  const selectedProfile = catalog.profiles.some(
    (entry) => entry.id === profileId,
  )
    ? profileId
    : "";
  const selection =
    world &&
    place &&
    selectedResident &&
    selectedProfile &&
    /^[1-9]\d{0,2}$/.test(target) &&
    Number(target) <= 100
      ? {
          worldId: world.id,
          placeId: place.id,
          residentId: selectedResident,
          profileId: selectedProfile,
          maxTurns: Number(target),
        }
      : null;

  useEffect(() => {
    if (loaded && !active) return;
    let cancelled = false;
    let timer: number | undefined;
    async function poll() {
      try {
        const status = await service.selectedEvaluationStatus();
        if (cancelled) return;
        setRun(status);
        setLoaded(true);
        if (status?.state === "running" || status?.state === "stopping") {
          timer = window.setTimeout(() => void poll(), 300);
        }
      } catch {
        if (!cancelled) setError("評価の状態を読み込めませんでした。");
      }
    }
    void poll();
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [active, loaded, service]);

  function clearPreview() {
    setPreview(null);
    setConfirmedUnmetered(false);
    setError("");
  }

  async function action(kind: "preview" | "start" | "stop") {
    if (pending || (kind !== "stop" && !selection)) return;
    setPending(true);
    setError("");
    try {
      if (kind === "preview" && selection) {
        setConfirmedUnmetered(false);
        setPreview(await service.previewSelectedEvaluation(selection));
      } else if (
        kind === "start" &&
        selection &&
        preview &&
        confirmedUnmetered
      ) {
        setRun(
          await service.startSelectedEvaluation(
            selection,
            preview.confirmation,
            confirmedUnmetered,
          ),
        );
        clearPreview();
      } else if (kind === "stop") {
        setRun(await service.stopSelectedEvaluation());
      }
    } catch (failure) {
      if (failure === "EvaluationConfirmationChanged") clearPreview();
      setError(problemText[String(failure)] ?? "評価を操作できませんでした。");
    } finally {
      setPending(false);
    }
  }

  return (
    <div>
      {error && <p role="alert">{error}</p>}
      {!active && world && place && (
        <fieldset disabled={pending || !loaded}>
          <legend>評価条件</legend>
          <p>
            世界 {world.name} · 場 {place.name}
          </p>
          <label>
            住人
            <select
              value={selectedResident}
              onChange={(event) => {
                setResidentId(event.target.value);
                clearPreview();
              }}
            >
              <option value="">住人を選ぶ</option>
              {catalog.agents.map((agent) => (
                <option key={agent.id} value={agent.id}>
                  {agent.name}
                </option>
              ))}
            </select>
          </label>
          <label>
            モデル
            <select
              value={selectedProfile}
              onChange={(event) => {
                setProfileId(event.target.value);
                clearPreview();
              }}
            >
              <option value="">モデルを選ぶ</option>
              {catalog.profiles.map((profile) => (
                <option key={profile.id} value={profile.id}>
                  {profile.modelId} ·{" "}
                  {
                    catalog.connections.find(
                      (entry) => entry.id === profile.connectionId,
                    )?.name
                  }
                </option>
              ))}
            </select>
          </label>
          <label>
            正常ターン数
            <input
              type="number"
              min={1}
              max={100}
              value={target}
              onChange={(event) => {
                setTarget(event.target.value);
                clearPreview();
              }}
            />
          </label>
          <button
            type="button"
            disabled={!selection}
            onClick={() => void action("preview")}
          >
            条件を確認
          </button>
        </fieldset>
      )}
      {!active && (!world || !place) && (
        <p>評価する世界と場を登録してください。</p>
      )}
      {preview && !active && (
        <div>
          <dl>
            <dt>世界 {preview.plan.definitions.world.name}</dt>
            <dd>{preview.plan.definitions.world.markdown}</dd>
            <dt>場 {preview.plan.definitions.place.name}</dt>
            <dd>{preview.plan.definitions.place.markdown}</dd>
            <dt>SOUL {preview.plan.definitions.resident.name}</dt>
            <dd>{preview.plan.definitions.resident.markdown}</dd>
            <dt>モデルと送信先</dt>
            <dd>
              {preview.plan.model.name} · {preview.plan.model.adapter} ·{" "}
              <code>{preview.plan.model.destination}</code>
            </dd>
            <dt>生成タイムアウト</dt>
            <dd>{preview.plan.model.generationTimeoutSeconds}秒</dd>
            <dt>送信内容</dt>
            <dd>{preview.dataScope.join("、")}</dd>
            <dt>上限</dt>
            <dd>
              {preview.plan.maxTurns}ターン · {preview.plan.requestLimit}要求 ·{" "}
              {preview.plan.tokenLimit} tokens
            </dd>
            <EvaluationRetryLimits policy={preview.plan.retryPolicy} />
            <dt>ターン間隔と試行期限</dt>
            <dd>
              {formatDuration(preview.plan.turnIntervalSeconds)}間隔 · 開始から
              {formatDuration(preview.plan.deadlineSeconds)}
            </dd>
            <dt>費用上限</dt>
            <dd>
              {preview.plan.costCeiling.amountMicros === 0
                ? "0（自己管理・非課金の場合）"
                : "算定不可"}
            </dd>
            <dt>保存先</dt>
            <dd>
              <code>{preview.storageRoot}</code>
            </dd>
          </dl>
          {preview.problem ? (
            <p role="alert">
              {problemText[preview.problem] ??
                "モデルと接続の設定を確認してください。"}
            </p>
          ) : (
            <label>
              <input
                type="checkbox"
                checked={confirmedUnmetered}
                disabled={pending}
                onChange={(event) =>
                  setConfirmedUnmetered(event.target.checked)
                }
              />
              この自己管理接続と転送先で課金されないことを確認しました
            </label>
          )}
          <button type="button" disabled={pending} onClick={clearPreview}>
            取消
          </button>
          <button
            type="button"
            disabled={
              pending || !selection || !!preview.problem || !confirmedUnmetered
            }
            onClick={() => void action("start")}
          >
            この条件で評価を開始
          </button>
        </div>
      )}
      {active && (
        <button
          type="button"
          disabled={pending || run?.state === "stopping"}
          onClick={() => void action("stop")}
        >
          選択評価を停止
        </button>
      )}
      {run && (
        <>
          <p role="status">
            {evaluationStopText(run.stopReason) ?? stateText[run.state]} · 確定{" "}
            {run.turns.length}/{run.maxTurns}
            ターン
          </p>
          {run.turns.length > 0 && (
            <ol aria-label="選択評価の確定ターン">
              {run.turns.map((turn) => (
                <li key={turn.number}>
                  {turn.outcome === "silent" ? "沈黙" : turn.speech}
                  {turn.activity && <p>公開行動　{turn.activity}</p>}
                </li>
              ))}
            </ol>
          )}
          {!active && (
            <p>
              保存先 <code>{run.resultPath ?? run.directory}</code>
            </p>
          )}
        </>
      )}
    </div>
  );
}
