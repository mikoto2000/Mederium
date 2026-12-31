import { useLayoutEffect, useRef } from "react";
import { observationMemoryBlockers } from "./ResourceObserver.js";
import type { ManagementPage } from "./ResourceManagement.js";
import { discoveryState } from "./resourceModelDiscovery.js";
import type { DiscoveryResults } from "./resourceModelDiscovery.js";
import type {
  ModelPreparationStatus,
  Snapshot,
} from "./resourceApplication.js";

export type PreparationAction = {
  page: ManagementPage | "observe" | "recovery";
  target?: string;
  label: string;
  subject?: string;
  detail?: string;
  unavailable?: boolean;
};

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

export function modelPreparation(snapshot: Snapshot, profileId: string) {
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
    return { subject, detail: "登録済み。設定の反映を待っています。" };
  }
  const status = snapshot.modelPreparation?.find(
    (item) => item.profileId === profileId,
  )?.status;
  if (!status)
    return { subject, detail: "登録済み。準備状況を確認しています。" };
  const step = modelSteps[status];
  if (status === "Ready")
    return {
      subject,
      detail: snapshot.realInferenceEnabled
        ? step.detail
        : "設定を確認済み。この環境では現在、外部送信を利用できません。",
      ready: true,
    };
  if (status === "CheckResponse" && !snapshot.catalog.world)
    return {
      subject,
      detail: snapshot.editingCatalog.world
        ? "世界の登録が反映されると、モデルの応答を確認できます。"
        : "世界を登録してからモデルの応答を確認できます。",
      requiresWorld: true,
    };
  const targetId =
    status === "ModelContract" || status === "CheckResponse"
      ? profileId
      : edited.connectionId;
  const action: PreparationAction = {
    ...step,
    subject,
    page: "settings",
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
  return { subject, detail: step.detail, action };
}

export function ResourcePreparation({
  snapshot,
  discoveryResults,
  busy,
  onAction,
  focusHeading = false,
}: {
  snapshot: Snapshot;
  discoveryResults: DiscoveryResults;
  busy: boolean;
  onAction: (action: PreparationAction) => void;
  focusHeading?: boolean;
}) {
  const heading = useRef<HTMLHeadingElement>(null);
  useLayoutEffect(() => {
    if (focusHeading) heading.current?.focus();
  }, [focusHeading]);
  const { world, place, agents } = snapshot.catalog;
  const editing = snapshot.editingCatalog;
  const models = editing.profiles.map((profile) =>
    modelPreparation(snapshot, profile.id)!,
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
  const worldActions: PreparationAction[] = !editing.world
    ? [
        ...(snapshot.worldSetAvailable
          ? ([
              {
                page: "settings",
                target: "world-set-samples",
                label: "サンプルワールドを選ぶ",
                unavailable:
                  snapshot.lifecycle !== "Stopped" || snapshot.runIntent,
              },
            ] satisfies PreparationAction[])
          : []),
        { page: "garden", target: "samples", label: "サンプルを確認" },
        { page: "garden", target: "world", label: "自分で世界を登録" },
      ]
    : world && !editing.place
      ? [
          {
            page: "garden",
            target: "place",
            label: "場を登録",
            subject: world.name,
          },
        ]
      : [];
  let next: PreparationAction | undefined;
  if (!editing.connections.length) {
    next = {
      page: "settings",
      target: "connection",
      label: "接続先を追加",
      detail: "会話に使う接続先を登録します。",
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
      detail:
        discovery.reason ??
        (discovery.result && "error" in discovery.result
          ? discovery.result.error
          : undefined),
    };
  } else if (models.some((model) => model.requiresWorld)) {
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
  const budget = world && {
    page: "usage" as const,
    target: "budget",
    label: "世界の上限設定",
    subject: world.name,
  };
  const canEvaluate =
    snapshot.realInferenceEnabled &&
    ["Stopped", "Paused"].includes(snapshot.lifecycle) &&
    !snapshot.runIntent;
  const residentSteps = agents.map((agent) => {
    const issue = issues.find((item) => item.agentId === agent.id);
    const resident = residents.get(agent.id);
    const model = agent.modelProfileId
      ? modelPreparation(snapshot, agent.modelProfileId)
      : undefined;
    if (
      editing.agents.find((item) => item.id === agent.id)?.revision !==
      agent.revision
    )
      return { agent, detail: "住人設定の反映を待っています。" };
    let action: PreparationAction | undefined;
    if (!agent.modelProfileId) {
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
        unavailable: !canEvaluate || !tokens,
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
          !tokens ||
          !resident?.memoryAssessmentRevision,
      };
    } else if (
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
    return {
      agent,
      action: action && { subject: agent.name, ...action },
      detail: issue && "準備を確認してください。",
    };
  });
  const candidateSteps = [
    ...residentSteps.filter(({ agent }) => members.has(agent.id)),
    ...residentSteps.filter(({ agent }) => !members.has(agent.id)),
  ];
  const budgetWaiting = snapshot.observationPreparation === "BudgetWaiting";
  const budgetMissing = Boolean(
    world && (!tokens || tokens.worldId !== world.id),
  );
  const recoveryNeeded = Boolean(
    clockReview ||
    settlement ||
    tokens?.admissionBlocked ||
    memoryRecovery ||
    snapshot.startPreparation?.includes("AccountingReviewRequired"),
  );
  const observationReady =
    snapshot.observationPreparation === "Ready" && !recoveryNeeded;
  const addResident: PreparationAction | undefined =
    world && place && !editing.agents.length
      ? { page: "residents", target: "new-resident", label: "新しい住人を登録" }
      : undefined;
  const assignment = candidateSteps.find(({ action }) =>
    action?.target?.startsWith("resident:"),
  )?.action;
  if (!next) {
    next =
      worldActions[0] ??
      addResident ??
      (recoveryNeeded ? recovery : undefined) ??
      (observationReady
        ? { page: "observe", label: "観察画面へ" }
        : undefined) ??
      (budgetWaiting && budget ? budget : undefined) ??
      assignment ??
      (budgetMissing && budget ? budget : undefined) ??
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
    <section
      className="settings-card resource-preparation"
      aria-label="観察をはじめる準備"
    >
      <h2 ref={heading} tabIndex={-1}>
        観察をはじめる準備
      </h2>
      <h3>次の1手</h3>
      {next ? (
        <div>
          {next.subject && <p>{next.subject}</p>}
          {next.detail && <p>{next.detail}</p>}
          {button(next)}
        </div>
      ) : (
        <p>
          {snapshot.observationPreparation === "Active"
            ? "観察の操作は観察画面で行えます。"
            : "下の準備状況を確認してください。処理中の設定は反映後に更新します。"}
        </p>
      )}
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
        </li>
        <li>
          <strong>世界・場</strong>
          <p>
            {place
              ? `${world?.name} / ${place.name}を登録済み`
              : world
                ? "世界を登録済み。場を登録してください。"
                : editing.world
                  ? "世界の登録を反映しています。"
                  : "世界・場を登録してください。"}
          </p>
          {worldActions
            .filter((action) => action !== next)
            .map((action) => (
              <span key={action.target}>{button(action)}</span>
            ))}
        </li>
        <li>
          <strong>住人・モデル割り当て</strong>
          {!agents.length && (
            <p>住人を登録すると、使用するモデルを割り当てられます。</p>
          )}
          {addResident && addResident !== next && button(addResident)}
          {residents.size > 0 && (
            <ul>
              {residentSteps.map(({ agent, action, detail }) => {
                const resident = residents.get(agent.id);
                return (
                  <li key={agent.id}>
                    {agent.name} ·{" "}
                    {members.has(agent.id)
                      ? editingMembers.get(agent.id) === false
                        ? "退出の反映待ち"
                        : "参加中"
                      : editingMembers.get(agent.id)
                        ? "招待済み・参加の反映待ち"
                        : "招待待ち"}
                    {resident?.assessmentState === "Assessed" &&
                      " · 持続力評価済み"}
                    {resident?.memoryAssessmentState &&
                      ` · ${memoryDetails[resident.memoryAssessmentState]}`}
                    {resident?.memoryTraits &&
                      resident.memoryAssessmentState !== "Assessed" &&
                      " · 現在使える記憶容量あり"}
                    {detail && ` · ${detail}`}
                    {action && action.target !== next?.target && button(action)}
                  </li>
                );
              })}
            </ul>
          )}
        </li>
        <li>
          <strong>参加・観察前の確認</strong>
          <p>
            {budgetWaiting
              ? "世界の予算残量がありません。開始すると予算待ちになります。"
              : tokens?.admissionBlocked
                ? "利用実績の確認が必要です。"
                : tokens
                  ? "世界の予算を設定済み。"
                  : "世界を作成したら世界の予算を設定してください。"}
          </p>
          {budget && budget !== next && button(budget)}
          {recoveryNeeded && recovery !== next && button(recovery)}
          {observationReady && (
            <p>開始前の条件が揃いました。開始は観察画面で行います。</p>
          )}
        </li>
      </ol>
      <p>
        任意の設定はモデル一覧の取得、住人アイコン、出典メモです。保存や招待だけでは、外部送信や観察を始めません。
      </p>
    </section>
  );
}
