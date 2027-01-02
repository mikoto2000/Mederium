import { useContext, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { ReactNode, RefObject } from "react";
import type {
  AutoEvaluationItem,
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
import { ActionDialog, CommandFeedbackContext } from "./ActionDialog.js";
import {
  beginCommandDialog,
  InlineCommandFeedback,
  SnapshotRefreshFeedback,
} from "./CommandFeedback.js";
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
  BudgetMissing: "接続先とモデルを確認してください。",
  SendingDisabled: "送信先を確認して、外部送信を有効にしてください。",
  ClockReviewRequired: "期間と時計を確認してください。",
  AccountingReviewRequired: "利用実績や期間の確認が必要です。",
  ParticipantMissing: "住人の準備を終え、場へ招いてください。",
  ParticipantsUnready: "参加中の住人に準備が必要です。",
  ResidentModelMissing: "使用するモデルを選んでください。",
  ResidentAssessmentMissing: "持続力の評価を確認してください。",
  ResidentMemoryAssessmentMissing: "住人の記憶特性の評価を確認してください。",
  ResidentCredentialMissing: "接続先のキー登録を確認してください。",
  ResidentConnectionUnready: "送信先の承認や接続保留を確認してください。",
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

export const observationPreparationLabels: Record<string, string> = {
  ...preparationLabels,
  ParticipantsUnready:
    "参加中の住人に準備が必要です。観察を始めると、未評価の住人は自動で準備します。",
  ResidentAssessmentMissing:
    "持続力を評価します。観察を始める操作で、未評価の住人をまとめて準備します。",
  ResidentMemoryAssessmentMissing:
    "記憶特性を評価します。観察を始める操作で、未評価の住人をまとめて準備します。",
};
/** Reasons above that the explicit start prepares itself. */
const startPreparedReasons = new Set([
  "ResidentAssessmentMissing",
  "ResidentMemoryAssessmentMissing",
]);
export function observationPreparationMessages(snapshot: Snapshot) {
  const messages: string[] = [];
  for (const reason of snapshot.startPreparation ?? []) {
    if (startPreparedReasons.has(reason)) continue;
    const message = Object.hasOwn(observationPreparationLabels, reason)
      ? observationPreparationLabels[reason]
      : null;
    if (message) messages.push(message);
  }
  if (!snapshot.realInferenceEnabled && messages.length === 0)
    messages.push(preparationLabels.InferenceUnavailable);
  // When the explicit start has pending evaluations, the aggregate
  // "participants need preparation" reason is explained by the consent dialog
  // and the progress list instead of blocking the start.
  if ((snapshot.autoEvaluationPending ?? []).length > 0) {
    const index = messages.indexOf(
      observationPreparationLabels.ParticipantsUnready,
    );
    if (index >= 0) messages.splice(index, 1);
  }
  return messages;
}
export function autoEvaluationKindLabel(kind: string) {
  return kind === "memoryTraits" ? "記憶特性" : "持続力";
}
export function AutoEvaluationConsent({
  items,
  profiles,
  connections,
}: {
  items: AutoEvaluationItem[];
  profiles: Profile[];
  connections: { id: string; name: string }[];
}) {
  const recipients = new Map<string, { connection: string; model: string }>();
  for (const profile of profiles ?? []) {
    const connection = connections?.find((c) => c.id === profile.connectionId);
    if (connection)
      recipients.set(profile.id, {
        connection: connection.name,
        model: profile.modelId,
      });
  }
  return (
    <div aria-label="観察開始時の自動評価">
      <p>
        観察を始めると、この場の未評価の住人を順番に評価してから通常会話を始めます。評価ごとに送信先を確認し、各住人・各種類につき最大1回だけ送信します。接続先でAPI利用料金が発生する場合があります。
      </p>
      <ul>
        {items.map((item) => (
          <li key={`${item.agentId}-${item.kind}`}>
            {item.name} — {autoEvaluationKindLabel(item.kind)}の評価
          </li>
        ))}
      </ul>
      <ul aria-label="送信先">
        {[...recipients.values()].map((recipient, index) => (
          <li key={index}>
            {recipient.connection} / {recipient.model}
          </li>
        ))}
      </ul>
      <p>本人の設定（SOUL）など、評価に必要な情報を送信します。</p>
    </div>
  );
}
export function AutoEvaluationProgressView({
  progress,
}: {
  progress: {
    state: string;
    items: { agentId: string; name: string; kind: string }[];
    completed: number;
    current: number | null;
    reason: string | null;
  };
}) {
  if (!Array.isArray(progress?.items)) return null;
  return <AutoEvaluationProgressBody progress={progress} />;
}
function AutoEvaluationProgressBody({
  progress,
}: {
  progress: {
    state: string;
    items: { agentId: string; name: string; kind: string }[];
    completed: number;
    current: number | null;
    reason: string | null;
  };
}) {
  const total = progress.items.length;
  const stopped = progress.reason;
  return (
    <div
      className="observer-auto-evaluation"
      role="status"
      aria-live="polite"
      aria-label="観察前の自動評価"
    >
      <small>
        観察前の自動評価 · 完了 {progress.completed} / {total}
      </small>
      <ul>
        {progress.items.map((item, index) => {
          const done = index < progress.completed;
          const current = !stopped && progress.current === index;
          const failed = Boolean(stopped) && progress.current === index;
          return (
            <li
              key={`${item.agentId}-${item.kind}`}
              data-state={
                done
                  ? "done"
                  : failed
                    ? "failed"
                    : current
                      ? "current"
                      : "waiting"
              }
            >
              {item.name} — {autoEvaluationKindLabel(item.kind)} ·{" "}
              {done
                ? "完了"
                : failed
                  ? "失敗・要再開"
                  : current
                    ? "実行中"
                    : "未実施"}
            </li>
          );
        })}
      </ul>
      {stopped && (
        <p role="alert">
          評価を中断しました。残りは送信していません。接続と利用実績を確認して、もう一度「
          {progress.state === "completed" ? "再開する" : "観察を始める"}
          」から見直してください。
        </p>
      )}
    </div>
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

export function observationStopReason(snapshot: Snapshot) {
  return !snapshot.runIntent &&
    !snapshot.busy &&
    ["Paused", "Stopped", "Error"].includes(snapshot.lifecycle)
    ? snapshot.lastError
    : null;
}

export function ResourceObserver({
  snapshot,
  evaluationStatus,
  worldTree,
  worldName,
  placeName,
  windowModeControl,
  readingSession,
  loadHistory,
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
  notice,
  windowError,
  renderResponseCheck,
}: {
  snapshot: Snapshot;
  evaluationStatus?: ReactNode;
  worldTree?: ReactNode;
  worldName?: string;
  placeName?: string;
  windowModeControl?: ReactNode;
  readingSession?: RefObject<ObservationReadingSession>;
  loadHistory?: ResourceApplicationService["observationHistory"];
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
  notice?: ReactNode;
  windowError?: string;
  renderResponseCheck: (profile: Profile) => ReactNode;
}) {
  const log = useObservationReading(snapshot, loadHistory, readingSession);
  const rows = useMemo(() => observationTimeline(log.events), [log.events]);
  const dialog = useRef<HTMLDialogElement>(null);
  const opener = useRef<HTMLButtonElement>(null);
  const feedback = useContext(CommandFeedbackContext);
  const mailResult = feedback.result;
  const mailError =
    mailResult?.origin.dialog === dialog.current &&
    mailResult?.origin.opening === dialog.current?.dataset.commandOpening
      ? mailResult?.error
      : undefined;
  const [mailKind, setMailKind] = useState<"Theme" | "Scene">("Theme");
  const [mailText, setMailText] = useState("");
  const [sceneTarget, setSceneTarget] = useState<Omit<
    SceneDraft,
    "text"
  > | null>(null);
  const [sending, setSending] = useState(false);
  const submission = useRef(false);
  const consentDialog = useRef<HTMLDialogElement>(null);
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

  const stopReason = observationStopReason(snapshot);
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
  const preparation = observationPreparationMessages(snapshot);
  // Unassessed residents are prepared by the explicit start itself, so the
  // missing-assessment reasons no longer block the start button.
  const startUnavailable = !snapshot.runIntent && preparation.length > 0;
  const autoProgress = snapshot.autoEvaluation ?? null;
  const autoPending = snapshot.autoEvaluationPending ?? [];
  const autoPreparing = !snapshot.runIntent && autoPending.length > 0;
  const startNeedsConsent = !snapshot.runIntent && autoPending.length > 0;
  return (
    <section className="simulation" aria-label="箱庭の観察">
      <InlineCommandFeedback />
      {windowError && (
        <p className="error" role="alert">
          {windowError}
        </p>
      )}
      {stopReason && (
        <div id="observation-stop-reason">
          <p role="alert" className="error">
            <strong>停止した理由</strong>
            {" · "}
            {stopReason === "GateClosed"
              ? "詳しい停止理由は不明です。"
              : stopMessage}
          </p>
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
        <span>
          世界　{worldName ?? snapshot.catalog.world?.name ?? "未登録"}
          {" ／ "}
          場　{placeName ?? snapshot.catalog.place?.name ?? "未登録"}
        </span>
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
        {windowModeControl}
      </div>
      {snapshot.lifecycle === "Dormant" && (
        <p className="notice">
          世界は休眠中です。利用実績と接続の状態を確認してください。
        </p>
      )}
      {tokens?.admissionBlocked && (
        <div className="observer-world-budget">
          <small>
            確定した利用の計上処理を確認するまで、新しい会話を待機します。
          </small>
          <button type="button" onClick={onRecovery}>
            復旧を確認する
          </button>
        </div>
      )}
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
        {worldTree}
        <div
          className="timeline"
          role="log"
          aria-label="場の出来事"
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
            観察に必要な準備 · {preparation[0]}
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
        {autoProgress && <AutoEvaluationProgressView progress={autoProgress} />}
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
            onClick={() => {
              if (!snapshot.runIntent && startNeedsConsent)
                consentDialog.current?.showModal();
              else void onControl(snapshot.runIntent ? "Pause" : "Start");
            }}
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
            <p>履歴・記憶・未確定の利用は保持されます。</p>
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
        {(startUnavailable || evaluationStatus) && (
          <ActionDialog
            title="観察の準備を確認"
            buttonLabel={startUnavailable ? "準備を確認" : "この場の評価状況"}
            busy={busy}
            closeOnSuccess={false}
          >
            {evaluationStatus}
            {startUnavailable && (
              <>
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
              </>
            )}
          </ActionDialog>
        )}
        <dialog
          ref={consentDialog}
          className="action-dialog"
          aria-labelledby="observation-start-consent-title"
        >
          <div className="dialog-heading">
            <h2 id="observation-start-consent-title">観察を始める</h2>
            <button
              type="button"
              aria-label="観察を始めるを閉じる"
              onClick={() => consentDialog.current?.close()}
            >
              閉じる
            </button>
          </div>
          <AutoEvaluationConsent
            items={autoPending}
            profiles={snapshot.catalog.profiles}
            connections={snapshot.catalog.connections}
          />
          <button
            type="button"
            disabled={busy}
            onClick={(event) => {
              const dialog = event.currentTarget.closest("dialog");
              void onControl("Start").then(() => dialog?.close());
            }}
          >
            送信先を確認して開始する
          </button>
        </dialog>
        {onPreparation && (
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
              "確認する接続先とモデルを選んでください",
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
              const operationContext = snapshot.operationContext;
              setSceneTarget(
                world && place && operationContext
                  ? {
                      worldId: world.id,
                      placeId: place.id,
                      operationContext: { ...operationContext },
                    }
                  : null,
              );
              if (!world || !place || !operationContext) setMailKind("Theme");
              beginCommandDialog(dialog.current);
            }}
          >
            <svg viewBox="0 0 24 24" aria-hidden="true">
              <rect x="3" y="5" width="18" height="14" rx="2" />
              <path d="m3 6 9 7 9-7" />
            </svg>
          </button>
        </div>
        {notice}
      </div>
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
        {mailError && (
          <p role="alert" className="error">
            {mailError}
          </p>
        )}
        <SnapshotRefreshFeedback />
        {sceneSelected ? (
          <>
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
