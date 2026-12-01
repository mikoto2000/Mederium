import { useEffect, useRef, useState } from "react";
import type {
  InspectorAgent,
  InspectorDetail,
  InspectorService,
  InspectorStepDetail,
} from "./inspector.js";

export function MemoryInspector({ service }: { service: InspectorService }) {
  const [agents, setAgents] = useState<InspectorAgent[]>([]);
  const [detail, setDetail] = useState<InspectorDetail | null>(null);
  const [step, setStep] = useState<InspectorStepDetail | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [cursor, setCursor] = useState({
    jobId: null as string | null,
    sourceAfter: null as number | null,
    experienceAfter: 0,
  });
  const sequence = useRef(0);
  const stepSequence = useRef(0);
  async function load(
    agentId: string,
    jobId: string | null = null,
    sourceAfter: number | null = null,
    experienceAfter = 0,
  ) {
    const request = ++sequence.current;
    stepSequence.current++;
    setBusy(true);
    setError("");
    setStep(null);
    try {
      const value = await service.detail(
        agentId,
        jobId,
        sourceAfter,
        experienceAfter,
      );
      if (request === sequence.current) {
        setDetail(value);
        setCursor({ jobId: value.selectedJobId, sourceAfter, experienceAfter });
      }
    } catch {
      if (request === sequence.current)
        setError(
          "DEV専用データを読み込めません。保存先とデータの準備を確認してください。",
        );
    } finally {
      if (request === sequence.current) setBusy(false);
    }
  }
  async function loadStep(id: string) {
    const request = ++stepSequence.current;
    setBusy(true);
    setError("");
    try {
      const value = await service.step(id);
      if (request === stepSequence.current) setStep(value);
    } catch {
      if (request === stepSequence.current)
        setError("段階の記録を読み込めません。");
    } finally {
      if (request === stepSequence.current) setBusy(false);
    }
  }
  useEffect(() => {
    let mounted = true;
    void service
      .agents()
      .then((value) => {
        if (mounted) {
          setAgents(value);
          if (value[0]) void load(value[0].id);
        }
      })
      .catch(() => {
        if (mounted)
          setError(
            "DEV専用データがありません。検証用データベースを準備してください。",
          );
      });
    return () => {
      mounted = false;
      sequence.current++;
      stepSequence.current++;
    };
  }, [service]);
  return (
    <main className="inspector-shell">
      <header className="card">
        <div className="eyebrow">DEV · 読み取り専用 · 専用保存先</div>
        <h1>Memory Inspector</h1>
        <p>保存された人格・経験・要約・処理経過を確認します。</p>
        <label className="field">
          対象の人格
          <select
            value={detail?.agentId ?? ""}
            disabled={busy || agents.length === 0}
            onChange={(event) => void load(event.target.value)}
          >
            <option value="" disabled>
              人格を選択
            </option>
            {agents.map((agent) => (
              <option key={agent.id} value={agent.id}>
                {agent.name}
              </option>
            ))}
          </select>
        </label>
        {detail && (
          <button
            disabled={busy}
            onClick={() =>
              void load(
                detail.agentId,
                cursor.jobId,
                cursor.sourceAfter,
                cursor.experienceAfter,
              )
            }
          >
            記録を再読込
          </button>
        )}
      </header>
      {error && (
        <p role="alert" className="card">
          {error}
        </p>
      )}
      {busy && <p role="status">記録を読み込んでいます…</p>}
      {detail && (
        <>
          <section className="card">
            <h2>{detail.name}の保存状態</h2>
            <p>
              持続力評価 {detail.assessmentState} / 記録上の状態{" "}
              {detail.recordedActivity} / 未圧縮 {detail.retainedTurns} ターン /
              head revision {detail.headRevision}
            </p>
            <details>
              <summary>元気の診断</summary>
              <pre>{JSON.stringify(detail.energy, null, 2)}</pre>
            </details>
            <p>整理済み範囲：ターン {detail.compactedThrough} まで</p>
            <details>
              <summary>現在のSOUL</summary>
              <pre>{detail.soul}</pre>
            </details>
            <details>
              <summary>世界トークン・実行会計の診断</summary>
              <pre>{JSON.stringify(detail.budgetDiagnostics, null, 2)}</pre>
            </details>
            <h3>累積記憶要約</h3>
            <pre>{detail.summary || "（まだ要約はありません）"}</pre>
          </section>
          <section className="card">
            <h2>現在の生記憶</h2>
            {detail.experiences.map((event) => (
              <article key={event.sequence}>
                <p className="eyebrow">
                  ターン {event.turnNumber} · {event.kind} · sequence{" "}
                  {event.sequence}
                </p>
                <pre>{event.text}</pre>
              </article>
            ))}
            {detail.nextExperienceSequence !== null && (
              <button
                disabled={busy}
                onClick={() =>
                  void load(
                    detail.agentId,
                    cursor.jobId,
                    cursor.sourceAfter,
                    detail.nextExperienceSequence!,
                  )
                }
              >
                次の経験を表示
              </button>
            )}
          </section>
          <section className="card">
            <h2>記憶整理の履歴</h2>
            <p>直近100ジョブを表示しています。</p>
            <label className="field">
              整理ジョブ
              <select
                value={detail.selectedJobId ?? ""}
                disabled={busy || detail.jobs.length === 0}
                onChange={(event) =>
                  void load(detail.agentId, event.target.value)
                }
              >
                <option value="" disabled>
                  ジョブを選択
                </option>
                {detail.jobs.map((job) => (
                  <option key={job.id} value={job.id}>
                    {job.id} / 世代{job.generation} / {job.status}
                  </option>
                ))}
              </select>
            </label>
            {detail.jobs
              .filter((job) => job.id === detail.selectedJobId)
              .map((job) => (
                <p key={job.id}>
                  世代 {job.generation} / 生成段階 {job.startedSteps} /
                  システム上限：生成 {job.maxSteps}・深さ {job.maxDepth}・計測{" "}
                  {job.maxMeasurements} / {job.failure ?? job.status}
                </p>
              ))}
            <button
              disabled={busy}
              onClick={() => void load(detail.agentId, cursor.jobId)}
            >
              表示範囲を先頭に戻す
            </button>
            <h3>入力と中間要約</h3>
            {detail.sources.map((source) => (
              <details key={source.id}>
                <summary>
                  {source.kind} / ターン{source.turnNumber} / {source.id}
                </summary>
                <p>
                  {source.byteLength} UTF-8 bytes
                  {source.truncated ? "（先頭プレビュー）" : ""}
                  {source.producerStepId
                    ? ` / 段階 ${source.producerStepId}`
                    : ""}
                </p>
                <pre>{source.text}</pre>
              </details>
            ))}
            {detail.nextSourceOrdinal !== null && (
              <button
                disabled={busy}
                onClick={() =>
                  void load(
                    detail.agentId,
                    cursor.jobId,
                    detail.nextSourceOrdinal,
                    cursor.experienceAfter,
                  )
                }
              >
                次の入力・中間要約を表示
              </button>
            )}
            <h3>圧縮段階</h3>
            {detail.stepsTruncated && <p>直近128段階を表示しています。</p>}
            {detail.steps.map((item) => (
              <button
                className="inspector-step"
                key={item.id}
                disabled={busy}
                onClick={() => void loadStep(item.id)}
              >
                世代{item.jobGeneration} / 深さ{item.depth} / 試行
                {item.attemptGeneration} / {item.status} / {item.id}
              </button>
            ))}
          </section>
        </>
      )}
      {step && (
        <section className="card">
          <h2>段階 {step.id}</h2>
          <h3>圧縮対象の本文</h3>
          <pre>{step.input}</pre>
          <h3>出力・受信済み候補</h3>
          <pre>{step.output ?? "（本文なし）"}</pre>
          <details>
            <summary>対象範囲</summary>
            <pre>{JSON.stringify(step.ranges, null, 2)}</pre>
          </details>
          <h3>試行と利用量</h3>
          {step.attempts.map((attempt) => (
            <p key={attempt.executionId}>
              {attempt.executionId} / 世代{attempt.jobGeneration}・試行
              {attempt.generation} / {attempt.state} / {attempt.failure}
            </p>
          ))}
          {step.accounts.map((account) => (
            <p key={`${account.executionId}:${account.account}`}>
              {account.executionId} / {account.account} / 予約{" "}
              {account.reserved}・実績 {account.accounted ?? "未確定"}・保留{" "}
              {account.held ?? "要確認"} / {account.state}
            </p>
          ))}
          {step.accountsTruncated && (
            <p>利用明細は直近640口座行までの表示です。</p>
          )}
        </section>
      )}
    </main>
  );
}
