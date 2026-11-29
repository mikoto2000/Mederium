import { useEffect, useRef, useState } from "react";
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
const pauseReasons: Record<string, string> = {
  MemoryReviewRequired:
    "記憶の整理を続けられません。予算画面で整理の運用情報と利用明細を確認してください。",
  NativePreflightUnavailable:
    "実行できる人格がありません。モデル設定・送信先の承認・予算・入力サイズを確認してください。",
  NativeInferenceFailed:
    "接続または応答の確認で停止しました。接続保留と実績を確認してください。未確定の費用は保留します。",
  NativeAllDecisionsFailed:
    "全員の判断を採用できず停止しました。モデルのJSON応答と入力設定を確認してください。",
  NativeBudgetChanged:
    "処理中に予算条件が変わったため停止しました。再抽選は行いません。予算を確認して明示的に再開してください。",
  NetworkChanged:
    "ネットワークの変更を検出して停止しました。送信先と経路の承認を確認し、明示的に再開してください。",
  PowerInterrupted:
    "スリープ・復帰または終了を検出して停止しました。自動では再開しません。",
  ClockReview:
    "時計または期間更新の確認が必要です。予算画面で内容を確認してください。",
  AccountingFailure:
    "安全に記録できなかったため停止しました。不明な実績を確認してください。",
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
export function InferenceModeForm({
  setting,
  busy,
  canConfigure,
  nativeReady,
  onSave,
}: {
  setting: NonNullable<SimulationSnapshot["inferenceMode"]>;
  busy: boolean;
  canConfigure: boolean;
  nativeReady: boolean;
  onSave: (mode: "Mock" | "Native") => Promise<boolean>;
}) {
  const [mode, setMode] = useState(setting.mode);
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        void onSave(mode);
      }}
    >
      <label>
        実行モード
        <select
          value={mode}
          disabled={busy || !canConfigure}
          onChange={(event) =>
            setMode(event.currentTarget.value as "Mock" | "Native")
          }
        >
          <option value="Mock">固定モック · 外部送信なし</option>
          <option value="Native" disabled={!nativeReady}>
            実LLM · 承認した接続先へ送信
          </option>
        </select>
      </label>
      <p>
        保存しても開始しません。実LLMでは開始・再開後に人格と本人の経験を送信します。公式入力計数方式では、判断・発話候補の同じ本文を計数APIにも送ります。計数HTTPは無課金ですが有限の接続確認枠を1回ずつ消費し、選ばれなかった発話候補も計数する場合があります。生成の料金・活動予算は別に精算し、自動再送はしません。
      </p>
      {!nativeReady && <p>実LLMの開始は安全性の確認中です。</p>}
      <button
        disabled={
          busy ||
          !canConfigure ||
          mode === setting.mode ||
          (mode === "Native" && !nativeReady)
        }
      >
        モードを保存
      </button>
    </form>
  );
}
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
  const native = snapshot.inferenceMode?.mode === "Native";
  const history = useRef<HTMLDivElement>(null);
  const envelope = useRef<HTMLButtonElement>(null);
  const dialog = useRef<HTMLDialogElement>(null);
  const [themeStatus, setThemeStatus] = useState("");
  const [sendingTheme, setSendingTheme] = useState(false);
  const [themeError, setThemeError] = useState("");
  const pinned = useRef(true);
  useEffect(() => {
    if (pinned.current && history.current)
      history.current.scrollTop = history.current.scrollHeight;
  }, [snapshot.timeline.at(-1)?.sequence]);
  async function theme(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = event.currentTarget;
    const data = new FormData(form);
    if (busy || sendingTheme) return;
    setSendingTheme(true);
    setThemeError("");
    try {
      if (await onTheme(String(data.get("theme") ?? ""))) {
        form.reset();
        dialog.current?.close();
        setThemeStatus(
          "話題の種を受け付けました。公開は次の実ターンです。応答は強制しません。",
        );
      } else {
        setThemeError(
          "話題を受け付けできませんでした。本文を保持しています。状態を確認して再度操作してください。",
        );
      }
    } catch {
      setThemeError("話題を受け付けできませんでした。本文を保持しています。");
    } finally {
      setSendingTheme(false);
    }
  }
  return (
    <section className="simulation">
      <details className="mock-notice">
        <summary>
          {native
            ? "実 LLM · 承認した接続先へ送信"
            : "モック LLM · 固定のサンプル応答"}
        </summary>
        <p>
          {native
            ? "開始・再開すると、参加人格の情報と本人の経験を送信します。公式入力計数方式では同じ本文を計数APIにも送り、有限の接続確認枠を別に消費します。予算・送信先は設定画面で確認できます。"
            : "本物のAIによる生成ではありません。外部への推論送信は行いません。"}
        </p>
      </details>
      <div className="simulation-status" role="status">
        <strong>{states[snapshot.lifecycle] ?? snapshot.lifecycle}</strong>
        <span>ターン {snapshot.turnNumber}</span>
        {snapshot.waitingMillis !== null && (
          <span>
            次の処理まで 約{Math.ceil(snapshot.waitingMillis / 1000)}秒
          </span>
        )}
      </div>
      {snapshot.pauseReason && pauseReasons[snapshot.pauseReason] && (
        <p className="notice" role="status">
          {pauseReasons[snapshot.pauseReason]}
        </p>
      )}
      {!snapshot.continuousEnabled && (
        <p className="hint">
          連続実行は安全性の確認中です。手動で1ターンずつ観察できます。
        </p>
      )}
      {snapshot.lifecycle === "BudgetWaiting" && (
        <p className="notice">
          {native
            ? "活動可能な実LLMの設定・予算を確認してください。不明な実績の保留は自動解除しません。"
            : "活動できるモック予算がありません。住人画面から有限のリクエスト枠を補充できます。"}
        </p>
      )}
      <ul className="observer-participants" aria-label="参加中の住人">
        {snapshot.agents.map((agent) => (
          <li key={agent.id}>
            <span aria-hidden="true">{Array.from(agent.name)[0]}</span>
            {agent.name}
          </li>
        ))}
      </ul>
      {snapshot.agents.length === 0 && (
        <p>住人画面から人格を場に招いてください。</p>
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
      </div>
      <div className="observer-toolbar">
        <div className="simulation-controls" aria-label="ターンの操作">
          {controls.map(([action, label]) => (
            <button
              key={action}
              disabled={busy || !snapshot.allowedControls.includes(action)}
              onClick={() => void onControl(action)}
            >
              {native && action === "step" ? "1ターン進める（実LLM）" : label}
            </button>
          ))}
        </div>
        <div className="observer-mail">
          <button
            ref={envelope}
            className="envelope-button"
            aria-label="話題の種を届ける"
            title="話題の種を届ける"
            disabled={busy || sendingTheme}
            onClick={() => dialog.current?.showModal()}
          >
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <rect x="3" y="5" width="18" height="14" rx="2" />
              <path d="m3 6 9 7 9-7" />
            </svg>
          </button>
        </div>
      </div>
      {themeStatus && <p role="status">{themeStatus}</p>}
      <dialog
        ref={dialog}
        className="theme-dialog"
        aria-modal="true"
        onKeyDown={(event) => {
          if (event.key !== "Tab") return;
          const items = Array.from(
            event.currentTarget.querySelectorAll<HTMLElement>(
              "button:not([disabled]),textarea:not([disabled])",
            ),
          );
          const first = items[0],
            last = items.at(-1);
          if (event.shiftKey && document.activeElement === first) {
            event.preventDefault();
            last?.focus();
          } else if (!event.shiftKey && document.activeElement === last) {
            event.preventDefault();
            first?.focus();
          }
        }}
        aria-labelledby="theme-title"
        aria-describedby="theme-description"
        onClose={() => envelope.current?.focus()}
      >
        <form className="theme-editor" onSubmit={(event) => void theme(event)}>
          <h2 id="theme-title">話題の種</h2>
          <p id="theme-description">
            受け付けた話題は次の実ターンで公開します。住人の応答は強制しません。
          </p>
          <label className="field">
            <span>届ける話題</span>
            <textarea
              name="theme"
              rows={4}
              required
              maxLength={4000}
              disabled={busy || sendingTheme}
              autoFocus
            />
          </label>
          {themeError && <p role="alert">{themeError}</p>}
          <div className="dialog-actions">
            <button type="button" onClick={() => dialog.current?.close()}>
              取消
            </button>
            <button type="submit" disabled={busy || sendingTheme}>
              話題の種を届ける
            </button>
          </div>
        </form>
      </dialog>
    </section>
  );
}
