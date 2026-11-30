import { AgentAvatar } from "./AgentAvatar.js";
import { ActionDialog } from "./ActionDialog.js";
import { EnergyBadge } from "./EnergyBadge.js";
import { observationTimeline } from "./observationTimeline.js";
import { useLayoutEffect, useId, useRef, useState } from "react";
import type { FormEvent } from "react";
import type {
  ControlAction,
  PlaySetupIssue,
  SimulationSnapshot,
} from "./application.js";
import { PlaySetupPanel, setupMessage } from "./PlaySetupPanel.js";
import type { SetupTarget } from "./PlaySetupPanel.js";

const blockers: Record<string, string> = {
  RestartRequired:
    "安全に保存できなかったため停止しています。アプリを再起動し、予算画面の利用明細を確認してください。未確定の利用は保留したまま保持します。",
  OperationInProgress: "接続先の操作が終わるまでお待ちください。",
  EnvironmentUnavailable:
    "この環境では会話を開始できません。対応するWindows x64版から起動してください。",
  ContinuousUnavailable:
    "このバージョンでは会話の開始を利用できません。対応する通常版へ更新してください。",
  PowerUnavailable:
    "スリープ・終了の処理中です。復帰後に状態を確認してください。",
  AccountingReviewRequired:
    "利用状況の確認が必要です。予算画面の利用明細から、保留中の利用を確認してください。",
  PreparationRequired:
    "会話の準備が不足しています。接続・モデルと予算を確認してください。",
  Transitioning: "停止・一時停止の処理が終わるまでお待ちください。",
  ClockReview: "時計の確認が必要です。予算画面で日時と期間を確認してください。",
};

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
    "記憶の整理を続けられません。表示されたお知らせと、予算画面の利用明細を確認してください。",
  NativePreflightUnavailable:
    "実行できる人格がありません。モデル設定・送信先の承認・予算・入力サイズを確認してください。",
  NativeInferenceFailed:
    "接続または応答の確認で停止しました。接続保留と実績を確認してください。未確定の費用は保留します。",
  NativeAllDecisionsFailed:
    "住人の応答を読み取れなかったため停止しました。接続先やモデルの設定を確認してください。",
  NativeBudgetChanged:
    "処理中に予算条件が変わったため停止しました。予算を確認して明示的に再開してください。",
  NetworkChanged:
    "ネットワークの変更を検出して停止しました。送信先と経路の承認を確認し、明示的に再開してください。",
  PowerInterrupted:
    "スリープ・復帰または終了を検出して停止しました。自動では再開しません。",
  ClockReview:
    "時計または期間更新の確認が必要です。予算画面で内容を確認してください。",
  AccountingFailure:
    "安全に記録できなかったため停止しました。不明な実績を確認してください。",
};
const kinds: Record<string, string> = {
  ThemeIntroduced: "テーマ",
  AgentJoined: "参加",
  AgentLeft: "退出",
  ActivityChanged: "行動",
  UtterancePublished: "発話",
  SilenceRecorded: "沈黙",
};
export function SimulationPanel({
  snapshot,
  busy,
  onControl,
  onTheme,
  setupIssues = [],
  inferenceEnabled = true,
  onNavigate,
  residents = [],
}: {
  snapshot: SimulationSnapshot;
  busy: boolean;
  onControl: (action: ControlAction) => Promise<boolean>;
  onTheme: (text: string) => Promise<boolean>;
  setupIssues?: PlaySetupIssue[];
  inferenceEnabled?: boolean;
  onNavigate?: (target: SetupTarget, issue?: PlaySetupIssue) => void;
  residents?: { id: string; name: string; iconDataUrl?: string | null }[];
}) {
  const playing = ["Running", "BudgetWaiting"].includes(snapshot.lifecycle);
  const playAction: ControlAction = playing
    ? "pause"
    : snapshot.lifecycle === "Stopped"
      ? "start"
      : "resume";
  const playLabel = playing
    ? "一時停止"
    : snapshot.turnNumber === 0 || playAction === "start"
      ? "開始"
      : "再開";
  const disabled = busy || !snapshot.allowedControls.includes(playAction);
  const guidanceId = useId();
  const needsSetup =
    snapshot.playBlocker === "PreparationRequired" ||
    (!snapshot.playBlocker && setupIssues.length > 0);
  const reason = busy
    ? "操作の完了を待っています。完了してからもう一度操作してください。"
    : needsSetup && setupIssues.length
      ? setupMessage(setupIssues[0])
      : (blockers[snapshot.playBlocker ?? ""] ??
        "開始できる状態を確認できません。いったん別の画面へ移動して戻り、改善しなければアプリを再起動してください。保存済みの箱庭は保持されます。");
  const history = useRef<HTMLDivElement>(null);
  const envelope = useRef<HTMLButtonElement>(null);
  const dialog = useRef<HTMLDialogElement>(null);
  const [sendingTheme, setSendingTheme] = useState(false);
  const [themeError, setThemeError] = useState("");
  const pinned = useRef(true);
  useLayoutEffect(() => {
    if (pinned.current && history.current)
      history.current.scrollTop = history.current.scrollHeight;
  }, [
    snapshot.timeline.at(-1)?.sequence,
    snapshot.themeNotices?.map((n) => n.id).join(","),
  ]);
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
      <div className="simulation-status" role="status">
        <strong>{states[snapshot.lifecycle] ?? snapshot.lifecycle}</strong>
        <span>ターン {snapshot.turnNumber}</span>
        {snapshot.waitingMillis !== null && (
          <span>
            次の会話まで 約{Math.ceil(snapshot.waitingMillis / 1000)}秒
          </span>
        )}
      </div>
      {snapshot.pauseReason && pauseReasons[snapshot.pauseReason] && (
        <p className="notice" role="status">
          {pauseReasons[snapshot.pauseReason]}
        </p>
      )}
      {snapshot.lifecycle === "BudgetWaiting" && (
        <p className="notice">
          活動予算と全体上限を確認してください。不明な実績の保留は自動解除しません。
        </p>
      )}
      <ul className="observer-participants" aria-label="参加中の住人">
        {snapshot.agents.map((agent) => (
          <li key={agent.id}>
            <AgentAvatar name={agent.name} iconDataUrl={agent.iconDataUrl} />
            {agent.name}
            <EnergyBadge name={agent.name} value={agent.energy} />
            <span
              className="resident-activity"
              title={agent.currentActivity ?? undefined}
            >
              {agent.currentActivity ?? ""}
            </span>
          </li>
        ))}
      </ul>
      {snapshot.agents.length === 0 && (
        <p>箱庭の管理から住人を場に招いてください。</p>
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
          {snapshot.timeline.length === 0 && !snapshot.themeNotices?.length ? (
            <p className="empty">
              まだ出来事はありません。沈黙も、この場の日常のひとつです。
            </p>
          ) : (
            observationTimeline(snapshot.timeline).map((e) => {
              const speaker = [...residents, ...snapshot.agents].find((a) =>
                e.speakerId ? a.id === e.speakerId : a.name === e.speaker,
              );
              return (
                <article
                  key={e.sequence}
                  className={
                    e.kind === "UtterancePublished"
                      ? "utterance"
                      : e.kind === "ThemeIntroduced"
                        ? "theme-message"
                        : "event"
                  }
                >
                  {e.kind === "UtterancePublished" && (
                    <AgentAvatar
                      name={e.speaker ?? "住人"}
                      iconDataUrl={speaker?.iconDataUrl}
                    />
                  )}
                  <div className="message-content">
                    <small>
                      ターン {e.turnNumber}
                      {e.lastTurnNumber !== e.turnNumber
                        ? `〜${e.lastTurnNumber}`
                        : ""}{" "}
                      · {kinds[e.kind] ?? "出来事"}
                    </small>
                    {e.speaker && <strong>{e.speaker}</strong>}
                    <p>{e.text}</p>
                  </div>
                </article>
              );
            })
          )}
          {snapshot.themeNotices?.map((notice) => (
            <article key={notice.id} className="theme-message">
              <small>テーマを届けました</small>
              <p>{notice.text}</p>
            </article>
          ))}
        </div>
      </div>
      <div className="observer-toolbar">
        {disabled && (
          <div className="control-guidance" id={guidanceId} role="status">
            <p>{reason}</p>
            {!busy &&
              onNavigate &&
              (snapshot.playBlocker === "AccountingReviewRequired" ||
                snapshot.playBlocker === "ClockReview") && (
                <button
                  onClick={() =>
                    onNavigate("budget", {
                      code: snapshot.playBlocker!,
                      target: "budget",
                      agentName: null,
                    })
                  }
                >
                  {snapshot.playBlocker === "ClockReview"
                    ? "予算の期間を確認"
                    : "未確定の利用を確認"}
                </button>
              )}
            {!busy && onNavigate && (needsSetup || setupIssues.length > 0) && (
              <ActionDialog title="会話を始める準備" buttonLabel="準備を確認">
                <PlaySetupPanel
                  issues={setupIssues}
                  enabled={inferenceEnabled}
                  onNavigate={onNavigate}
                />
                {setupIssues.length === 0 && (
                  <p>接続・モデルと予算を確認してください。</p>
                )}
              </ActionDialog>
            )}
          </div>
        )}
        <div className="simulation-controls" aria-label="ターンの操作">
          <button
            className="primary play-button"
            disabled={disabled}
            aria-describedby={disabled ? guidanceId : undefined}
            onClick={() => void onControl(playAction)}
          >
            <span aria-hidden="true">{playing ? "Ⅱ" : "▶"}</span> {playLabel}
          </button>
          {snapshot.lifecycle !== "Stopped" && (
            <ActionDialog
              title="会話を停止しますか？"
              buttonLabel="停止"
              busy={busy}
              disabled={!snapshot.allowedControls.includes("stop")}
            >
              <p>
                確定済みの会話と記憶は残ります。未確定の利用実績がある場合、予算の保留も残します。
              </p>
              <button
                onClick={(event) => {
                  const modal = event.currentTarget.closest("dialog");
                  void onControl("stop").then((ok) => {
                    if (ok) modal?.close();
                  });
                }}
                disabled={busy}
              >
                会話を停止する
              </button>
            </ActionDialog>
          )}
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
            届けたテーマはすぐにチャット欄へ表示します。住人には次の会話から届きます。反応するかどうかは住人に任せましょう。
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
