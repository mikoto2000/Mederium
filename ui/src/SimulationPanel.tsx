import { useEffect, useRef } from "react";
import type { FormEvent } from "react";
import type { ControlAction, SimulationSnapshot } from "./application.js";

const states: Record<string, string> = {
  Stopped: "停止中",
  Running: "実行中",
  Pausing: "一時停止を待っています",
  Paused: "一時停止中",
  Stopping: "停止を待っています",
  BudgetWaiting: "予算待ち",
  Error: "エラーで停止",
};
const controls: [ControlAction, string][] = [
  ["start", "開始"],
  ["pause", "一時停止"],
  ["resume", "再開"],
  ["stop", "停止"],
  ["step", "1ターン進める（モック）"],
];
const kinds: Record<string, string> = {
  ThemeIntroduced: "テーマ",
  AgentJoined: "参加",
  AgentLeft: "退出",
  UtterancePublished: "発話",
  SilenceRecorded: "沈黙",
};
export function SimulationPanel({
  snapshot,
  busy,
  onControl,
  onTheme,
}: {
  snapshot: SimulationSnapshot;
  busy: boolean;
  onControl: (action: ControlAction) => Promise<boolean>;
  onTheme: (text: string) => Promise<boolean>;
}) {
  const history = useRef<HTMLDivElement>(null);
  const pinned = useRef(true);
  useEffect(() => {
    if (pinned.current && history.current)
      history.current.scrollTop = history.current.scrollHeight;
  }, [snapshot.timeline.at(-1)?.sequence]);
  async function theme(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = event.currentTarget;
    const data = new FormData(form);
    if (await onTheme(String(data.get("theme") ?? ""))) form.reset();
  }
  return (
    <section className="simulation">
      <div className="mock-notice">
        <strong>モック LLM · 固定のサンプル応答</strong>
        <p>本物のAIによる生成ではありません。外部への推論送信は行いません。</p>
      </div>
      <div className="simulation-status" role="status">
        <strong>{states[snapshot.lifecycle] ?? snapshot.lifecycle}</strong>
        <span>ターン {snapshot.turnNumber}</span>
        {snapshot.waitingMillis !== null && (
          <span>
            次の処理まで 約{Math.ceil(snapshot.waitingMillis / 1000)}秒
          </span>
        )}
      </div>
      <div className="simulation-controls" aria-label="ターンの操作">
        {controls.map(([action, label]) => (
          <button
            key={action}
            disabled={busy || !snapshot.allowedControls.includes(action)}
            onClick={() => void onControl(action)}
          >
            {label}
          </button>
        ))}
      </div>
      {!snapshot.continuousEnabled && (
        <p className="hint">
          連続実行は安全性の確認中です。手動で1ターンずつ観察できます。
        </p>
      )}
      {snapshot.lifecycle === "BudgetWaiting" && (
        <p className="notice">
          活動できるモック予算がありません。住人画面から有限のリクエスト枠を補充できます。
        </p>
      )}
      <div className="simulation-workspace">
        <div
          className="timeline"
          role="log"
          aria-label="場の出来事"
          tabIndex={0}
          ref={history}
          onScroll={(e) => {
            const el = e.currentTarget;
            pinned.current =
              el.scrollHeight - el.scrollTop - el.clientHeight < 32;
          }}
        >
          {snapshot.timeline.length === 0 ? (
            <p className="empty">
              まだ出来事はありません。沈黙も、この場の日常のひとつです。
            </p>
          ) : (
            snapshot.timeline.map((e) => (
              <article
                key={e.sequence}
                className={
                  e.kind === "UtterancePublished" ? "utterance" : "event"
                }
              >
                <small>
                  ターン {e.turnNumber} · {kinds[e.kind] ?? "出来事"}
                </small>
                {e.speaker && <strong>{e.speaker}</strong>}
                <p>{e.text}</p>
              </article>
            ))
          )}
        </div>
        <aside className="simulation-sidebar">
          <aside className="residents" aria-label="参加中の住人">
            {snapshot.agents.map((a) => (
              <article key={a.id}>
                <strong>{a.name}</strong>
                <span>{a.activity}</span>
                <label>
                  元気 {a.energy}%<meter min={0} max={100} value={a.energy} />
                </label>
                <small>残り{a.remainingRequests}リクエスト（モック）</small>
                {a.grantedRequests !== undefined && (
                  <small>
                    付与{a.grantedRequests} / 消費{a.consumedRequests} / 保留
                    {a.heldRequests}（不明{a.unknownRequests}リクエスト）
                  </small>
                )}
              </article>
            ))}
          </aside>
          {snapshot.agents.length === 0 && (
            <p>
              住人画面で人格を場に参加させてください。最初の参加時に各100回のモック枠を用意します。
            </p>
          )}
          <form
            className="theme-editor card"
            onSubmit={(event) => void theme(event)}
          >
            <label className="field">
              <span>場のテーマ（次のターンで公開）</span>
              <textarea
                name="theme"
                rows={2}
                placeholder="庭の花について、少し話してみる。"
                disabled={busy}
              />
            </label>
            <button type="submit" disabled={busy}>
              テーマを置く
            </button>
            <small>会話を強制せず、履歴を残したまま場へ置きます。</small>
          </form>
        </aside>
      </div>
    </section>
  );
}
