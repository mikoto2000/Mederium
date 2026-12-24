import { useEffect, useRef, useState } from "react";
import type {
  LocalEvaluationView,
  ResourceApplicationService,
} from "./resourceApplication.js";

const stateText = {
  running: "評価中",
  stopping: "停止を受け付けました",
  completed: "固定2ターン完了",
  stopped: "ターン境界で停止しました",
  interrupted: "評価は中断されました",
  storageFailed: "結果を保存できませんでした",
};

export function LocalEvaluationPanel({
  service,
}: {
  service: ResourceApplicationService;
}) {
  const [open, setOpen] = useState(false);
  return (
    <section className="settings-card local-evaluation">
      <h3>
        <button
          type="button"
          aria-expanded={open}
          aria-controls="local-evaluation-content"
          onClick={() => setOpen((shown) => !shown)}
        >
          合成評価
        </button>
      </h3>
      {open && <EvaluationControls service={service} />}
    </section>
  );
}

function EvaluationControls({
  service,
}: {
  service: ResourceApplicationService;
}) {
  const [view, setView] = useState<LocalEvaluationView | null>(null);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");
  const [reload, setReload] = useState(0);
  const revision = useRef(0);
  const inFlight = useRef(false);
  const run = view?.run;
  const active = run?.state === "running" || run?.state === "stopping";

  useEffect(() => {
    let cancelled = false;
    let timer: number | undefined;
    const poll = async () => {
      const issued = revision.current;
      try {
        const next = await service.localEvaluationStatus();
        if (cancelled || issued !== revision.current) return;
        setView(next);
        setError("");
        if (next.run?.state === "running" || next.run?.state === "stopping") {
          timer = window.setTimeout(() => void poll(), 150);
        }
      } catch {
        if (!cancelled && issued === revision.current) {
          setError("合成評価の状態を読み込めませんでした。");
        }
      }
    };
    if (view === null || active || reload > 0) void poll();
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [service, view === null, active, reload]);

  async function change(start: boolean) {
    if (inFlight.current) return;
    inFlight.current = true;
    ++revision.current;
    setPending(true);
    setError("");
    try {
      const next = start
        ? await service.startLocalEvaluation()
        : await service.stopLocalEvaluation();
      setView(next);
      setReload((attempt) => attempt + 1);
    } catch (failure) {
      setError(
        failure === "EvaluationAlreadyRunning"
          ? "合成評価が実行中です。"
          : start
            ? "評価を開始できませんでした。保存先を確認してください。"
            : "停止を要求できませんでした。",
      );
    } finally {
      inFlight.current = false;
      setPending(false);
    }
  }

  return (
    <div id="local-evaluation-content">
      {error && (
        <>
          <p role="alert" className="error">
            {error}
          </p>
          <button
            type="button"
            onClick={() => setReload((attempt) => attempt + 1)}
          >
            評価の状態を読み直す
          </button>
        </>
      )}
      {view ? (
        <>
          <p>
            {view.fixture} · {view.resident} · 固定の模擬応答 · 最大
            {view.maxTurns}ターン
          </p>
          <p>
            費用 {view.cost} · 送信先 {view.destination ?? "なし"}
          </p>
          <p>
            保存先 <code>{view.storageRoot}</code>
          </p>
          {active ? (
            <button
              type="button"
              disabled={pending || run?.state === "stopping"}
              onClick={() => void change(false)}
            >
              評価を停止
            </button>
          ) : (
            <button
              type="button"
              disabled={pending}
              onClick={() => void change(true)}
            >
              評価を開始
            </button>
          )}
          {run && (
            <>
              <p role="status">
                {stateText[run.state]} · 確定 {run.turns.length}/{view.maxTurns}
                ターン
              </p>
              {run.turns.length > 0 && (
                <ol aria-label="確定したターン">
                  {run.turns.map((turn) => (
                    <li key={turn.number}>
                      <strong>ターン {turn.number}</strong>
                      <p>{turn.outcome === "silent" ? "沈黙" : turn.speech}</p>
                      <p>公開行動　{turn.activity}</p>
                    </li>
                  ))}
                </ol>
              )}
              {run.resultPath && (
                <p>
                  結果ファイル <code>{run.resultPath}</code>
                </p>
              )}
              {!active && !run.resultPath && (
                <p>
                  試行フォルダー <code>{run.directory}</code>
                </p>
              )}
            </>
          )}
        </>
      ) : (
        !error && <p role="status">評価条件を読み込んでいます…</p>
      )}
    </div>
  );
}
