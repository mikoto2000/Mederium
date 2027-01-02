import { useLayoutEffect, useRef } from "react";
import { observationMemoryBlockers } from "./ResourceObserver.js";
import type { ManagementPage } from "./ResourceManagement.js";
import { evaluationUsageGuide } from "./ResourceRecovery.js";
import { discoveryState } from "./resourceModelDiscovery.js";
import type { DiscoveryResults } from "./resourceModelDiscovery.js";
import { residentModelStatus } from "./resourceResidentModel.js";
import { distinctName } from "./WorldSetFiles.js";
import type { FileTransferDestination } from "./SettingsFileTransfer.js";
import type {
  ModelPreparationStatus,
  Resident,
  Snapshot,
} from "./resourceApplication.js";

export type PreparationAction = {
  page: ManagementPage | "observe" | "recovery";
  target?: string;
  fileTransfer?: FileTransferDestination["operation"];
  label: string;
  subject?: string;
  detail?: string;
  unavailable?: boolean;
  editConnectionId?: string;
};

export function staminaAssessmentNotice(
  reason: Resident["assessmentBlockReason"],
) {
  if (reason === "InterruptedInPreviousWorld")
    return "前の世界で持続力評価の通信が中断したため、移住先での新規評価は利用できません。";
}

const modelSteps: Record<
  ModelPreparationStatus,
  { label: string; detail: string }
> = {
  ModelContract: {
    label: "API形式とモデル情報を確認",
    detail: "モデルの能力と上限を確認してください。",
  },
  EnableSending: {
    label: "外部送信を有効にする",
    detail: "送信内容と利用料金を確認してください。",
  },
  ApproveRoute: {
    label: "送信先を承認",
    detail: "現在の送信経路の承認が必要です。",
  },
  RegisterCredential: {
    label: "APIキーを登録",
    detail: "この接続先で使うAPIキーの登録を確認してください。",
  },
  CheckResponse: {
    label: "モデルの応答確認へ",
    detail: "この接続先はモデルの応答確認が必要です。",
  },
  Ready: { label: "", detail: "会話用の接続とモデル設定を確認済み" },
};

function modelPreparationStatus(snapshot: Snapshot, profileId: string) {
  return snapshot.modelPreparation?.find((item) => item.profileId === profileId)
    ?.status;
}

function unaffiliatedModelCheckNotice(snapshot: Snapshot, profileId: string) {
  const status = modelPreparationStatus(snapshot, profileId);
  if (!status) return "モデルの確認状況は不明です。";
  if (status !== "Ready") return modelSteps[status].detail;
}

function observationWorldAvailability(
  worlds: Snapshot["observationWorlds"],
  snapshotStale: boolean,
) {
  if (snapshotStale) return "unavailable";
  if (!worlds) return "notLoaded";
  if (!worlds.length) return "noWorld";
  return worlds.some((world) => world.places.length) ? "unselected" : "noPlace";
}

const unavailableWorldListNotices = {
  unavailable: "最新の世界一覧を読み込めませんでした。",
  notLoaded: "世界一覧をまだ取得できていません。",
};

const observationTargetNotices = {
  ...unavailableWorldListNotices,
  noWorld: "世界を登録すると観察できます。",
  noPlace: "登録済みの世界にはまだ場がありません。箱庭で場を登録してください。",
  unselected: "箱庭で場を選び、「この場を観察する」を押してください。",
};

const modelCheckNotices = {
  ...unavailableWorldListNotices,
  noWorld:
    "世界はまだ登録されていません。モデル確認には箱庭で登録した場を観察先に設定してください。",
  noPlace:
    "登録済みの世界にはまだ場がありません。箱庭で場を登録し、「この場を観察する」を押してください。観察の開始は不要です。",
  unselected:
    "観察する場が未選択です。箱庭で場を選び、「この場を観察する」を押してください。観察の開始は不要です。",
};

export function observationTargetNotice(
  snapshot: Snapshot,
  snapshotStale: boolean,
) {
  return observationTargetNotices[
    observationWorldAvailability(snapshot.observationWorlds, snapshotStale)
  ];
}

export function modelCheckWorldNotice(
  snapshot: Snapshot,
  snapshotStale: boolean,
) {
  return modelCheckNotices[
    observationWorldAvailability(snapshot.observationWorlds, snapshotStale)
  ];
}

export function modelPreparation(
  snapshot: Snapshot,
  profileId: string,
  snapshotStale = false,
) {
  const edited = snapshot.editingCatalog.profiles.find(
    (profile) => profile.id === profileId,
  );
  const applied = snapshot.catalog.profiles.find(
    (profile) => profile.id === profileId,
  );
  const editingConnection = snapshot.editingCatalog.connections.find(
    (item) => item.id === edited?.connectionId,
  );
  const appliedConnection = snapshot.catalog.connections.find(
    (item) => item.id === applied?.connectionId,
  );
  if (!edited) return undefined;
  const subject = `${editingConnection?.name ?? "接続先"} / ${edited.modelId}`;
  if (
    applied?.revision !== edited.revision ||
    appliedConnection?.revision !== editingConnection?.revision
  ) {
    return {
      subject,
      detail: "登録済み。設定の反映を待っています。",
      pending: true,
    };
  }
  const status = modelPreparationStatus(snapshot, profileId);
  if (!status)
    return { subject, detail: "登録済み。準備状況を確認しています。" };
  const step = modelSteps[status];
  const worldNotice =
    !snapshot.catalog.world &&
    (status === "ModelContract" || status === "CheckResponse")
      ? modelCheckWorldNotice(snapshot, snapshotStale)
      : undefined;
  if (status === "Ready")
    return {
      subject,
      detail: snapshot.realInferenceEnabled
        ? step.detail
        : "設定を確認済み。この環境では現在、外部送信を利用できません。",
      ready: true,
    };
  if (status === "CheckResponse" && worldNotice)
    return {
      subject,
      detail: `${step.detail}${worldNotice}`,
      worldNotice,
      requiresWorld: true,
    };
  const targetId =
    status === "ModelContract" || status === "CheckResponse"
      ? profileId
      : edited.connectionId;
  const action: PreparationAction = {
    ...step,
    detail: worldNotice
      ? `${worldNotice}API形式は手動で設定できます。`
      : step.detail,
    subject,
    page: "settings",
    editConnectionId:
      status === "EnableSending" ? undefined : edited.connectionId,
    target:
      status === "EnableSending" ? "EnableSending" : `${status}:${targetId}`,
    unavailable:
      (status === "RegisterCredential" && !snapshot.credentialStorageEnabled) ||
      (["EnableSending", "ApproveRoute", "CheckResponse"].includes(status) &&
        !snapshot.realInferenceEnabled) ||
      (status === "CheckResponse" &&
        (snapshot.runIntent ||
          !["Stopped", "Paused"].includes(snapshot.lifecycle))),
  };
  return { subject, detail: action.detail, action, worldNotice };
}

const assessmentUnknown = "確認できません";
const staminaEvaluationLabels: Record<string, string> = {
  Pending: "未評価",
  Evaluating: "評価中",
  Assessed: "評価済み",
};
const memoryEvaluationLabels = {
  Pending: "未評価",
  Provisional: "未評価",
  Assessed: "評価済み",
  Failed: "前回の評価は失敗で確定",
  ReviewRequired: "利用実績が未確定・復旧が必要",
  SettlementRequired: "精算待ち",
  SettledUnapplied: "精算済み・今回の容量は未確定",
};

function placeEvaluationDetails(snapshot: Snapshot, resident?: Resident) {
  const execution = (id?: string | null) =>
    snapshot.accountingExecutions.find(({ executionId }) => executionId === id);
  const staminaState = resident?.assessmentState;
  const staminaAttempt = resident?.assessmentExecutionId;
  const staminaUsage = execution(staminaAttempt)?.status;
  const staminaNotice = staminaAssessmentNotice(
    resident?.assessmentBlockReason,
  );
  let stamina = assessmentUnknown;
  if (staminaState && Object.hasOwn(staminaEvaluationLabels, staminaState)) {
    stamina = staminaEvaluationLabels[staminaState];
  }
  if (staminaState === "Pending" && staminaAttempt) {
    stamina =
      staminaUsage === "PendingSettlement"
        ? "精算待ち"
        : staminaUsage === "Unknown"
          ? "利用実績が未確定・復旧が必要"
          : "前回の評価結果は未確定・復旧を確認";
  }
  const memoryState = resident?.memoryAssessmentState;
  const memory =
    memoryState && Object.hasOwn(memoryEvaluationLabels, memoryState)
      ? memoryEvaluationLabels[memoryState]
      : assessmentUnknown;
  const origin = resident?.memoryTraits?.origin;
  const capacity =
    origin === "Provisional" || memoryState === "Provisional"
      ? "暫定容量を使用中"
      : origin === "Assessed" && memoryState !== "Assessed"
        ? "評価済みの記憶容量を保持"
        : undefined;
  const olderUnknown =
    resident?.memoryUnknownExecutionId && memoryState !== "ReviewRequired";
  const memoryNeedsRecovery =
    olderUnknown ||
    memoryState === "ReviewRequired" ||
    memoryState === "SettlementRequired";
  const memoryAttempt = resident?.memoryAssessmentExecutionId;
  const memoryRecovery = [
    execution(
      memoryState === "SettlementRequired"
        ? memoryAttempt
        : resident?.memoryUnknownExecutionId,
    ),
    execution(memoryAttempt),
  ].find(
    (row) => row?.status === "Unknown" || row?.status === "PendingSettlement",
  );

  return {
    stamina,
    staminaNotice,
    memory,
    capacity,
    olderUnknown,
    staminaRecovery:
      staminaState === "Pending" && staminaAttempt
        ? ({
            page: "recovery",
            target:
              staminaUsage === "PendingSettlement"
                ? `usageRecovery:${staminaAttempt}`
                : `staminaRecovery:${resident.id}`,
            label: "持続力評価の復旧へ",
          } satisfies PreparationAction)
        : undefined,
    memoryRecovery: memoryNeedsRecovery
      ? ({
          page: "recovery",
          target: memoryRecovery
            ? `usageRecovery:${memoryRecovery.executionId}`
            : evaluationUsageGuide,
          label:
            memoryState === "SettlementRequired"
              ? "記憶特性評価の精算へ"
              : "記憶特性評価の復旧へ",
        } satisfies PreparationAction)
      : undefined,
  };
}

export function PlaceEvaluation({
  snapshot,
  snapshotStale,
  busy,
  onAction,
}: {
  snapshot: Snapshot;
  snapshotStale: boolean;
  busy: boolean;
  onAction: (action: PreparationAction) => void;
}) {
  const { world, place, agents } = snapshot.catalog;
  const target = world && place?.worldId === world.id ? { world, place } : null;
  const managed = snapshot.managedResidents;
  const placed =
    target &&
    managed?.filter(
      ({ definition, worldId, placeId }) =>
        worldId === target.world.id &&
        definition.worldId === worldId &&
        placeId === target.place.id,
    );
  const definitions = managed?.map(({ definition }) => definition) ?? [];
  const button = (action: PreparationAction) => (
    <button
      type="button"
      disabled={busy || snapshot.busy || action.unavailable}
      onClick={() => onAction(action)}
    >
      {action.label}
    </button>
  );
  return (
    <section className="place-evaluation" aria-label="この場の評価状況">
      <h3>この場の評価状況</h3>
      {snapshotStale ? (
        <p>最新の評価状況を取得できません。</p>
      ) : !target ? (
        <p>箱庭で観察する場を選んでください。</p>
      ) : (
        <>
          <p>
            {target.world.name} · {target.place.name}
          </p>
          {!placed ? (
            <p>この場に配置された住人を確認できません。</p>
          ) : !placed.length ? (
            <p>この場に配置された住人はいません。</p>
          ) : (
            placed.map(({ definition, present }) => {
              const id = definition.id;
              const name = distinctName(
                definitions,
                definitions.indexOf(definition),
              );
              const agent = agents.find(
                (item) => item.id === id && item.worldId === target.world.id,
              );
              const resident = snapshot.residents.find(
                (item) => item.id === id && item.placeId === target.place.id,
              );
              const modelStatus = residentModelStatus(
                snapshot,
                definition,
                false,
              );
              const model =
                modelStatus.kind === "assigned"
                  ? modelPreparation(snapshot, modelStatus.profileId)
                  : undefined;
              const details = placeEvaluationDetails(snapshot, resident);
              const reviewRequired = snapshot.setupResidents?.some(
                (item) =>
                  item.agentId === id &&
                  item.status === "ResidentRecoveryRequired",
              );
              const canEvaluate =
                agent &&
                model?.ready &&
                snapshot.realInferenceEnabled &&
                !snapshot.runIntent &&
                !snapshot.settings.worldTokens?.admissionBlocked;
              const canAssessStamina =
                canEvaluate &&
                resident?.canAssess &&
                ["Stopped", "Paused"].includes(snapshot.lifecycle);
              const canAssessMemory =
                canEvaluate &&
                resident?.memoryAssessmentRevision &&
                resident.memoryAssessmentState !== "SettlementRequired" &&
                (resident.memoryAssessmentState !== "ReviewRequired" ||
                  resident.memoryUnknownExecutionId) &&
                snapshot.lifecycle === "Stopped";
              return (
                <article key={id} aria-label={name}>
                  <h4>{name}</h4>
                  <p>{present ? "参加中" : "配置済み・未参加"}</p>
                  <p>{modelStatus.text}</p>
                  {model && !model.ready && <p>{model.detail}</p>}
                  <p>持続力：{details.stamina}</p>
                  {details.staminaNotice && <p>{details.staminaNotice}</p>}
                  <p>記憶特性：{details.memory}</p>
                  {details.capacity && <p>{details.capacity}</p>}
                  {details.olderUnknown && (
                    <p>以前の評価の利用実績が未確定です。</p>
                  )}
                  <div className="place-evaluation-actions">
                    {agent &&
                      button({
                        page: "residents",
                        target: `resident:${id}`,
                        label: "住人の設定を確認",
                      })}
                    {model?.action && button(model.action)}
                    {canAssessStamina &&
                      button({
                        page: "residents",
                        target: `stamina:${id}`,
                        label: "持続力の評価を確認",
                      })}
                    {canAssessMemory &&
                      button({
                        page: "residents",
                        target: `memory:${id}`,
                        label: "記憶特性の評価を確認",
                      })}
                    {details.staminaRecovery && button(details.staminaRecovery)}
                    {details.memoryRecovery && button(details.memoryRecovery)}
                    {reviewRequired &&
                      !details.staminaRecovery &&
                      !details.memoryRecovery &&
                      button({
                        page: "recovery",
                        target: evaluationUsageGuide,
                        label: "利用実績の復旧を確認",
                      })}
                  </div>
                </article>
              );
            })
          )}
        </>
      )}
    </section>
  );
}

export function ResourcePreparation({
  readState,
  onRetryRead,
  missingEditedConnection,
  ...props
}: Parameters<typeof PreparationSteps>[0] & {
  readState: "loading" | "pending" | "failed" | "ready";
  onRetryRead: () => void;
  missingEditedConnection?: boolean;
}) {
  const heading = useRef<HTMLHeadingElement>(null);
  useLayoutEffect(() => heading.current?.focus(), []);
  return (
    <section
      className="settings-card resource-preparation"
      aria-label="観察をはじめる準備"
    >
      <h2 ref={heading} tabIndex={-1}>
        観察をはじめる準備
      </h2>
      {missingEditedConnection && (
        <p className="error" role="alert">
          対象の接続先が見つかりません。現在の準備状況を確認してください。
        </p>
      )}
      {readState === "loading" && (
        <p role="status">保存済みの準備状況を読み込んでいます。</p>
      )}
      {readState === "pending" && (
        <p role="status">
          操作は受け付けました。最新の状態を読み込み直してください。
        </p>
      )}
      {(readState === "failed" ||
        (readState === "ready" && props.snapshotStale)) && (
        <>
          <p role="alert">
            保存済みの準備状況を確認できませんでした。
            {props.snapshotStale &&
              !props.snapshot.catalog.world &&
              modelCheckWorldNotice(props.snapshot, true)}
          </p>
          <button
            type="button"
            onClick={() => {
              heading.current?.focus();
              onRetryRead();
            }}
          >
            状態を読み込み直す
          </button>
        </>
      )}
      {readState === "ready" && <PreparationSteps {...props} />}
    </section>
  );
}

function PreparationSteps({
  snapshot,
  snapshotStale,
  discoveryResults,
  busy,
  onAction,
}: {
  snapshot: Snapshot;
  snapshotStale: boolean;
  discoveryResults: DiscoveryResults;
  busy: boolean;
  onAction: (action: PreparationAction) => void;
}) {
  const { world, place, agents } = snapshot.catalog;
  const editing = snapshot.editingCatalog;
  const models = editing.profiles.map((profile) =>
    modelPreparation(snapshot, profile.id, snapshotStale)!,
  );
  const configured = models.some((model) => model.ready);

  const firstModelAction = models
    .map((model) => model.action)
    .find((action) => action && !action.unavailable);
  const tokens = snapshot.settings.worldTokens;
  const members = new Set(
    snapshot.memberships
      .filter((member) => member.present)
      .map((member) => member.agentId),
  );
  const editingMembers = new Map(
    snapshot.editingMemberships.map((member) => [
      member.agentId,
      member.present,
    ]),
  );
  const issues = snapshot.setupResidents ?? [];
  const residents = new Map(
    snapshot.residents.map((resident) => [resident.id, resident]),
  );
  const modelRequiresWorld = models.some((model) => model.requiresWorld);
  const worldListUnavailable = !world && !snapshot.observationWorlds;
  const registeredWithoutObservation =
    !world && !!snapshot.observationWorlds?.length;
  const worldActions: PreparationAction[] = [];
  if (!worldListUnavailable && registeredWithoutObservation) {
    worldActions.push({ page: "garden", label: "箱庭を開く" });
  } else if (!worldListUnavailable && !editing.world) {
    worldActions.push(
      snapshot.worldSetAvailable
        ? {
            page: "settings",
            fileTransfer: "samples",
            label: "サンプルワールドを選ぶ",
            unavailable: snapshot.lifecycle !== "Stopped" || snapshot.runIntent,
          }
        : { page: "garden", target: "samples", label: "サンプルを確認" },
      { page: "garden", target: "world", label: "自分で世界を登録" },
    );
  } else if (world && !editing.place) {
    worldActions.push({
      page: "garden",
      target: "place",
      label: "場を登録",
      subject: world.name,
    });
  }
  let next: PreparationAction | undefined;
  if (!editing.connections.length) {
    next = {
      page: "settings",
      target: "connection",
      label: "接続先を追加",
    };
  } else if (!models.length) {
    const connection = editing.connections[0];
    const discovery = discoveryState(snapshot, connection, discoveryResults);
    const approving = discovery.needsApproval && snapshot.realInferenceEnabled;
    const registeringKey =
      discovery.needsCredential &&
      snapshot.credentialStorageEnabled &&
      discovery.credential;
    const hasModels =
      discovery.result &&
      "models" in discovery.result &&
      discovery.result.models.length > 0;
    next = {
      page: "settings",
      editConnectionId: connection.id,
      target: approving
        ? `ApproveRoute:${connection.id}`
        : registeringKey
          ? `RegisterCredential:${connection.id}`
          : `profile:${connection.id}`,
      label: approving
        ? "送信先を承認"
        : registeringKey
          ? "APIキーを登録"
          : hasModels
            ? "モデルを選んで登録"
            : discovery.canFetch
              ? "モデル一覧の取得へ"
              : "モデルを登録",
      subject: connection.name,
      unavailable: !discovery.applied,
      detail:
        discovery.reason ??
        (discovery.result && "error" in discovery.result
          ? discovery.result.error
          : undefined),
    };
  } else if (modelRequiresWorld) {
    next = worldActions[0];
  } else if (!configured) {
    next = firstModelAction;
  }
  const settlement = snapshot.observationSettlementExecutionId;
  const settlementExecutions = new Set(
    snapshot.accountingExecutions
      .filter((execution) => execution.status === "PendingSettlement")
      .map((execution) => execution.executionId),
  );
  const settlementAction = (
    id: string | undefined | null,
    label: string,
  ): PreparationAction => ({
    page: "recovery",
    target:
      id && settlementExecutions.has(id) ? `usageRecovery:${id}` : undefined,
    label,
  });
  const [memoryRecovery] = observationMemoryBlockers(snapshot);
  const clockReview = snapshot.startPreparation?.includes(
    "ClockReviewRequired",
  );
  const recovery: PreparationAction = {
    page: "recovery",
    label: "復旧を確認",
    target: clockReview
      ? "clock"
      : settlement
        ? settlementAction(settlement, "復旧を確認").target
        : memoryRecovery
          ? `memoryRecovery:${memoryRecovery.jobId}`
          : undefined,
  };
  const canEvaluate =
    snapshot.realInferenceEnabled &&
    ["Stopped", "Paused"].includes(snapshot.lifecycle) &&
    !snapshot.runIntent;
  const managedResidents = new Map(
    snapshot.managedResidents?.map((resident) => [
      resident.definition.id,
      resident,
    ]),
  );
  const unaffiliatedResidents = [...managedResidents.values()].filter(
    (resident) => resident.worldId === null,
  );
  if (snapshotStale) {
    const residentsWithUnconfirmedModels = [
      ...agents,
      ...unaffiliatedResidents.map(({ definition }) => definition),
    ];
    return (
      <>
        <PlaceEvaluation
          snapshot={snapshot}
          snapshotStale
          busy
          onAction={onAction}
        />
        {residentsWithUnconfirmedModels.length > 0 && (
          <>
            <h3>住人・モデル割り当て</h3>
            <ul>
              {residentsWithUnconfirmedModels.map((resident) => (
                <li key={resident.id}>
                  {resident.name} ·{" "}
                  {residentModelStatus(snapshot, resident, true).text}
                </li>
              ))}
            </ul>
          </>
        )}
      </>
    );
  }
  const unaffiliated = world && place ? unaffiliatedResidents : [];
  const membershipAction = (
    resident: (typeof unaffiliated)[number],
  ): PreparationAction => ({
    page: "residents",
    target: `placement:${resident.definition.id}`,
    label: "所属を設定する",
    subject: resident.definition.name,
    unavailable: snapshot.lifecycle !== "Stopped" || snapshot.runIntent,
  });
  const residentSteps = agents.map((agent) => {
    const issue = issues.find((item) => item.agentId === agent.id);
    const resident = residents.get(agent.id);
    const managed = managedResidents.get(agent.id);
    const placement = managed ? managed.placeId : resident?.placeId;
    const placementStatus =
      placement === null
        ? "場未配置"
        : place && placement !== undefined && placement !== place.id
          ? "別の場に配置済み"
          : undefined;
    const modelStatus = residentModelStatus(snapshot, agent, snapshotStale);
    const model =
      modelStatus.kind === "assigned"
        ? modelPreparation(snapshot, modelStatus.profileId, snapshotStale)
        : undefined;
    const modelDetail =
      modelStatus.kind === "assigned" ? model?.detail : undefined;
    if (
      editing.agents.find((item) => item.id === agent.id)?.revision !==
      agent.revision
    )
      return {
        agent,
        placementStatus,
        modelStatus,
      };
    const placementAction: PreparationAction | undefined =
      placementStatus && place
        ? {
            page: "residents",
            target: `placement:${agent.id}`,
            label: "場に配置する",
            unavailable: snapshot.lifecycle !== "Stopped" || snapshot.runIntent,
          }
        : undefined;
    let action: PreparationAction | undefined;
    if (modelStatus.kind === "unset" || modelStatus.kind === "missing") {
      action = {
        page: "residents",
        target: `resident:${agent.id}`,
        label: "使うモデルを選ぶ",
      };
    } else if (model?.action) {
      action = model.action;
    } else if (resident?.assessmentExecutionId) {
      action = settlementExecutions.has(resident.assessmentExecutionId)
        ? settlementAction(resident.assessmentExecutionId, "持続力評価の精算へ")
        : {
            page: "recovery",
            target: `staminaRecovery:${agent.id}`,
            label: "持続力評価の復旧へ",
          };
    } else if (
      issue?.status === "ResidentAssessmentMissing" &&
      resident?.canAssess
    ) {
      action = {
        page: "residents",
        target: `stamina:${agent.id}`,
        label: "持続力を評価",
        unavailable: !canEvaluate || !!tokens?.admissionBlocked,
      };
    } else if (resident?.memoryAssessmentState === "SettlementRequired") {
      action = settlementAction(
        resident.memoryAssessmentExecutionId,
        "記憶特性評価の精算へ",
      );
    } else if (issue?.status === "ResidentMemoryAssessmentMissing") {
      action = {
        page: "residents",
        target: `memory:${agent.id}`,
        label: "記憶特性を評価",
        unavailable:
          !canEvaluate ||
          snapshot.lifecycle !== "Stopped" ||
          !!tokens?.admissionBlocked ||
          !resident?.memoryAssessmentRevision,
      };
    } else if (
      !placementStatus &&
      !members.has(agent.id) &&
      !editingMembers.get(agent.id) &&
      place
    ) {
      action = {
        page: "residents",
        target: `invite:${agent.id}`,
        label: "場に招く",
      };
    }
    action ??= placementAction;
    return {
      agent,
      placementStatus,
      placementAction,
      action: action && { subject: agent.name, ...action },
      modelStatus,
      modelDetail,
      detail:
        staminaAssessmentNotice(resident?.assessmentBlockReason) ??
        (issue && "準備を確認してください。"),
    };
  });
  const candidateSteps = [
    ...residentSteps.filter(({ agent }) => members.has(agent.id)),
    ...residentSteps.filter(({ agent }) => !members.has(agent.id)),
  ];
  const recoveryNeeded = Boolean(
    clockReview ||
    settlement ||
    tokens?.admissionBlocked ||
    memoryRecovery ||
    snapshot.startPreparation?.includes("AccountingReviewRequired"),
  );
  const observationReady =
    snapshot.observationPreparation === "Ready" && !recoveryNeeded;
  const applyingSettings =
    snapshot.pending.some(({ status }) => status === "Accepted") ||
    models.some((model) => model.pending);
  const addResident: PreparationAction | undefined =
    world && place && !editing.agents.length && !unaffiliated.length
      ? { page: "residents", target: "new-resident", label: "新しい住人を登録" }
      : undefined;
  const assignment = candidateSteps.find(({ action }) =>
    action?.target?.startsWith("resident:"),
  )?.action;
  if (!next) {
    next =
      worldActions[0] ??
      (observationReady || snapshot.observationPreparation === "Active"
        ? { page: "observe", label: "観察画面へ" }
        : undefined) ??
      (unaffiliated[0] && membershipAction(unaffiliated[0])) ??
      addResident ??
      (recoveryNeeded ? recovery : undefined) ??
      assignment ??
      candidateSteps.find(({ action }) => action && !action.unavailable)
        ?.action;
  }
  const memoryDetails = {
    Pending: "記憶特性は評価待ち",
    Provisional: "暫定容量を使用中",
    Assessed: "記憶特性評価済み",
    Failed: "今回の記憶特性評価を確定できませんでした",
    ReviewRequired: "記憶特性評価の利用実績が未確定",
    SettlementRequired: "記憶特性評価は精算待ち",
    SettledUnapplied: "精算済み・今回の容量は未確定",
  };
  const unavailable = busy || snapshot.busy;
  const button = (action: PreparationAction) => (
    <button
      type="button"
      disabled={unavailable || action.unavailable}
      onClick={() => onAction(action)}
    >
      {action.label}
    </button>
  );

  return (
    <>
      <h3>次の1手</h3>
      {next ? (
        <div>
          {next.subject && <p>{next.subject}</p>}
          {next.detail && <p>{next.detail}</p>}
          {button(next)}
          {next.editConnectionId &&
            button({
              page: "settings",
              target: `EditConnection:${next.editConnectionId}`,
              label: "接続先を編集",
              unavailable: next.unavailable,
            })}
        </div>
      ) : (
        <p>
          {snapshot.observationPreparation === "Active"
            ? "観察の操作は観察画面で行えます。"
            : "設定は処理の区切りで反映されます。"}
        </p>
      )}
      <PlaceEvaluation
        snapshot={snapshot}
        snapshotStale={snapshotStale}
        busy={busy}
        onAction={onAction}
      />
      <h3>必須の準備</h3>
      <ol>
        <li>
          <strong>接続先・モデル</strong>
          {!models.length && (
            <p>
              {editing.connections.length
                ? "接続先は登録済み。モデルを登録してください。"
                : "接続先とモデルは未登録です。"}
            </p>
          )}
          {models.length > 0 && (
            <ul>
              {models.map((model, index) => (
                <li key={editing.profiles[index].id}>
                  {model.subject} — {model.detail}
                  {model.action &&
                    model.action.target !== next?.target &&
                    button(model.action)}
                </li>
              ))}
            </ul>
          )}
          {editing.connections.length > 0 && (
            <button
              type="button"
              onClick={() =>
                onAction({ page: "settings", label: "接続とモデルを開く" })
              }
            >
              接続とモデルを開く
            </button>
          )}
        </li>
        <li>
          <strong>世界・場</strong>
          <p>
            {place
              ? `${world?.name} / ${place.name}を登録済み`
              : world
                ? editing.place
                  ? "世界を登録済み。場の登録を反映しています。"
                  : "世界を登録済み。場を登録してください。"
                : worldListUnavailable
                  ? "世界の登録状況を確認できません。"
                  : registeredWithoutObservation
                    ? "世界を登録済み。箱庭で観察する場を確認してください。"
                    : editing.world
                      ? "世界の登録を反映しています。"
                      : "世界・場を登録してください。"}
          </p>
          {worldActions
            .filter((action) => action !== next)
            .map((action) => (
              <span key={action.label}>{button(action)}</span>
            ))}
          {snapshot.worldSetAvailable && (
            <span>
              {button({
                page: "settings",
                fileTransfer: "import",
                label: "ワールドセットの取り込みへ",
                unavailable:
                  snapshot.lifecycle !== "Stopped" || snapshot.runIntent,
              })}
            </span>
          )}
        </li>
        <li>
          <strong>住人・モデル割り当て</strong>
          {!agents.length && !unaffiliatedResidents.length && (
            <p>住人を登録すると、使用するモデルを割り当てられます。</p>
          )}
          {unaffiliatedResidents.length > 0 && (
            <ul>
              {unaffiliatedResidents.map((resident) => {
                const action =
                  world && place ? membershipAction(resident) : undefined;
                const status = residentModelStatus(
                  snapshot,
                  resident.definition,
                  snapshotStale,
                );
                const modelNotice =
                  status.kind === "assigned"
                    ? unaffiliatedModelCheckNotice(snapshot, status.profileId)
                    : undefined;
                return (
                  <li key={resident.definition.id}>
                    {resident.definition.name} · 世界未所属 · {status.text}
                    {modelNotice && ` · ${modelNotice}`}
                    {action && action.target !== next?.target && button(action)}
                  </li>
                );
              })}
            </ul>
          )}
          {addResident && addResident !== next && button(addResident)}
          {residents.size > 0 && (
            <ul>
              {residentSteps.map(
                ({
                  agent,
                  action,
                  detail,
                  placementStatus,
                  placementAction,
                  modelStatus,
                  modelDetail,
                }) => {
                  const resident = residents.get(agent.id);
                  return (
                    <li key={agent.id}>
                      {agent.name} ·{" "}
                      {placementStatus ??
                        (members.has(agent.id)
                          ? editingMembers.get(agent.id) === false
                            ? "退出の反映待ち"
                            : "参加中"
                          : editingMembers.get(agent.id)
                            ? "招待済み・参加の反映待ち"
                            : "招待待ち")}
                      {` · ${modelStatus.text}`}
                      {modelDetail && ` · ${modelDetail}`}
                      {resident?.assessmentState === "Assessed" &&
                        " · 持続力評価済み"}
                      {resident?.memoryAssessmentState &&
                        ` · ${memoryDetails[resident.memoryAssessmentState]}`}
                      {resident?.memoryTraits &&
                        resident.memoryAssessmentState !== "Assessed" &&
                        " · 現在使える記憶容量あり"}
                      {detail && ` · ${detail}`}
                      {action &&
                        action.target !== next?.target &&
                        button(action)}
                      {placementAction &&
                        placementAction.target !== action?.target &&
                        placementAction.target !== next?.target &&
                        button(placementAction)}
                    </li>
                  );
                },
              )}
            </ul>
          )}
        </li>
        <li>
          <strong>参加・観察前の確認</strong>
          <p>
            {tokens?.admissionBlocked
              ? "利用実績の確認が必要です。"
              : "世界の予算設定は不要です。準備が整ったら観察を開始できます。"}
          </p>
          {recoveryNeeded && recovery !== next && button(recovery)}
          {observationReady && applyingSettings && (
            <p>保存済みの変更が反映されると、準備状況を更新します。</p>
          )}
          {observationReady && !applyingSettings && (
            <p>開始前の条件が揃いました。開始は観察画面で行います。</p>
          )}
        </li>
      </ol>
      <p>
        任意の設定はモデル一覧の取得、住人アイコン、出典メモです。保存や招待だけでは、外部送信や観察を始めません。
      </p>
    </>
  );
}
