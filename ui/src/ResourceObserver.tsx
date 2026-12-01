import { useEffect, useRef, useState } from "react";
import type { Gauge, Snapshot } from "./resourceApplication.js";
import { AgentAvatar } from "./AgentAvatar.js";

export function ResourceGauge({ name, gauge }: { name: string; gauge: Gauge }) {
  return (
    <span
      className="resource-gauge"
      role="img"
      aria-label={`${name}の元気: ${gauge.label}`}
    >
      <span className="resource-gauge-track" aria-hidden="true">
        {gauge.ratio !== null && (
          <span style={{ transform: `scaleX(${gauge.ratio})` }} />
        )}
      </span>
      <span>{gauge.label}</span>
    </span>
  );
}
const states: Record<string, string> = {
  Running: "日常を観察中",
  Paused: "ひと休み",
  Stopped: "お休み中",
  Dormant: "静かな時間",
};
const kinds: Record<string, string> = {
  UtterancePublished: "会話",
  ThemeIntroduced: "話題の種",
  AgentJoined: "参加",
  AgentLeft: "退出",
};
export function ResourceObserver({
  snapshot,
  busy,
  onControl,
  onTheme,
}: {
  snapshot: Snapshot;
  busy: boolean;
  onControl: (action: "Start" | "Pause" | "Stop") => Promise<unknown>;
  onTheme: (text: string) => Promise<boolean>;
}) {
  const history = useRef<HTMLDivElement>(null);
  const pinned = useRef(true);
  const dialog = useRef<HTMLDialogElement>(null);
  const opener = useRef<HTMLButtonElement>(null);
  const [sending, setSending] = useState(false);
  const submission = useRef(false);
  const lastSequence = snapshot.timeline.at(-1)?.sequence;
  useEffect(() => {
    if (pinned.current && history.current)
      history.current.scrollTop = history.current.scrollHeight;
  }, [lastSequence, snapshot.themes]);
  const present = new Set(
    snapshot.memberships.filter((m) => m.present).map((m) => m.agentId),
  );
  const residents = new Map(snapshot.residents.map((r) => [r.id, r]));
  const participants = snapshot.catalog.agents.filter((a) => present.has(a.id));
  return (
    <section className="simulation" aria-label="箱庭の観察">
      <div className="simulation-status" role="status">
        <strong>{states[snapshot.lifecycle] ?? "状態を確認中"}</strong>
      </div>
      {snapshot.lifecycle === "Dormant" && (
        <p className="notice">
          静かな時間です。世界の残量や未確定の利用、住人の準備を箱庭の管理で確認できます。
        </p>
      )}
      <ul className="observer-participants" aria-label="参加中の住人">
        {participants.map((agent) => {
          const resident = residents.get(agent.id);
          return (
            <li key={agent.id}>
              <AgentAvatar name={agent.name} iconDataUrl={agent.iconDataUrl} />
              {agent.name}
              {resident && (
                <ResourceGauge name={agent.name} gauge={resident.gauge} />
              )}
              <span className="resident-activity">
                {resident?.activity ?? ""}
              </span>
            </li>
          );
        })}
      </ul>
      {participants.length === 0 && (
        <p>箱庭の管理から住人を場に招いてください。</p>
      )}
      <div className="simulation-workspace">
        <div
          className="timeline"
          role="log"
          aria-label="場の出来事"
          tabIndex={0}
          ref={history}
          onScroll={(event) => {
            const el = event.currentTarget;
            pinned.current =
              el.scrollHeight - el.scrollTop - el.clientHeight < 32;
          }}
        >
          {snapshot.timeline.length === 0 && snapshot.themes.length === 0 && (
            <p className="empty">
              まだ出来事はありません。沈黙も、この場の日常のひとつです。
            </p>
          )}
          {snapshot.timeline.map((event) => (
            <article
              key={event.sequence}
              className={
                event.kind === "UtterancePublished"
                  ? "utterance"
                  : event.kind === "ThemeIntroduced"
                    ? "theme-message"
                    : "event"
              }
            >
              {event.kind === "UtterancePublished" && (
                <AgentAvatar
                  name={event.speaker ?? "住人"}
                  iconDataUrl={
                    snapshot.catalog.agents.find(
                      (a) => a.id === event.speakerId,
                    )?.iconDataUrl
                  }
                />
              )}
              <div className="message-content">
                <small>
                  ターン {event.turnNumber} · {kinds[event.kind] ?? "出来事"}
                </small>
                {event.speaker && <strong>{event.speaker}</strong>}
                <p>{event.text}</p>
              </div>
            </article>
          ))}
          {snapshot.themes.map((theme) => (
            <article key={theme.id} className="theme-message">
              <small>テーマを届けました</small>
              <p>{theme.text}</p>
            </article>
          ))}
        </div>
      </div>
      <div className="observer-toolbar">
        <div className="simulation-controls" aria-label="会話の操作">
          <button
            className="primary play-button"
            disabled={
              busy || (!snapshot.runIntent && !snapshot.realInferenceEnabled)
            }
            onClick={() =>
              void onControl(snapshot.runIntent ? "Pause" : "Start")
            }
          >
            {snapshot.runIntent ? "一時停止" : "観察を始める"}
          </button>
          <button
            disabled={busy || snapshot.lifecycle === "Stopped"}
            onClick={() => void onControl("Stop")}
          >
            停止
          </button>
        </div>
        <div className="observer-mail">
          <button
            ref={opener}
            className="envelope-button"
            aria-label="話題の種を届ける"
            title="話題の種を届ける"
            disabled={busy || sending}
            onClick={() => dialog.current?.showModal()}
          >
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <rect x="3" y="5" width="18" height="14" rx="2" />
              <path d="m3 6 9 7 9-7" />
            </svg>
          </button>
        </div>
      </div>
      {!snapshot.realInferenceEnabled && (
        <p className="notice">
          会話の接続・モデル・世界の上限は、箱庭の管理から準備できます。
        </p>
      )}
      <dialog
        ref={dialog}
        className="theme-dialog"
        aria-label="話題の種を届ける"
        onCancel={(event) => {
          if (sending) event.preventDefault();
        }}
        onClose={() => opener.current?.focus()}
      >
        <h2>話題の種を届ける</h2>
        <p>住人たちへ、そっと話題を置いてみましょう。</p>
        <form
          onSubmit={(event) => {
            event.preventDefault();
            if (submission.current) return;
            submission.current = true;
            const form = event.currentTarget;
            const text = String(new FormData(form).get("theme") ?? "");
            setSending(true);
            void onTheme(text)
              .then((ok) => {
                if (ok) {
                  form.reset();
                  dialog.current?.close();
                }
              })
              .finally(() => {
                submission.current = false;
                setSending(false);
              });
          }}
        >
          <label>
            話題
            <textarea
              name="theme"
              required
              maxLength={4000}
              disabled={busy || sending}
            />
          </label>
          <button type="submit" disabled={busy || sending}>
            届ける
          </button>
          <button
            type="button"
            disabled={sending}
            onClick={() => dialog.current?.close()}
          >
            閉じる
          </button>
        </form>
      </dialog>
    </section>
  );
}
