import { useContext, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { ReactNode, RefObject } from "react";
import type {
  Gauge,
  Profile,
  ResourceApplicationService,
  SceneDraft,
  Snapshot,
} from "./resourceApplication.js";
import { useObservationReading } from "./useObservationReading.js";
import type { ObservationReadingSession } from "./useObservationReading.js";
import {
  observationKindLabel,
  observationTimeline,
} from "./observationTimeline.js";
import { ObservationBookmarks } from "./ObservationBookmarks.js";
import type {
  BookmarkDialogTarget,
  BookmarkService,
} from "./ObservationBookmarks.js";
import { ActionDialog, CommandFeedbackContext } from "./ActionDialog.js";
import { AgentAvatar } from "./AgentAvatar.js";
import { ObservationHistorySearch } from "./ObservationHistorySearch.js";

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
export const observationLifecycleLabels: Record<string, string> = {
  Running: "日常を観察中",
  Paused: "ひと休み",
  Stopped: "お休み中",
  Dormant: "世界は休眠中",
  Pausing: "一時停止の準備中",
  Stopping: "停止の準備中",
  Error: "会話を停止しました",
};
const preparationLabels: Record<string, string> = {
  InferenceUnavailable: "この環境では現在、会話の接続機能を利用できません。",
  ConnectionMissing: "接続先を登録してください。",
  ModelMissing: "モデルを登録し、API形式とモデル情報を確認してください。",
  BudgetMissing: "世界の予算を設定してください。",
  SendingDisabled: "送信先を確認して、外部送信を有効にしてください。",
  ClockReviewRequired: "期間と時計を確認してください。",
  AccountingReviewRequired: "利用実績や期間の確認が必要です。",
  ParticipantMissing: "住人の準備を終え、場へ招いてください。",
  ParticipantsUnready: "参加中の住人の準備を確認してください。",
  ResidentModelMissing: "使用するモデルを選んでください。",
  ResidentAssessmentMissing: "持続力の評価を確認してください。",
  ResidentMemoryAssessmentMissing: "住人の記憶特性の評価を確認してください。",
  ResidentCredentialMissing: "接続先のキー登録を確認してください。",
  ResidentConnectionUnready: "接続先の承認や隔離状態を確認してください。",
  ResidentModelUnconfirmed: "API形式とモデル情報を確認してください。",
};
function TurnCountdown({
  remainingMs,
  observedAt,
  retry,
}: {
  remainingMs: number;
  observedAt?: number;
  retry?: { attempt: number; maximum: number };
}) {
  const [seconds, setSeconds] = useState(Math.ceil(remainingMs / 1000));
  useLayoutEffect(() => {
    const deadline = (observedAt ?? performance.now()) + remainingMs;
    let timer: ReturnType<typeof setTimeout>;
    function update() {
      const ms = Math.max(0, deadline - performance.now());
      setSeconds(Math.ceil(ms / 1000));
      if (ms > 0) timer = setTimeout(update, ms % 1000 || 1000);
    }
    update();
    return () => clearTimeout(timer);
  }, [remainingMs, observedAt]);
  const minutes = String(Math.floor(seconds / 60)).padStart(2, "0");
  const remainder = String(seconds % 60).padStart(2, "0");
  if (retry) {
    return (
      <small>
        <span role="status">
          再試行 {retry.attempt} / {retry.maximum}
        </span>
        {" · "}
        <span role="timer">
          {seconds === 0
            ? "開始を待っています"
            : "開始まで " + minutes + ":" + remainder}
        </span>
      </small>
    );
  }
  return (
    <small role="timer">
      {seconds === 0
        ? "次のターンを待っています"
        : `次のターンまで ${minutes}:${remainder}`}
    </small>
  );
}

export function observationMemoryBlockers(snapshot: Snapshot) {
  if (
    snapshot.runIntent ||
    (snapshot.lifecycle !== "Paused" && snapshot.lifecycle !== "Stopped")
  ) {
    return [];
  }
  const present = new Set(
    snapshot.memberships
      .filter(({ present }) => present)
      .map(({ agentId }) => agentId),
  );
  return (snapshot.memoryNotices ?? []).filter(
    (notice) =>
      present.has(notice.agentId) &&
      (notice.recovery === "SettingsChanged" ||
        [
          "ResultMissing",
          "NoProgress",
          "LimitReached",
          "ConfigurationBlocked",
        ].includes(notice.status)),
  );
}

export function ResourceObserver({
  snapshot,
  readingSession,
  loadHistory,
  historyService,
  timingObservedAt,
  busy,
  onControl,
  stopping,
  onStop,
  onTheme,
  onScene,
  onCare,
  onManage,
  onPreparation,
  onRecovery = onManage,
  onConnectionSettings = onManage,
  stopMessage,
  renderResponseCheck,
  onBudget = onManage,
}: {
  snapshot: Snapshot;
  readingSession?: RefObject<ObservationReadingSession>;
  loadHistory?: ResourceApplicationService["observationHistory"];
  historyService?: BookmarkService &
    Pick<ResourceApplicationService, "searchObservationHistory">;
  timingObservedAt?: number | null;
  busy: boolean;
  onControl: (action: "Start" | "Pause") => Promise<unknown>;
  stopping: boolean;
  onStop: () => Promise<boolean>;
  onTheme: (text: string) => Promise<boolean>;
  onScene: (scene: SceneDraft) => Promise<boolean>;
  onCare: () => Promise<unknown>;
  onManage: () => void;
  onPreparation?: () => void;
  onRecovery?: () => void;
  onConnectionSettings?: () => void;
  stopMessage?: string;
  renderResponseCheck: (profile: Profile) => ReactNode;
  onBudget?: () => void;
}) {
  const log = useObservationReading(snapshot, loadHistory, readingSession);
  const rows = useMemo(() => observationTimeline(log.events), [log.events]);
  const [bookmarkTarget, setBookmarkTarget] =
    useState<BookmarkDialogTarget | null>(null);
  const dialog = useRef<HTMLDialogElement>(null);
  const opener = useRef<HTMLButtonElement>(null);
  const feedback = useContext(CommandFeedbackContext);
  const [openedAt, setOpenedAt] = useState(0);
  const [mailKind, setMailKind] = useState<"Theme" | "Scene">("Theme");
  const [mailText, setMailText] = useState("");
  const [sceneTarget, setSceneTarget] = useState<
    | (Omit<SceneDraft, "text"> & {
        worldName: string;
        placeName: string;
      })
    | null
  >(null);
  const [sending, setSending] = useState(false);
  const submission = useRef(false);
  const { world, place } = snapshot.catalog;
  const sceneSelected = mailKind === "Scene";
  const targetChanged =
    sceneTarget !== null &&
    (world?.id !== sceneTarget.worldId ||
      place?.id !== sceneTarget.placeId ||
      snapshot.operationContext?.sessionId !==
        sceneTarget.operationContext.sessionId ||
      snapshot.operationContext?.epoch !== sceneTarget.operationContext.epoch);
  const sceneText = mailText.trim();
  const mailLength = sceneSelected
    ? Array.from(sceneText).length
    : mailText.length;
  const sceneInvalid =
    sceneSelected &&
    (!sceneTarget || targetChanged || !sceneText || mailLength > 4000);
  const present = new Set(
    snapshot.memberships.filter((m) => m.present).map((m) => m.agentId),
  );
  const residents = new Map(snapshot.residents.map((r) => [r.id, r]));
  const participants = snapshot.catalog.agents.filter((a) => present.has(a.id));
  const responseProfileIds = new Set(
    snapshot.residentPreparation?.flatMap(({ responseCheckProfileId }) =>
      responseCheckProfileId ? [responseCheckProfileId] : [],
    ),
  );
  const responseProfiles =
    responseProfileIds.size > 0
      ? snapshot.catalog.profiles.filter((profile) =>
          responseProfileIds.has(profile.id),
        )
      : [];
  const memoryBlockers = observationMemoryBlockers(snapshot);
  const memoryBlocksObservation = memoryBlockers.length > 0;
  const memorySettingsChanged = memoryBlockers.some(
    (notice) => notice.recovery === "SettingsChanged",
  );
  const blockedNames = participants
    .filter((agent) =>
      memoryBlockers.some(({ agentId }) => agentId === agent.id),
    )
    .map(({ name }) => name);

  const stopReason =
    !snapshot.runIntent &&
    !snapshot.busy &&
    ["Paused", "Stopped", "Error"].includes(snapshot.lifecycle)
      ? snapshot.lastError
      : null;
  const offerModelCheck =
    !memoryBlocksObservation &&
    snapshot.realInferenceEnabled &&
    [
      "GateClosed",
      "ConnectionTimedOut",
      "TurnCommunicationFailed",
      "TurnRetryEndUnconfirmed",
      "ConnectionResponseCheckRequired",
    ].includes(stopReason ?? "");
  const stoppedResponseProfiles = offerModelCheck
    ? snapshot.catalog.profiles.filter(
        (profile) =>
          participants.some((agent) => agent.modelProfileId === profile.id) &&
          snapshot.settings.tokenModels?.some(
            (model) => model.profileId === profile.id,
          ),
      )
    : [];
  function responseCheckList(profiles: Profile[], label: string) {
    return (
      <ul aria-label={label}>
        {profiles.map((profile) => {
          const connection = snapshot.catalog.connections.find(
            (item) => item.id === profile.connectionId,
          );
          const names = participants
            .filter((agent) => agent.modelProfileId === profile.id)
            .map((agent) => agent.name);
          return (
            <li key={profile.id}>
              <p>
                {connection?.name} / {profile.modelId}
              </p>
              <p>住人: {names.join("、")}</p>
              {renderResponseCheck(profile)}
            </li>
          );
        })}
      </ul>
    );
  }
  const tokens = snapshot.settings.worldTokens;
  const preparation =
    snapshot.startPreparation?.flatMap((reason) => {
      const message = Object.hasOwn(preparationLabels, reason)
        ? preparationLabels[reason]
        : null;
      return message ? [message] : [];
    }) ?? [];
  if (!snapshot.realInferenceEnabled && preparation.length === 0)
    preparation.push(preparationLabels.InferenceUnavailable);
  const startUnavailable = !snapshot.runIntent && preparation.length > 0;
  return (
    <section className="simulation" aria-label="箱庭の観察">
      {stopReason && (
        <div id="observation-stop-reason">
          <p role="alert" className="error">
            <strong>停止した理由</strong>
            {" · "}
            {stopReason === "GateClosed"
              ? "詳しい停止理由は不明です。"
              : stopMessage}
          </p>
          {["BudgetInsufficient", "WorldBudgetUnconfigured"].includes(
            stopReason,
          ) && (
            <button type="button" onClick={onBudget}>
              世界の予算へ
            </button>
          )}
          {[
            "AccountingReviewRequired",
            "ConnectionResponseCheckRequired",
            "TurnRetryEndUnconfirmed",
          ].includes(stopReason) && (
            <button type="button" onClick={onRecovery}>
              利用実績・復旧へ
            </button>
          )}
          {[
            "ModelContextExceeded",
            "ProviderContextExceeded",
            "RequestBodyTooLarge",
            "TurnResponseIncomplete",
            "TurnResponseInvalid",
            "TurnRetriesExhausted",
            "MemoryBackgroundExceedsContext",
            "MemoryContextStillTooLarge",
          ].includes(stopReason) && (
            <button type="button" onClick={onConnectionSettings}>
              接続とモデルの設定へ
            </button>
          )}
        </div>
      )}
      {memoryBlocksObservation && (
        <div id="observation-memory-recovery" className="error">
          <p role="alert">
            {blockedNames.length > 0 ? `${blockedNames.join("、")}の` : ""}
            記憶整理の復旧が必要です。復旧が済むまで観察を再開できません。
            {memorySettingsChanged
              ? "記憶整理を始めたときの設定と現在の設定が異なります。「現在の設定で整理方針を確認」からやり直してください。"
              : "復旧画面で記憶整理を続ける操作を確認してください。"}
          </p>
          <button type="button" onClick={onRecovery}>
            記憶整理の復旧へ
          </button>
        </div>
      )}
      <div className="simulation-status">
        <span>場　{snapshot.catalog.place?.name ?? "未登録"}</span>
        <strong role="status">
          {observationLifecycleLabels[snapshot.lifecycle] ?? "状態を確認中"}
        </strong>
        {timingObservedAt !== null &&
          snapshot.turnTiming?.kind === "waiting" && (
            <TurnCountdown
              remainingMs={snapshot.turnTiming.remainingMs}
              observedAt={timingObservedAt}
            />
          )}
        {timingObservedAt !== null &&
          !stopping &&
          snapshot.runIntent &&
          snapshot.turnTiming?.kind === "retryWaiting" && (
            <TurnCountdown
              remainingMs={snapshot.turnTiming.remainingMs}
              observedAt={timingObservedAt}
              retry={snapshot.turnTiming}
            />
          )}
        {timingObservedAt !== null &&
          snapshot.turnTiming?.kind === "processing" && (
            <small>ターン進行中…</small>
          )}
      </div>
      {snapshot.lifecycle === "Dormant" && (
        <p className="notice">
          世界は休眠中です。世界の予算と利用実績を確認してください。
        </p>
      )}
      <div className="observer-world-budget">
        <small>
          現在の予算期間 ·{" "}
          {tokens ? (
            tokens.mode === "Uncapped" ? (
              "上限なし（利用量を制限しません）"
            ) : (
              <>
                世界の残量: {tokens.available} / {tokens.limit} tokens
              </>
            )
          ) : (
            "世界の予算は未設定です"
          )}
        </small>
        <button type="button" onClick={onBudget}>
          世界の予算設定
        </button>
        {tokens?.admissionBlocked && (
          <button type="button" onClick={onRecovery}>
            復旧を確認する
          </button>
        )}
        {historyService && snapshot.catalog.world && snapshot.catalog.place && (
          <ObservationHistorySearch
            service={historyService}
            scope={{
              worldId: snapshot.catalog.world.id,
              placeId: snapshot.catalog.place.id,
            }}
            placeName={snapshot.catalog.place.name}
            showContext={log.showContext}
            followLatest={log.followLatest}
            labelForKind={observationKindLabel}
          />
        )}
        {historyService && world && place && (
          <button
            type="button"
            aria-haspopup="dialog"
            onClick={() => setBookmarkTarget("list")}
          >
            しおり
          </button>
        )}
      </div>
      <ul className="observer-participants" aria-label="参加中の住人">
        {participants.map((agent) => {
          const resident = residents.get(agent.id);
          return (
            <li key={agent.id}>
              <AgentAvatar name={agent.name} iconDataUrl={agent.iconDataUrl} />
              <strong className="participant-name">{agent.name}</strong>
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
        <p>「住人」から住人を場に招いてください。</p>
      )}
      <div className="simulation-workspace">
        <div
          className="timeline"
          role="log"
          aria-label={log.contextKey ? "履歴の前後の記録" : "場の出来事"}
          tabIndex={0}
          ref={log.history}
          aria-live={log.reading ? "off" : "polite"}
          onScroll={(event) => log.onScroll(event.currentTarget)}
        >
          {log.showOlder && (
            <div className="timeline-history">
              <button
                type="button"
                aria-disabled={!log.canLoad}
                onClick={() => void log.loadOlder()}
              >
                以前の会話を表示
              </button>
              <span role="status" aria-live="polite">
                {log.message}
              </span>
            </div>
          )}
          {log.events.length === 0 && log.themes.length === 0 && (
            <p className="empty">
              まだ出来事はありません。沈黙も、この場の日常のひとつです。
            </p>
          )}
          {rows.map((event) => (
            <article
              key={event.sequenceKey}
              data-sequence={event.sequenceKey}
              data-last-sequence={event.lastSequenceKey}
              tabIndex={log.contextKey ? -1 : undefined}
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
                  ターン {event.turnNumber}
                  {event.lastTurnNumber !== event.turnNumber
                    ? `〜${event.lastTurnNumber}`
                    : ""}{" "}
                  · {observationKindLabel(event.kind)}
                </small>
                {event.speaker && <strong>{event.speaker}</strong>}
                <p>{event.text}</p>
                {historyService && world && place && (
                  <button
                    type="button"
                    aria-haspopup="dialog"
                    onClick={() =>
                      setBookmarkTarget({
                        firstTurn: event.turnNumber,
                        lastTurn: event.lastTurnNumber,
                      })
                    }
                  >
                    ターンの公開記録
                  </button>
                )}
              </div>
            </article>
          ))}
          {log.themesOmitted && <p>ほかにも受領したテーマがあります</p>}
          {log.themes.map((theme) => (
            <article
              key={theme.id}
              data-theme-id={theme.id}
              className="theme-message"
            >
              <small>テーマを届けました</small>
              <p>{theme.text}</p>
            </article>
          ))}
        </div>
      </div>
      <div className="observer-toolbar">
        {startUnavailable && (
          <p className="observer-preparation-note" id="observation-preparation">
            再開の条件 · {preparation[0]}
          </p>
        )}
        {log.reading && (
          <button
            type="button"
            onClick={() => {
              log.followLatest();
              log.history.current?.focus({ preventScroll: true });
            }}
          >
            {log.unread ? "最新に戻る（新着あり）" : "最新に戻る"}
          </button>
        )}
        <div className="simulation-controls" aria-label="会話の操作">
          <button
            className="primary play-button"
            disabled={busy || startUnavailable || memoryBlocksObservation}
            aria-describedby={
              memoryBlocksObservation
                ? "observation-memory-recovery"
                : startUnavailable
                  ? "observation-preparation"
                  : undefined
            }
            onClick={() =>
              void onControl(snapshot.runIntent ? "Pause" : "Start")
            }
          >
            {snapshot.runIntent
              ? "一時停止"
              : snapshot.lifecycle === "Paused"
                ? "再開する"
                : "観察を始める"}
          </button>
          <ActionDialog
            title="会話を停止する"
            buttonLabel="停止"
            busy={stopping}
            allowWhileBusy
            closeOnSuccess={false}
            disabled={
              snapshot.lifecycle === "Stopped" && !snapshot.busy && !busy
            }
          >
            <p>停止を要求します。履歴・記憶・未確定の利用は保持されます。</p>
            <button
              type="button"
              disabled={stopping}
              onClick={async (event) => {
                const dialog = event.currentTarget.closest("dialog");
                if (await onStop()) dialog?.close();
              }}
            >
              停止を確定する
            </button>
          </ActionDialog>
        </div>
        {startUnavailable && (
          <ActionDialog
            title="観察の準備を確認"
            buttonLabel="準備を確認"
            busy={busy}
            closeOnSuccess={false}
          >
            <ul>
              {preparation.map((message) => (
                <li key={message}>{message}</li>
              ))}
              {snapshot.residentPreparation?.map(
                ({ name, reason }, index) =>
                  Object.hasOwn(preparationLabels, reason) && (
                    <li key={index}>
                      {name} — {preparationLabels[reason]}
                    </li>
                  ),
              )}
            </ul>
            {responseProfiles.length > 0 &&
              responseCheckList(responseProfiles, "応答確認が必要なモデル")}
            {snapshot.residents.some(
              (resident) =>
                resident.assessmentExecutionId && present.has(resident.id),
            ) && (
              <button type="button" onClick={onRecovery}>
                持続力評価の復旧へ
              </button>
            )}
            <button type="button" onClick={onManage}>
              箱庭の準備へ
            </button>
          </ActionDialog>
        )}
        {onPreparation && snapshot.observationPreparation && (
          <button type="button" onClick={onPreparation}>
            観察をはじめる準備
          </button>
        )}
        {stoppedResponseProfiles.length === 1 &&
          renderResponseCheck(stoppedResponseProfiles[0])}
        {stoppedResponseProfiles.length > 1 && (
          <ActionDialog
            title="応答を確認するモデルを選ぶ"
            buttonLabel="モデルの応答確認"
            busy={busy || snapshot.busy}
            closeOnSuccess={false}
          >
            {responseCheckList(
              stoppedResponseProfiles,
              "参加中の住人が使うモデル",
            )}
          </ActionDialog>
        )}
        {snapshot.catalog.world && (
          <button
            type="button"
            disabled={busy}
            title="準備済みの住人にお手入れを届けます。外部送信はありません。"
            onClick={() => void onCare()}
          >
            お手入れ
          </button>
        )}
        <div className="observer-mail">
          <button
            ref={opener}
            className="envelope-button"
            aria-label="話題の種や情景を届ける"
            title="話題の種や情景を届ける"
            disabled={busy || sending}
            onClick={() => {
              setOpenedAt(feedback.version);
              const operationContext = snapshot.operationContext;
              setSceneTarget(
                world && place && operationContext
                  ? {
                      worldId: world.id,
                      placeId: place.id,
                      worldName: world.name,
                      placeName: place.name,
                      operationContext: { ...operationContext },
                    }
                  : null,
              );
              if (!world || !place || !operationContext) setMailKind("Theme");
              dialog.current?.showModal();
            }}
          >
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <rect x="3" y="5" width="18" height="14" rx="2" />
              <path d="m3 6 9 7 9-7" />
            </svg>
          </button>
        </div>
      </div>
      {historyService && world && place && bookmarkTarget && (
        <ObservationBookmarks
          target={bookmarkTarget}
          scope={{ worldId: world.id, placeId: place.id }}
          scopeName={`${world.name} / ${place.name}`}
          service={historyService}
          close={() => setBookmarkTarget(null)}
          showContext={log.showContext}
        />
      )}
      <dialog
        ref={dialog}
        className="theme-dialog"
        aria-labelledby="observer-mail-title"
        onCancel={(event) => {
          if (sending) event.preventDefault();
        }}
        onClose={() => opener.current?.focus()}
      >
        <h2 id="observer-mail-title">
          {sceneSelected ? "情景を届ける" : "話題の種を届ける"}
        </h2>
        {feedback.error && feedback.version > openedAt && (
          <p role="alert" className="error">
            {feedback.error}
          </p>
        )}
        {sceneSelected ? (
          <>
            <p>
              届け先 {sceneTarget?.worldName} ／ {sceneTarget?.placeName}
            </p>
            <p>次のターンで住人に届き、正常に終わると記録に表示されます。</p>
            {targetChanged && (
              <p role="alert" className="error">
                観察先または実行状態が変わりました。封筒を開き直して届け先を確認してください。
              </p>
            )}
          </>
        ) : (
          <p>
            受け付けた話題はすぐに記録に表示され、住人には次の会話から届きます。
          </p>
        )}
        <form
          onSubmit={(event) => {
            event.preventDefault();
            if (busy || submission.current || sceneInvalid) return;
            const text = String(
              new FormData(event.currentTarget).get("theme") ?? "",
            );
            submission.current = true;
            setSending(true);
            let work: Promise<boolean>;
            if (sceneSelected && sceneTarget) {
              const { worldId, placeId, operationContext } = sceneTarget;
              work = onScene({
                worldId,
                placeId,
                operationContext,
                text: text.trim(),
              });
            } else {
              work = onTheme(text);
            }
            void work
              .then((ok) => {
                if (ok) {
                  setMailText("");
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
            届けるもの
            <select
              value={mailKind}
              disabled={busy || sending}
              onChange={(event) =>
                setMailKind(
                  event.currentTarget.value === "Scene" ? "Scene" : "Theme",
                )
              }
            >
              <option value="Theme">話題の種</option>
              <option value="Scene" disabled={!sceneTarget}>
                情景
              </option>
            </select>
          </label>
          <label>
            {sceneSelected ? "情景" : "話題"}
            <textarea
              name="theme"
              required
              maxLength={sceneSelected ? undefined : 4000}
              aria-describedby="theme-length"
              value={mailText}
              onChange={(event) => setMailText(event.currentTarget.value)}
              disabled={busy || sending}
            />
          </label>
          <small id="theme-length">{mailLength} / 4000 文字</small>
          <button type="submit" disabled={busy || sending || sceneInvalid}>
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
