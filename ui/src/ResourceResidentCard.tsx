import { useCallback, useEffect, useId, useRef, useState } from "react";
import type { ReactNode, RefObject } from "react";
import { ActionDialog } from "./ActionDialog.js";
import { CommandTarget, InlineCommandFeedback } from "./CommandFeedback.js";
import { residentModelStatus } from "./resourceResidentModel.js";
import { AgentAvatar } from "./AgentAvatar.js";
import { ResidentDeletion } from "./ResidentDeletion.js";
import { distinctName } from "./WorldSetFiles.js";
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
import type {
  Agent,
  GardenResident,
  ManagedResident,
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

type ResidentIdentity = Pick<
  GardenResident,
  "id" | "name" | "iconDataUrl" | "present"
> & {
  worldId: string | null;
  placeId: string | null | undefined;
  modelProfileId?: Agent["modelProfileId"];
};

export function ResourceResidentCard({
  identity,
  agent,
  displayName,
  resident,
  managed,
  membership,
  scopedActions,
  snapshot,
  snapshotStale,
  service,
  busy,
  command,
  onNavigate,
  guideTarget,
  listHeading,
}: {
  identity: ResidentIdentity;
  agent?: Agent;
  displayName: string;
  resident: Resident | undefined;
  managed?: ManagedResident;
  membership?: ReactNode;
  scopedActions: boolean;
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

  const { id, worldId, placeId, present } = identity;
  const catalog = snapshot.editingCatalog;
  const appliedAgent =
    agent &&
    snapshot.catalog.agents.find((a) => a.id === id && a.worldId === worldId);
  const modelProfileId = agent ? agent.modelProfileId : identity.modelProfileId;
  const modelStatus =
    modelProfileId === undefined && !snapshotStale
      ? ({ kind: "unknown", text: "使用モデルを確認できません" } as const)
      : residentModelStatus(
          snapshot,
          { id, worldId, modelProfileId: modelProfileId ?? null },
          snapshotStale,
        );
  const effectiveProfileId =
    modelStatus.kind === "assigned" ? modelStatus.profileId : undefined;
  const profile = catalog.profiles.find((p) => p.id === effectiveProfileId);
  const model =
    agent && effectiveProfileId
      ? modelPreparation(snapshot, effectiveProfileId, snapshotStale)
      : undefined;
  const modelDetail =
    modelStatus.kind === "assigned" &&
    (!model?.ready || !snapshot.realInferenceEnabled)
      ? model?.detail
      : undefined;
  const modelAction =
    appliedAgent?.revision !== agent?.revision ? undefined : model?.action;
  const stopped =
    snapshot.lifecycle === "Stopped" && !snapshot.runIntent && !snapshot.busy;
  const otherPlace = placeId != null && placeId !== catalog.place?.id;
  const unplaced = managed !== undefined && placeId == null;
  const worlds = snapshot.observationWorlds ?? [];
  const worldIndex = worlds.findIndex((item) => item.id === worldId);
  const places = worlds[worldIndex]?.places ?? [];
  const placeIndex = places.findIndex((item) => item.id === placeId);
  const placement = places[placeIndex];
  const worldName =
    worldId === null
      ? "世界未所属"
      : worldIndex >= 0
        ? distinctName(worlds, worldIndex)
        : catalog.world?.id === worldId
          ? catalog.world.name
          : worldId;
  const placeName =
    placeId === undefined
      ? "配置先を確認できません"
      : placeId === null
        ? "場未配置"
        : placeIndex >= 0
          ? distinctName(places, placeIndex)
          : catalog.place?.id === placeId
            ? catalog.place.name
            : placeId;
  const participant = placement?.participants?.find((item) => item.id === id);
  const attendance =
    managed || !agent || !otherPlace
      ? present
      : placement?.participants
        ? Boolean(participant)
        : undefined;
  const participation =
    attendance === undefined
      ? "在席状況を確認できません"
      : attendance
        ? "在席中"
        : placeId === null
          ? "未参加"
          : otherPlace && !managed
            ? "不在"
            : "招待待ち";
  const assessmentState = resident?.assessmentState ?? managed?.assessmentState;
  const staminaState =
    staminaStatuses[assessmentState ?? ""] ?? "確認できません";
  const gauge =
    resident?.gauge?.ratio != null
      ? resident.gauge
      : {
          ratio: null,
          label:
            assessmentState === "Pending"
              ? "未評価"
              : assessmentState === "Evaluating"
                ? "評価中"
                : "元気を確認できません",
        };
  const memoryState = resident?.memoryAssessmentState
    ? memoryStatuses[resident.memoryAssessmentState]
    : "確認できません";
  const unassigned =
    managed?.worldId === null && managed.definition.markdown !== null
      ? {
          ...managed.definition,
          worldId: "",
          markdown: managed.definition.markdown,
        }
      : undefined;
  const editableDefinition = scopedActions ? (agent ?? unassigned) : unassigned;
  const memoryGuide = "memory:" + id;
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
    : "staminaRecovery:" + id;
  const memoryRecoveryTarget = snapshot.accountingExecutions.some(
    ({ executionId }) => executionId === memoryExecution,
  )
    ? "usageRecovery:" + memoryExecution
    : undefined;
  const canConfirmMemory = Boolean(
    scopedActions &&
    agent &&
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
                  service.assessMemoryTraits(id, memoryConfirmation.consent),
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

  const localPreparation = Boolean(
    agent &&
    modelStatus.kind === "assigned" &&
    model?.ready &&
    resident &&
    assessmentState === "Assessed" &&
    !staminaNotice &&
    !staminaExecution &&
    resident.memoryAssessmentState === "Assessed" &&
    !memoryEvaluating &&
    !staminaConfirmationOpen,
  );
  const preparation = agent
    ? localPreparation
      ? "準備済み"
      : "準備待ち"
    : worldId === null ||
        modelStatus.kind === "unset" ||
        assessmentState === "Pending" ||
        assessmentState === "Evaluating"
      ? "準備待ち"
      : "準備状況を確認できません";

  return (
    <CommandTarget
      as="article"
      className="resident-card"
      data-resident-id={id}
      revision={JSON.stringify([
        worldId,
        placeId,
        id,
        agent?.revision ?? managed?.definition.revision,
      ])}
    >
      <div className="resident-card-heading">
        <h3>
          <AgentAvatar
            name={identity.name}
            iconDataUrl={
              agent?.iconDataUrl ??
              identity.iconDataUrl ??
              participant?.iconDataUrl
            }
          />
          <span className="resident-card-name">{displayName}</span>
        </h3>
        <ActionDialog
          title={displayName + "の設定"}
          guideTarget={"resident:" + id}
          buttonLabel="設定を見る"
          busy={busy}
          disabled={Boolean(
            unassigned &&
            (snapshot.lifecycle !== "Stopped" || snapshot.runIntent),
          )}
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
          {scopedActions && agent ? (
            <ResourceResidentEditor
              key={id + ":" + agent.revision}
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
          ) : unassigned ? (
            <ResourceResidentEditor
              key={unassigned.revision}
              value={unassigned}
              worldId=""
              defaultModelProfileId={
                snapshot.settings.defaultResidentModelProfileId
              }
              profiles={snapshot.catalog.profiles}
              connections={snapshot.catalog.connections}
              busy={busy}
              saveDefinition={(operation, value) =>
                command(
                  () =>
                    service.saveManagedResident(
                      operation,
                      value,
                      snapshot.operationContext,
                    ),
                  "住人の設定を保存しました。",
                  undefined,
                  true,
                  { completion: "save-resident" },
                )
              }
            />
          ) : (
            <p>
              {worldId === null
                ? "住人の設定を確認できません。"
                : "設定の変更や評価は、対象の場を観察先に切り替えて行ってください。"}
            </p>
          )}
          {memoryInDetails && memoryAssessment}
        </ActionDialog>
      </div>
      <div className="resident-card-status">
        <span>{preparation}</span>
        <span className="resident-participation">{participation}</span>
      </div>
      <dl className="resident-card-facts">
        <div>
          <dt>元気</dt>
          <dd>
            <ResourceGauge name={displayName} gauge={gauge} />
          </dd>
        </div>
        <div>
          <dt>所属世界</dt>
          <dd>{worldName}</dd>
        </div>
        <div>
          <dt>配置先</dt>
          <dd>{placeName}</dd>
        </div>
        <div>
          <dt>使用モデル</dt>
          <dd>{modelStatus.text}</dd>
        </div>
      </dl>
      {(!localPreparation ||
        modelDetail ||
        (!memoryInDetails && memoryAssessment)) && (
        <div className="resident-card-readiness">
          {!agent ? (
            worldId === null ? (
              <>
                {unassigned && modelStatus.kind === "unset" && (
                  <p>「設定を見る」でモデルを選んでください。</p>
                )}
                <p>評価の準備を進めるには、所属する世界を指定してください。</p>
              </>
            ) : (
              <>
                {assessmentState && assessmentState !== "Assessed" && (
                  <p>持続力：{staminaState}</p>
                )}
                <p>
                  準備の詳細は、所属世界の場を観察先に選んで確認してください。
                </p>
              </>
            )
          ) : (
            <>
              {modelStatus.kind === "unset" && (
                <p>「設定を見る」でモデルを選んでください。</p>
              )}
              {modelStatus.kind === "missing" && (
                <p>「設定を見る」で選び直してください。</p>
              )}
              {!resident && model?.ready && <p>評価状況を確認できません。</p>}
              {modelDetail && <p>{modelDetail}</p>}
              {scopedActions && modelAction && (
                <button
                  type="button"
                  disabled={busy || modelAction.unavailable}
                  onClick={() =>
                    onNavigate(
                      "settings",
                      modelAction.target,
                      "settings-connections",
                    )
                  }
                >
                  {modelAction.label}
                </button>
              )}
            </>
          )}
          {agent && resident && resident.assessmentState !== "Assessed" && (
            <p>
              持続力：{staminaExecution ? "前回の評価は未確定" : staminaState}
            </p>
          )}
          {staminaNotice && <p>{staminaNotice}</p>}
          {scopedActions && staminaExecution && (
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
          {scopedActions &&
            agent &&
            (resident?.canAssess || staminaConfirmationOpen) && (
              <ActionDialog
                title={`${displayName}の持続力を評価`}
                guideTarget={`stamina:${id}`}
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
                    busy ||
                    !snapshot.realInferenceEnabled ||
                    !resident?.canAssess
                  }
                  onClick={() =>
                    void command(
                      () => service.assessStamina(id),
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
          {scopedActions && memoryRecovery && (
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
      )}
      {scopedActions && agent && (
        <div className="resident-card-optional">
          {guideTarget === `invite:${id}` && !present && !unplaced ? (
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
                    () => service.setMember(id, true),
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
                  () => service.setMember(id, !present),
                  present ? "退出を受け付けました。" : "招待を受け付けました。",
                )
              }
            >
              {present ? "場から退出" : "場に招く"}
            </button>
          )}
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
                  <p>移動・複製には観察の停止が必要です。</p>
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
            </div>
          </div>
        </div>
      )}
      {(managed || editableDefinition) && (
        <div className="resident-card-actions">
          {membership}
          {editableDefinition && (
            <div className="resident-card-correction">
              <DefinitionCorrection
                definition={editableDefinition}
                definitionName="SOUL"
                operationContext={snapshot.operationContext}
                stopped={
                  agent
                    ? stopped
                    : snapshot.lifecycle === "Stopped" && !snapshot.runIntent
                }
                busy={busy}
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
          )}
          {managed && (
            <div className="resident-card-delete">
              <ResidentDeletion
                resident={managed}
                displayName={displayName}
                snapshot={snapshot}
                service={service}
                busy={busy}
                command={command}
                onDeleted={() => listHeading.current?.focus()}
              />
            </div>
          )}
        </div>
      )}
      <InlineCommandFeedback />
    </CommandTarget>
  );
}
