import { useCallback, useEffect, useId, useRef, useState } from "react";
import type { RefObject } from "react";
import { ActionDialog } from "./ActionDialog.js";
import { CommandTarget, InlineCommandFeedback } from "./CommandFeedback.js";
import { AgentAvatar } from "./AgentAvatar.js";
import { ResidentTransferControl } from "./ResidentTransferControl.js";
import {
  DefinitionCorrection,
  ResourceRecipient,
  ResourceResidentEditor,
} from "./ResourceEditors.js";
import type {
  ResourceCommand,
  ResourceNavigation,
} from "./ResourceManagement.js";
import { ResourceGauge } from "./ResourceObserver.js";
import {
  modelPreparation,
  staminaAssessmentNotice,
} from "./ResourcePreparation.js";
import { residentModelStatus } from "./resourceResidentModel.js";
import type {
  Agent,
  MemoryTraitConsent,
  Resident,
  ResourceApplicationService,
  Snapshot,
} from "./resourceApplication.js";

const staminaStatuses: Record<string, string> = {
  Pending: "未評価",
  Evaluating: "評価中",
  Assessed: "評価済み",
};

const memoryStatuses: Record<
  NonNullable<Resident["memoryAssessmentState"]>,
  string
> = {
  Pending: "評価待ち",
  Provisional: "暫定容量を使用中",
  Assessed: "評価済み",
  Failed: "今回の評価を確定できませんでした",
  ReviewRequired: "利用実績の確認が必要",
  SettlementRequired: "精算待ち",
  SettledUnapplied: "精算済み・今回の容量は未確定",
};

export function ResourceResidentCard({
  agent,
  displayName,
  resident,
  present,
  snapshot,
  snapshotStale,
  service,
  busy,
  command,
  onNavigate,
  guideTarget,
  listHeading,
}: {
  agent: Agent;
  displayName: string;
  resident: Resident | undefined;
  present: boolean;
  snapshot: Snapshot;
  snapshotStale: boolean;
  service: ResourceApplicationService;
  busy: boolean;
  command: ResourceCommand;
  onNavigate: ResourceNavigation;
  guideTarget?: string;
  listHeading: RefObject<HTMLHeadingElement | null>;
}) {
  const [expanded, setExpanded] = useState(false);
  const [memoryConfirmation, setMemoryConfirmation] = useState<{
    inDetails: boolean;
    consent: MemoryTraitConsent;
    catalog: Snapshot["catalog"];
    profileId: string;
  } | null>(null);
  const [staminaConfirmationOpen, setStaminaConfirmationOpen] = useState(false);
  const [memoryEvaluating, setMemoryEvaluating] = useState(false);
  const menuId = useId();
  const menu = useRef<HTMLDivElement>(null);
  const menuButton = useRef<HTMLButtonElement>(null);
  const returnFocus = useCallback(() => {
    (menuButton.current ?? listHeading.current)?.focus();
  }, [listHeading]);
  const disclosure = { expanded, close: () => setExpanded(false), returnFocus };
  useEffect(() => {
    if (!expanded) return;
    function closeOutside(event: PointerEvent) {
      if (!menu.current?.contains(event.target as Node)) setExpanded(false);
    }
    document.addEventListener("pointerdown", closeOutside);
    return () => document.removeEventListener("pointerdown", closeOutside);
  }, [expanded]);

  const catalog = snapshot.editingCatalog;
  const modelStatus = residentModelStatus(snapshot, agent, snapshotStale);
  const effectiveProfileId =
    modelStatus.kind === "assigned" ? modelStatus.profileId : undefined;
  const profile = catalog.profiles.find((p) => p.id === effectiveProfileId);
  const appliedAgent = snapshot.catalog.agents.find((a) => a.id === agent.id);
  const model = effectiveProfileId
    ? modelPreparation(snapshot, effectiveProfileId, snapshotStale)
    : undefined;
  const modelDetail =
    modelStatus.kind === "assigned" &&
    (!model?.ready || !snapshot.realInferenceEnabled)
      ? model?.detail
      : undefined;
  const waitingForSettings = appliedAgent?.revision !== agent.revision;
  const modelAction = waitingForSettings ? undefined : model?.action;
  const stopped =
    snapshot.lifecycle === "Stopped" && !snapshot.runIntent && !snapshot.busy;
  const otherPlace =
    resident?.placeId != null && resident.placeId !== catalog.place?.id;
  const unplaced =
    snapshot.managedResidents !== undefined && resident?.placeId == null;
  const placement = otherPlace
    ? snapshot.observationWorlds
        ?.find((item) => item.id === agent.worldId)
        ?.places.find((item) => item.id === resident.placeId)
    : undefined;
  const confirmedPresent = placement?.participants?.some(
    (participant) => participant.id === agent.id,
  );
  const placementStatus =
    confirmedPresent === undefined
      ? ""
      : confirmedPresent
        ? "（参加中）"
        : "（未参加）";
  const participation = otherPlace
    ? `配置先：${placement?.name ?? "別の場"}${placementStatus}`
    : present
      ? (catalog.place?.name ?? "場") + "に参加中"
      : unplaced
        ? "場未配置"
        : "招待待ち";
  const staminaState =
    staminaStatuses[resident?.assessmentState ?? ""] ?? "準備待ち";
  const memoryState = resident?.memoryAssessmentState
    ? memoryStatuses[resident.memoryAssessmentState]
    : "準備待ち";
  const memoryGuide = "memory:" + agent.id;
  const memoryInDetails =
    memoryConfirmation?.inDetails ??
    (resident?.memoryAssessmentState === "Assessed" &&
      guideTarget !== memoryGuide);
  const staminaExecution = resident?.assessmentExecutionId;
  const staminaNotice = staminaAssessmentNotice(
    resident?.assessmentBlockReason,
  );
  const memoryExecution = resident?.memoryAssessmentExecutionId;
  const memoryRecovery =
    resident?.memoryAssessmentState === "ReviewRequired" ||
    resident?.memoryAssessmentState === "SettlementRequired";
  const staminaRecoveryTarget = snapshot.accountingExecutions.some(
    ({ executionId, status }) =>
      executionId === staminaExecution && status === "PendingSettlement",
  )
    ? "usageRecovery:" + staminaExecution
    : "staminaRecovery:" + agent.id;
  const memoryRecoveryTarget = snapshot.accountingExecutions.some(
    ({ executionId }) => executionId === memoryExecution,
  )
    ? "usageRecovery:" + memoryExecution
    : undefined;
  const canConfirmMemory = Boolean(
    resident &&
    resident.memoryAssessmentState !== "SettlementRequired" &&
    (resident.memoryAssessmentRevision || memoryConfirmation !== null) &&
    profile &&
    (resident.memoryAssessmentState !== "ReviewRequired" ||
      resident.memoryUnknownExecutionId),
  );
  useEffect(() => {
    if (!canConfirmMemory) setMemoryConfirmation(null);
  }, [canConfirmMemory]);
  const memoryAssessment = canConfirmMemory && resident && profile && (
    <ActionDialog
      title={displayName + "の記憶特性を評価"}
      guideTarget={memoryGuide}
      buttonLabel={
        resident.memoryTraits?.origin === "Assessed"
          ? "記憶特性を再評価"
          : "記憶特性を評価"
      }
      busy={busy}
      disabled={!resident.memoryAssessmentRevision}
      onOpened={() => {
        const assessmentRevision = resident.memoryAssessmentRevision;
        if (!assessmentRevision) return;
        setMemoryConfirmation({
          inDetails: memoryInDetails,
          profileId: profile.id,
          catalog: snapshot.catalog,
          consent: {
            assessmentRevision,
            priorUnknownExecutionId:
              resident.memoryUnknownExecutionId ?? undefined,
          },
        });
      }}
      onClosed={() => setMemoryConfirmation(null)}
    >
      {memoryConfirmation !== null && (
        <>
          <ResourceRecipient
            profileId={memoryConfirmation.profileId}
            profiles={memoryConfirmation.catalog.profiles}
            connections={memoryConfirmation.catalog.connections}
          />
          <p>
            本人の設定（SOUL）を外部へ1回送信し、短期と長期の記憶力を評価します。世界のトークン予算を使用し、接続先でAPI利用料金が発生する場合があります。評価が確定しなければ、現在の容量と記憶を保持します。
          </p>
          {memoryEvaluating && <p role="status">記憶特性を評価しています。</p>}
          {memoryConfirmation.consent.priorUnknownExecutionId && (
            <p>
              前回の利用実績は未確定のまま保持します。今回の評価を別の実行として送信します。
            </p>
          )}
          {memoryConfirmation.consent.assessmentRevision !==
            resident.memoryAssessmentRevision && (
            <p role="alert">
              評価の条件が変わりました。閉じて、新しい評価内容を確認してください。
            </p>
          )}
          {!snapshot.realInferenceEnabled ? (
            <p>この起動環境では外部送信を利用できません。</p>
          ) : snapshot.lifecycle !== "Stopped" || snapshot.runIntent ? (
            <p>観察を停止してから評価を承認してください。</p>
          ) : null}
          <button
            disabled={
              busy ||
              !snapshot.realInferenceEnabled ||
              snapshot.lifecycle !== "Stopped" ||
              snapshot.runIntent ||
              memoryConfirmation.consent.assessmentRevision !==
                resident.memoryAssessmentRevision
            }
            onClick={() => {
              setMemoryEvaluating(true);
              void command(
                () =>
                  service.assessMemoryTraits(
                    agent.id,
                    memoryConfirmation.consent,
                  ),
                "記憶特性の評価結果を確認しました。",
              ).finally(() => setMemoryEvaluating(false));
            }}
          >
            送信先を確認して評価する
          </button>
        </>
      )}
    </ActionDialog>
  );

  return (
    <CommandTarget
      as="article"
      className="resident-card"
      revision={JSON.stringify([
        agent.worldId,
        resident?.placeId,
        agent.id,
        agent.revision,
      ])}
    >
      <div className="resident-card-heading">
        <h4>
          <AgentAvatar name={agent.name} iconDataUrl={agent.iconDataUrl} />
          <span className="resident-card-name">{displayName}</span>
        </h4>
        <div
          className="resident-card-menu"
          ref={menu}
          onBlur={(event) => {
            if (!event.currentTarget.contains(event.relatedTarget))
              setExpanded(false);
          }}
          onKeyDown={(event) => {
            if (expanded && event.key === "Escape") {
              event.preventDefault();
              event.stopPropagation();
              setExpanded(false);
              returnFocus();
            }
          }}
        >
          <button
            ref={menuButton}
            type="button"
            className="resident-card-menu-toggle"
            aria-label={displayName + "のその他の操作"}
            aria-expanded={expanded}
            aria-controls={menuId}
            onClick={() => setExpanded(!expanded)}
          >
            <span aria-hidden="true">⋯</span>
          </button>
          <div
            className="resident-card-menu-actions"
            data-expanded={expanded}
            id={menuId}
          >
            {expanded &&
              (busy || snapshot.busy ? (
                <p role="status">処理が終わるまでお待ちください。</p>
              ) : !stopped ? (
                <p>移動・複製・誤記訂正には観察の停止が必要です。</p>
              ) : null)}
            <ResidentTransferControl
              agent={agent}
              resident={resident}
              snapshot={snapshot}
              service={service}
              busy={busy}
              command={command}
              disclosure={disclosure}
            />
            <DefinitionCorrection
              definition={agent}
              definitionName="SOUL"
              operationContext={snapshot.operationContext}
              stopped={stopped}
              busy={busy}
              disclosure={disclosure}
              save={(value, markdown, context) =>
                command(
                  () =>
                    service.correctDefinition(
                      "Soul",
                      value.id,
                      value.revision,
                      markdown,
                      context,
                    ),
                  "SOULを訂正しました。",
                )
              }
            />
          </div>
        </div>
      </div>
      <ResourceGauge
        name={displayName}
        gauge={resident?.gauge ?? { ratio: null, label: "準備待ち" }}
      />
      <p className="resident-participation">{participation}</p>
      <div className="resident-card-actions">
        {guideTarget === `invite:${agent.id}` && !present && !unplaced ? (
          <ActionDialog
            title={`${displayName}を場に招く`}
            guideTarget={guideTarget}
            busy={busy}
          >
            <p>招く場　{catalog.place?.name}</p>
            <button
              disabled={busy}
              onClick={() =>
                void command(
                  () => service.setMember(agent.id, true),
                  "招待を受け付けました。",
                )
              }
            >
              招待する
            </button>
          </ActionDialog>
        ) : (
          <button
            disabled={busy || otherPlace || unplaced}
            onClick={() =>
              void command(
                () => service.setMember(agent.id, !present),
                present ? "退出を受け付けました。" : "招待を受け付けました。",
              )
            }
          >
            {present ? "場から退出" : "場に招く"}
          </button>
        )}
        <ActionDialog
          title={displayName + "の設定"}
          guideTarget={"resident:" + agent.id}
          buttonLabel="設定を見る"
          busy={busy}
          closeOnSuccess="save-resident"
        >
          <dl>
            <dt>会話モデルの設定</dt>
            <dd>{modelStatus.text}</dd>
            {modelDetail && (
              <>
                <dt>モデルの準備状況</dt>
                <dd>{modelDetail}</dd>
              </>
            )}
            <dt>持続力</dt>
            <dd>{staminaState}</dd>
            <dt>記憶特性</dt>
            <dd>{memoryState}</dd>
          </dl>
          {resident?.memoryTraits && (
            <dl>
              <dt>短期記憶容量</dt>
              <dd>
                {resident.memoryTraits.shortCapacity.toLocaleString("ja-JP")}{" "}
                推定トークン
                {resident.memoryTraits.shortLevel !== null && (
                  <>（短期記憶力 {resident.memoryTraits.shortLevel}）</>
                )}
              </dd>
              <dt>長期記憶容量</dt>
              <dd>
                {resident.memoryTraits.longCapacity.toLocaleString("ja-JP")}{" "}
                推定トークン
                {resident.memoryTraits.longLevel !== null && (
                  <>（長期記憶力 {resident.memoryTraits.longLevel}）</>
                )}
              </dd>
            </dl>
          )}
          {[
            resident?.memoryTraits?.shortBasis,
            resident?.memoryTraits?.longBasis,
          ].some((basis) => basis && basis !== "Supported") && (
            <p>SOULの記述から判断できない項目には標準値を使用しています。</p>
          )}
          {resident?.memoryAssessmentState === "Failed" && (
            <p>
              記憶特性の評価に失敗しました。確定済みの記憶と容量は保持しています。接続とモデルを確認し、停止中にもう一度評価を承認してください。
            </p>
          )}
          {resident?.memoryAssessmentState === "ReviewRequired" && (
            <p>
              前回の利用実績は未確定です。設定の「復旧」で確認してください。通信が中断した場合は対象モデルの応答も確認してください。
            </p>
          )}
          {resident?.memoryAssessmentState === "SettlementRequired" && (
            <p>
              前回の評価は精算待ちです。設定の「復旧」で利用実績を確認してください。
            </p>
          )}
          {resident?.memoryAssessmentState === "SettledUnapplied" && (
            <p>
              前回の利用実績は精算済みです。評価結果は適用されず、既存の容量を保持しています。再評価するには停止して承認してください。追加の利用量や料金が発生する場合があります。
            </p>
          )}
          <ResourceResidentEditor
            key={agent.id + ":" + agent.revision}
            value={agent}
            worldId={agent.worldId}
            defaultModelProfileId={
              snapshot.settings.defaultResidentModelProfileId
            }
            profiles={snapshot.catalog.profiles}
            connections={snapshot.catalog.connections}
            busy={busy}
            save={(value) =>
              command(
                () => service.saveAgent(value),
                "住人の設定を受け付けました。",
                undefined,
                true,
                { completion: "save-resident" },
              )
            }
          />
          {memoryInDetails && memoryAssessment}
        </ActionDialog>
      </div>
      <div className="resident-card-readiness">
        <p>
          {modelStatus.text}
          {modelStatus.kind === "unset" && "「設定を見る」で選んでください。"}
          {modelStatus.kind === "missing" &&
            "「設定を見る」で選び直してください。"}
        </p>
        {modelDetail && <p>{modelDetail}</p>}
        {modelAction && (
          <button
            type="button"
            disabled={busy || modelAction.unavailable}
            onClick={() =>
              onNavigate("settings", modelAction.target, "settings-connections")
            }
          >
            {modelAction.label}
          </button>
        )}
        {resident && resident.assessmentState !== "Assessed" && (
          <p>
            持続力：{staminaExecution ? "前回の評価は未確定" : staminaState}
          </p>
        )}
        {staminaNotice && <p>{staminaNotice}</p>}
        {staminaExecution && (
          <button
            type="button"
            disabled={busy}
            onClick={() =>
              onNavigate("settings", staminaRecoveryTarget, "usage-recovery")
            }
          >
            持続力評価の復旧へ
          </button>
        )}
        {(resident?.canAssess || staminaConfirmationOpen) && (
          <ActionDialog
            title={`${displayName}の持続力を評価`}
            guideTarget={`stamina:${agent.id}`}
            buttonLabel="準備を進める"
            busy={busy}
            disabled={!resident?.canAssess}
            onOpened={() => setStaminaConfirmationOpen(true)}
            onClosed={() => setStaminaConfirmationOpen(false)}
          >
            <ResourceRecipient
              profileId={effectiveProfileId ?? null}
              profiles={snapshot.catalog.profiles}
              connections={snapshot.catalog.connections}
            />
            <p>
              本人の設定（SOUL）を上記の接続先へ1回送ります。世界のトークン予算を使用し、接続先で料金が発生する場合があります。評価が確定すると元気の量に反映します。
            </p>
            {!snapshot.realInferenceEnabled && (
              <p>
                この起動環境では外部送信を利用できないため、持続力を評価できません。
              </p>
            )}
            <button
              disabled={
                busy || !snapshot.realInferenceEnabled || !resident?.canAssess
              }
              onClick={() =>
                void command(
                  () => service.assessStamina(agent.id),
                  "持続力評価の結果を確認しました。",
                )
              }
            >
              1回だけ評価する
            </button>
          </ActionDialog>
        )}
        {memoryEvaluating ? (
          <p role="status">記憶特性：評価中</p>
        ) : (
          resident &&
          resident.memoryAssessmentState !== "Assessed" && (
            <p>記憶特性：{memoryState}</p>
          )
        )}
        {memoryRecovery && (
          <button
            type="button"
            disabled={busy}
            onClick={() =>
              onNavigate("settings", memoryRecoveryTarget, "usage-recovery")
            }
          >
            {resident.memoryAssessmentState === "SettlementRequired"
              ? "記憶特性評価の精算へ"
              : "記憶特性評価の復旧へ"}
          </button>
        )}
        {!memoryInDetails && memoryAssessment}
      </div>
      <InlineCommandFeedback />
    </CommandTarget>
  );
}
