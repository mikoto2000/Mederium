import { distinctName } from "./WorldSetFiles.js";
import { SettingsFileTransfer } from "./SettingsFileTransfer.js";
import type { FileTransferDestination } from "./SettingsFileTransfer.js";
import { useLayoutEffect, useRef, useState } from "react";
import type {
  MemoryTraitConsent,
  Place,
  Resident,
  ResourceApplicationService,
  SampleDraft,
  Snapshot,
} from "./resourceApplication.js";
import { ActionDialog } from "./ActionDialog.js";
import { AgentAvatar } from "./AgentAvatar.js";
import { ResourceGauge } from "./ResourceObserver.js";
import { ResourceConnections } from "./ResourceConnections.js";
import { CompanionSettings } from "./CompanionSettings.js";
import { CompanionUsageSection } from "./CompanionBudgetPanel.js";
import { ResourceRecovery, UsageReviewDetails } from "./ResourceRecovery.js";
import { PeriodUsageAdjustments } from "./PeriodUsageAdjustments.js";
import { ResourceUsage } from "./ResourceUsage.js";
import { WorldUsageHistory } from "./WorldUsageHistory.js";
import { tokenPercent, tokenQuantity } from "./worldUsageChart.js";
import {
  ObservationAddButton,
  ObservationCreation,
} from "./ObservationCreation.js";
import type { ObservationCreationTarget } from "./ObservationCreation.js";
import { ResidentTransferControl } from "./ResidentTransferControl.js";
import {
  ResourceResidentEditor,
  ResourceSampleEditor,
  ResourceRecipient,
  ResourceTokenSettings,
  ResourceVigorSettings,
  ResourceWorldEditor,
  ResourceWorldDeletion,
  DefinitionCorrection,
} from "./ResourceEditors.js";
export type ManagementPage = "garden" | "residents" | "usage" | "settings";
export type SettingsSection =
  | "settings-connections"
  | "usage-recovery"
  | "settings-file-transfer"
  | "settings-companion";
type SettingsSectionId =
  SettingsSection | "settings-tray" | "settings-app-info";
const pageNames = {
  garden: "箱庭",
  residents: "住人",
  usage: "利用量",
  settings: "設定",
};
export type ResourceCommand = (
  work: () => Promise<unknown>,
  notice: string | (() => string),
  failureContext?: string | ((error: unknown) => string),
  completesGuide?: boolean,
) => Promise<boolean>;

function ResourcePlaceEditor({
  value,
  worldId,
  busy,
  save,
}: {
  value: Place | null;
  worldId: string;
  busy: boolean;
  save: (value: Place) => Promise<boolean>;
}) {
  const [id] = useState(() => value?.id ?? crypto.randomUUID());
  const submitting = useRef(false);
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        if (submitting.current) return;
        submitting.current = true;
        const form = new FormData(event.currentTarget);
        void save({
          id,
          worldId,
          name: String(form.get("name") ?? ""),
          markdown: String(form.get("markdown") ?? ""),
          revision: value?.revision ?? 0,
        }).finally(() => {
          submitting.current = false;
        });
      }}
    >
      <label>
        場の名前
        <input
          name="name"
          required
          maxLength={100}
          defaultValue={value?.name ?? ""}
          disabled={busy}
        />
      </label>
      <label>
        場の様子（PLACE）
        <textarea
          name="markdown"
          defaultValue={value?.markdown ?? ""}
          disabled={busy}
        />
      </label>
      <button disabled={busy}>場を保存</button>
    </form>
  );
}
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

export function ResourceManagement({
  snapshot,
  service,
  busy,
  command,
  settingsSection,
  fileTransferDestination,
  companionModelId,
  onCompanionModelChange,
  companionUsageWorldId,
  companionRevision,
  page,
  onNavigate,
  guideTarget,
  preparation,
  gardenWorldAdd,
  snapshotPending,
  snapshotStale,
}: {
  settingsSection?: SettingsSection;
  fileTransferDestination?: FileTransferDestination;
  companionModelId: string;
  onCompanionModelChange: (id: string) => void;
  companionUsageWorldId?: string;
  companionRevision: number;
  guideTarget?: string;
  preparation?: React.ReactNode;
  gardenWorldAdd: React.RefObject<HTMLButtonElement | null>;
  snapshotPending: boolean;
  snapshotStale: boolean;
  page: ManagementPage;
  onNavigate: (
    page: ManagementPage | "observe",
    target?: string,
    section?: SettingsSection | FileTransferDestination,
  ) => void;
  snapshot: Snapshot;
  service: ResourceApplicationService;
  busy: boolean;
  command: ResourceCommand;
}) {
  const [memoryConfirmation, setMemoryConfirmation] = useState<{
    agentId: string;
    consent: MemoryTraitConsent;
    catalog: Snapshot["catalog"];
    profileId: string;
  } | null>(null);
  const [selection, setSelection] = useState<"world" | "place">(
    guideTarget === "place" ? "place" : "world",
  );
  useLayoutEffect(() => {
    if (guideTarget === "place") setSelection("place");
  }, [guideTarget]);
  const [treeExpansion, setTreeExpansion] = useState<Record<string, boolean>>(
    {},
  );
  const [creation, setCreation] = useState<{
    target: ObservationCreationTarget;
    opener: HTMLButtonElement;
  } | null>(null);
  const [samples, setSamples] = useState<SampleDraft | null>(null);
  const [defaultAtRegistrationOpen, setDefaultAtRegistrationOpen] = useState<
    string | null
  >(null);
  const catalog = snapshot.editingCatalog;
  const world = catalog.world;
  const gardenWorlds =
    snapshot.observationWorlds ??
    (world
      ? [
          {
            ...world,
            selectedPlaceId: catalog.place?.id ?? null,
            places: catalog.place ? [catalog.place] : [],
          },
        ]
      : []);
  const creationDisabled =
    busy ||
    snapshot.busy ||
    snapshotPending ||
    snapshot.runIntent ||
    !["Stopped", "Paused"].includes(snapshot.lifecycle);

  const tokens = snapshot.settings.worldTokens;
  const vigor = snapshot.settings.worldVigor;
  const memberships = new Map(
    snapshot.editingMemberships.map((m) => [m.agentId, m.present]),
  );
  const residents = new Map(snapshot.residents.map((r) => [r.id, r]));
  const presentIds = new Set(
    snapshot.memberships
      ?.filter((member) => member.present)
      .map((member) => member.agentId),
  );
  const occupants = snapshot.catalog.agents.filter((agent) =>
    presentIds.has(agent.id),
  );
  return (
    <section className="management-hub" aria-label={pageNames[page]}>
      {!(page === "garden" && world) && <h2>{pageNames[page]}</h2>}
      {page === "settings" && <p className="scope-caption">アプリ共通設定</p>}
      {page === "garden" && (
        <>
          {!world && preparation}
          {snapshot.legacyDataPresent && (
            <p className="notice">
              以前の保存データはそのまま残しています。この画面では新しい保存領域の箱庭を使います。
            </p>
          )}
          {!world && (
            <section className="settings-card" id="world-registration">
              <h3>ローカルから箱庭を始める</h3>
              <p>
                クラウドの設定やMarkdownの手書きは不要です。まずはサンプルを確認して、世界と住人を登録できます。登録だけでは外部送信しません。
              </p>
              {guideTarget === "samples" ? (
                <ActionDialog
                  title="サンプルを確認"
                  guideTarget="samples"
                  closeOnSuccess={false}
                  busy={busy}
                  onOpened={() =>
                    void command(
                      async () => {
                        setSamples(await service.sampleDefinitions());
                      },
                      "サンプル案を読み込みました。",
                      undefined,
                      false,
                    )
                  }
                >
                  {samples && (
                    <ResourceSampleEditor
                      value={samples}
                      busy={busy}
                      save={(value) =>
                        command(
                          () => service.loadSamples(value),
                          "サンプルを登録しました。",
                        )
                      }
                    />
                  )}
                </ActionDialog>
              ) : (
                <button
                  disabled={busy}
                  onClick={() =>
                    void command(async () => {
                      setSamples(await service.sampleDefinitions());
                    }, "サンプル案を読み込みました。")
                  }
                >
                  サンプルを確認
                </button>
              )}
              {samples && guideTarget !== "samples" && (
                <ResourceSampleEditor
                  value={samples}
                  busy={busy}
                  save={(value) =>
                    command(
                      () => service.loadSamples(value),
                      "サンプルを登録しました。「観察をはじめる準備」で次の操作を確認してください。",
                    )
                  }
                />
              )}
            </section>
          )}
          <div className={world || !guideTarget ? "garden-panes" : undefined}>
            {(world || !guideTarget) && (
              <aside aria-label="世界と場" className="garden-tree">
                <div className="garden-tree-heading">
                  <h2>箱庭一覧</h2>
                  {!guideTarget && (
                    <ObservationAddButton
                      kind="world"
                      buttonRef={gardenWorldAdd}
                      disabled={creationDisabled}
                      onClick={(event) =>
                        setCreation({
                          target: { kind: "world" },
                          opener: event.currentTarget,
                        })
                      }
                    />
                  )}
                </div>
                <ul>
                  {gardenWorlds.map((item, index) => {
                    const current = item.id === world?.id;
                    const expanded = treeExpansion[item.id] ?? current;
                    const displayName = distinctName(gardenWorlds, index);
                    const places =
                      current && !catalog.place && !item.places.length
                        ? [{ id: "", name: "場を登録" }]
                        : item.places;
                    return (
                      <li key={item.id}>
                        <div className="tree-row">
                          <button
                            className="tree-toggle"
                            type="button"
                            aria-label={
                              expanded ? "場の一覧を閉じる" : "場の一覧を開く"
                            }
                            aria-expanded={expanded}
                            onClick={() =>
                              setTreeExpansion({
                                ...treeExpansion,
                                [item.id]: !expanded,
                              })
                            }
                          >
                            {expanded ? "▾" : "▸"}
                          </button>
                          {current ? (
                            <button
                              className="tree-world-name"
                              type="button"
                              title={displayName}
                              aria-current={
                                selection === "world" ? "true" : undefined
                              }
                              onClick={() => setSelection("world")}
                            >
                              <span
                                className="tree-mark world-mark"
                                aria-hidden="true"
                              />
                              {displayName}
                            </button>
                          ) : (
                            <span
                              className="tree-world-name"
                              title={displayName}
                            >
                              <span
                                className="tree-mark world-mark"
                                aria-hidden="true"
                              />
                              {displayName}
                            </span>
                          )}
                          {!guideTarget && (
                            <ObservationAddButton
                              kind="place"
                              worldName={displayName}
                              disabled={creationDisabled}
                              onClick={(event) =>
                                setCreation({
                                  target: {
                                    kind: "place",
                                    worldId: item.id,
                                    worldRevision: item.revision,
                                    name: displayName,
                                    operationContext: snapshot.operationContext,
                                  },
                                  opener: event.currentTarget,
                                })
                              }
                            />
                          )}
                        </div>
                        {expanded && (
                          <ul>
                            {places.map((place) => (
                              <li key={place.id}>
                                {current &&
                                place.id === (catalog.place?.id ?? "") ? (
                                  <button
                                    type="button"
                                    aria-current={
                                      selection === "place" ? "true" : undefined
                                    }
                                    onClick={() => setSelection("place")}
                                  >
                                    <span
                                      className="tree-mark place-mark"
                                      aria-hidden="true"
                                    />
                                    {catalog.place?.name ?? place.name}
                                  </button>
                                ) : (
                                  <span className="tree-place-name">
                                    <span
                                      className="tree-mark place-mark"
                                      aria-hidden="true"
                                    />
                                    {place.name}
                                  </span>
                                )}
                              </li>
                            ))}
                          </ul>
                        )}
                      </li>
                    );
                  })}
                </ul>
              </aside>
            )}
            <section className="settings-card garden-detail">
              {world && (
                <small>
                  {selection === "world" ? "世界" : `${world.name} / 場`}
                </small>
              )}
              <h3>
                {selection === "world" || !world
                  ? (world?.name ?? "世界を登録")
                  : (catalog.place?.name ?? "場を登録")}
              </h3>
              {creation && !guideTarget && (
                <ObservationCreation
                  key={
                    creation.target.kind === "world"
                      ? "new-world"
                      : creation.target.worldId
                  }
                  target={creation.target}
                  service={service}
                  command={command}
                  disabled={creationDisabled}
                  onClose={() => {
                    setCreation(null);
                    requestAnimationFrame(() => {
                      // Initial registration remounts the management view with its new scope.
                      const opener = creation.opener.isConnected
                        ? creation.opener
                        : gardenWorldAdd.current;
                      opener?.focus();
                    });
                  }}
                />
              )}
              {(selection === "world" || !world) && (
                <>
                  {world && (
                    <>
                      <p>
                        場{" "}
                        {gardenWorlds.find((item) => item.id === world.id)
                          ?.places.length ?? 0}{" "}
                        件　住人 {catalog.agents.length} 人
                      </p>
                      <h4>世界の定義 — WORLD</h4>
                      <pre className="registered-definition">
                        {world.markdown}
                      </pre>
                    </>
                  )}
                  <ActionDialog
                    title={world ? "世界の設定" : "自分で世界を登録"}
                    guideTarget="world"
                    busy={busy}
                  >
                    <ResourceWorldEditor
                      key={`${world?.id}:${world?.revision}`}
                      value={world ?? undefined}
                      busy={busy}
                      save={(value) =>
                        command(
                          () => service.saveWorld(value),
                          "世界の設定を受け付けました。",
                        )
                      }
                    />
                  </ActionDialog>
                  {world && (
                    <DefinitionCorrection
                      definition={world}
                      definitionName="WORLD"
                      operationContext={snapshot.operationContext}
                      stopped={
                        snapshot.lifecycle === "Stopped" &&
                        !snapshot.runIntent &&
                        !snapshot.busy
                      }
                      busy={busy}
                      save={(value, markdown, context) =>
                        command(
                          () =>
                            service.correctDefinition(
                              "World",
                              value.id,
                              value.revision,
                              markdown,
                              context,
                            ),
                          "WORLDを訂正しました。",
                        )
                      }
                    />
                  )}
                  {world && vigor?.worldId === world.id && (
                    <ActionDialog title="世界の活気" busy={busy}>
                      <ResourceVigorSettings
                        key={`${world.id}:${vigor.revision}`}
                        value={vigor.value}
                        busy={busy}
                        save={(value) =>
                          command(
                            () =>
                              service.configureWorldVigor(
                                world.id,
                                vigor.revision,
                                value,
                              ),
                            "世界の活気を保存しました。",
                          )
                        }
                      />
                    </ActionDialog>
                  )}
                  {world && (
                    <div className="detail-links">
                      <button onClick={() => onNavigate("residents")}>
                        住人を見る
                      </button>
                      <button onClick={() => onNavigate("usage")}>
                        利用量を見る
                      </button>
                    </div>
                  )}
                  {world && snapshot.catalog.world?.id === world.id && (
                    <ResourceWorldDeletion
                      world={world}
                      operationContext={snapshot.operationContext}
                      stopped={
                        snapshot.lifecycle === "Stopped" &&
                        !snapshot.runIntent &&
                        !snapshot.busy
                      }
                      busy={busy}
                      save={async (target, context) => {
                        const deleted = await command(
                          () =>
                            service.deleteWorld(
                              target.id,
                              target.revision,
                              target.name,
                              context,
                            ),
                          "世界を削除しました。新しい世界を登録できます。",
                          "世界を削除できませんでした。",
                        );
                        if (deleted) onNavigate("garden");
                        return deleted;
                      }}
                    />
                  )}
                </>
              )}
              {selection === "place" && world && (
                <>
                  {catalog.place && (
                    <>
                      <h4>場の定義 — PLACE</h4>
                      <pre className="registered-definition">
                        {catalog.place.markdown}
                      </pre>
                    </>
                  )}
                  <ActionDialog
                    title="場の設定"
                    guideTarget="place"
                    busy={busy}
                  >
                    <ResourcePlaceEditor
                      key={`${catalog.place?.id}:${catalog.place?.revision}`}
                      value={catalog.place}
                      worldId={world.id}
                      busy={busy}
                      save={(value) =>
                        command(
                          () => service.savePlace(value),
                          "場の設定を受け付けました。",
                        )
                      }
                    />
                  </ActionDialog>
                  {catalog.place && (
                    <>
                      <h4>在席中の住人</h4>
                      {occupants.length ? (
                        <ul className="place-occupants">
                          {occupants.map((agent) => (
                            <li key={agent.id}>
                              <AgentAvatar
                                name={agent.name}
                                iconDataUrl={agent.iconDataUrl}
                              />
                              {agent.name}
                            </li>
                          ))}
                        </ul>
                      ) : (
                        <p>在席中の住人はいません。</p>
                      )}
                      <div className="detail-links">
                        <button onClick={() => onNavigate("residents")}>
                          住人を招く・退出する
                        </button>
                        {snapshot.catalog.place?.id === catalog.place.id && (
                          <button
                            className="primary"
                            onClick={() => onNavigate("observe")}
                          >
                            この場を観察する
                          </button>
                        )}
                      </div>
                    </>
                  )}
                </>
              )}
            </section>
          </div>
        </>
      )}
      {page === "residents" && world && (
        <section className="settings-card">
          <div className="section-heading">
            <h3 id="world-residents">住人たち</h3>
            <ActionDialog
              key={world.id}
              title="新しい住人を登録"
              guideTarget="new-resident"
              busy={busy}
              onOpened={() =>
                setDefaultAtRegistrationOpen(
                  snapshot.settings.defaultResidentModelProfileId,
                )
              }
            >
              <ResourceResidentEditor
                key={world.id}
                worldId={world.id}
                defaultModelProfileId={defaultAtRegistrationOpen}
                profiles={snapshot.catalog.profiles}
                connections={snapshot.catalog.connections}
                busy={busy}
                reviewRegistration={async (request) => {
                  let review: Awaited<
                    ReturnType<typeof service.reviewResidentRegistration>
                  > | null = null;
                  const completed = await command(
                    async () => {
                      review =
                        await service.reviewResidentRegistration(request);
                    },
                    "",
                    "登録時の評価内容を確認できませんでした。",
                    false,
                  );
                  return completed ? review : null;
                }}
                register={(request, review) => {
                  let message = "";
                  return command(
                    async () => {
                      const receipt = await service.registerResident(
                        request,
                        review,
                      );
                      const labels = {
                        NotSelected: "選択なし",
                        NotSent: "未送信。住人カードから準備を確認してください",
                        CheckResult: "住人カードで結果を確認してください",
                        ReviewAccounting: "利用実績と復旧を確認してください",
                      };
                      message = receipt.replayed
                        ? `${request.value.name}は登録済みです。住人カードで現在の評価結果を確認してください。`
                        : `${request.value.name}を登録しました。持続力 ${labels[receipt.stamina]}。記憶特性 ${labels[receipt.memoryTraits]}。`;
                    },
                    () => message,
                  );
                }}
              />
            </ActionDialog>
          </div>
          <div className="resident-cards">
            {catalog.agents.map((agent, index) => {
              const displayName = distinctName(catalog.agents, index);
              const resident = residents.get(agent.id);
              const present = memberships.get(agent.id) === true;
              const profile = catalog.profiles.find(
                (p) => p.id === agent.modelProfileId,
              );
              return (
                <article key={agent.id} className="resident-card">
                  <h4>
                    <AgentAvatar
                      name={agent.name}
                      iconDataUrl={agent.iconDataUrl}
                    />
                    {displayName}
                  </h4>
                  {resident && (
                    <ResourceGauge name={displayName} gauge={resident.gauge} />
                  )}
                  <dl className="resident-status">
                    <dt>持続力</dt>
                    <dd>
                      {staminaStatuses[resident?.assessmentState ?? ""] ??
                        "準備待ち"}
                    </dd>
                    <dt>記憶特性</dt>
                    <dd>
                      {resident?.memoryAssessmentState
                        ? memoryStatuses[resident.memoryAssessmentState]
                        : "準備待ち"}
                    </dd>
                    <dt>場への参加</dt>
                    <dd>
                      {resident?.placeId &&
                      resident.placeId !== catalog.place?.id
                        ? (snapshot.observationWorlds
                            ?.find((item) => item.id === agent.worldId)
                            ?.places.find(
                              (item) => item.id === resident.placeId,
                            )?.name ?? "別の場")
                        : present
                          ? `${catalog.place?.name ?? "場"}に参加中`
                          : "招待待ち"}
                    </dd>
                  </dl>
                  <p>{profile?.modelId ?? "モデル未選択"}</p>
                  {guideTarget === `invite:${agent.id}` && !present ? (
                    <ActionDialog
                      title={`${displayName}を場に招く`}
                      guideTarget={guideTarget}
                      busy={busy}
                    >
                      <p>
                        {catalog.place?.name}に{displayName}を招きます。
                      </p>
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
                      disabled={
                        busy ||
                        (resident?.placeId != null &&
                          resident.placeId !== catalog.place?.id)
                      }
                      onClick={() =>
                        void command(
                          () => service.setMember(agent.id, !present),
                          present
                            ? "退出を受け付けました。"
                            : "招待を受け付けました。",
                        )
                      }
                    >
                      {present ? "場から退出" : "場に招く"}
                    </button>
                  )}
                  <ResidentTransferControl
                    agent={agent}
                    resident={resident}
                    snapshot={snapshot}
                    service={service}
                    busy={busy}
                    command={command}
                  />
                  <ActionDialog
                    title={`${displayName}の設定`}
                    guideTarget={`resident:${agent.id}`}
                    buttonLabel="設定を見る"
                    busy={busy}
                  >
                    <ResourceResidentEditor
                      key={`${agent.id}:${agent.revision}`}
                      value={agent}
                      worldId={world.id}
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
                        )
                      }
                    />
                  </ActionDialog>
                  <DefinitionCorrection
                    definition={agent}
                    definitionName="SOUL"
                    operationContext={snapshot.operationContext}
                    stopped={
                      snapshot.lifecycle === "Stopped" &&
                      !snapshot.runIntent &&
                      !snapshot.busy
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
                  {resident?.canAssess && (
                    <ActionDialog
                      title={`${displayName}の持続力を評価`}
                      guideTarget={`stamina:${agent.id}`}
                      buttonLabel="準備を進める"
                      busy={busy}
                    >
                      <ResourceRecipient
                        profileId={
                          snapshot.catalog.agents.find((a) => a.id === agent.id)
                            ?.modelProfileId ?? null
                        }
                        profiles={snapshot.catalog.profiles}
                        connections={snapshot.catalog.connections}
                      />
                      <p>
                        SOULを設定済みの接続先へ送信し、世界トークンとAPI利用料金を消費します。成功した評価は一度だけ確定し、元気の量を決めます。
                      </p>
                      {!snapshot.realInferenceEnabled && (
                        <p>
                          この起動環境では外部送信を利用できないため、持続力を評価できません。
                        </p>
                      )}
                      <button
                        disabled={busy || !snapshot.realInferenceEnabled}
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
                  {resident?.memoryTraits && (
                    <dl>
                      <dt>短期記憶容量</dt>
                      <dd>
                        {resident.memoryTraits.shortCapacity.toLocaleString(
                          "ja-JP",
                        )}{" "}
                        推定トークン
                        {resident.memoryTraits.shortLevel !== null && (
                          <>（短期記憶力 {resident.memoryTraits.shortLevel}）</>
                        )}
                      </dd>
                      <dt>長期記憶容量</dt>
                      <dd>
                        {resident.memoryTraits.longCapacity.toLocaleString(
                          "ja-JP",
                        )}{" "}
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
                    <p>
                      SOULの記述から判断できない項目には標準値を使用しています。
                    </p>
                  )}
                  {resident?.memoryAssessmentState === "Failed" && (
                    <p>
                      記憶特性の評価結果を確定できませんでした。確定済みの記憶と容量は保持しています。接続とモデルを確認し、停止中にもう一度評価を承認してください。
                    </p>
                  )}
                  {resident?.memoryAssessmentState === "ReviewRequired" && (
                    <p>
                      前回の記憶特性評価の利用実績を設定の「復旧」で確認してください。通信が中断した場合は対象モデルの応答も確認してください。
                    </p>
                  )}
                  {resident?.memoryAssessmentState === "SettlementRequired" && (
                    <p>
                      前回の評価は利用実績の精算が未完了です。設定の「復旧」で利用実績を確認してください。
                    </p>
                  )}
                  {resident?.memoryAssessmentState === "SettledUnapplied" && (
                    <p>
                      前回の評価の利用実績は精算済みですが、容量は確定しませんでした。既存の容量は保持しています。もう一度評価する場合は、会話を停止して新しい評価を承認してください。追加の利用量や料金が発生する場合があります。
                    </p>
                  )}
                  {resident &&
                    resident.memoryAssessmentState !== "SettlementRequired" &&
                    (resident.memoryAssessmentRevision ||
                      memoryConfirmation?.agentId === agent.id) &&
                    profile &&
                    (resident.memoryAssessmentState !== "ReviewRequired" ||
                      resident.memoryUnknownExecutionId) && (
                      <ActionDialog
                        title={displayName + "の記憶特性を評価"}
                        guideTarget={`memory:${agent.id}`}
                        buttonLabel={
                          resident.memoryTraits?.origin === "Assessed"
                            ? "記憶特性を再評価"
                            : "記憶特性を評価"
                        }
                        busy={busy}
                        disabled={!resident.memoryAssessmentRevision}
                        onOpened={() => {
                          const assessmentRevision =
                            resident.memoryAssessmentRevision;
                          if (!assessmentRevision) return;
                          setMemoryConfirmation({
                            agentId: agent.id,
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
                        {memoryConfirmation?.agentId === agent.id && (
                          <>
                            <ResourceRecipient
                              profileId={memoryConfirmation.profileId}
                              profiles={memoryConfirmation.catalog.profiles}
                              connections={
                                memoryConfirmation.catalog.connections
                              }
                            />
                            <p>
                              本人のSOULを外部へ送信し、短期と長期の記憶力を1回のリクエストで評価します。世界のトークン予算を使用し、API利用料金が発生する場合があります。失敗時は現在の容量と記憶を保持します。
                            </p>
                            {memoryConfirmation.consent
                              .priorUnknownExecutionId && (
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
                            <button
                              disabled={
                                busy ||
                                !snapshot.realInferenceEnabled ||
                                snapshot.lifecycle !== "Stopped" ||
                                snapshot.runIntent ||
                                memoryConfirmation.consent
                                  .assessmentRevision !==
                                  resident.memoryAssessmentRevision
                              }
                              onClick={() =>
                                void command(
                                  () =>
                                    service.assessMemoryTraits(
                                      memoryConfirmation.agentId,
                                      memoryConfirmation.consent,
                                    ),
                                  "記憶特性の評価結果を確認しました。",
                                )
                              }
                            >
                              送信先を確認して評価する
                            </button>
                          </>
                        )}
                      </ActionDialog>
                    )}
                  {resident?.assessmentExecutionId && (
                    <p className="notice">
                      前の評価は未確定です。会話を止めて、利用実績と承認付きの復旧を確認してください。
                    </p>
                  )}
                </article>
              );
            })}
          </div>

          <p>
            お手入れは、参加中かどうかにかかわらず準備済みの住人へ届きます。外部送信は行いません。
          </p>
          <button
            type="button"
            disabled={busy}
            onClick={() =>
              void command(
                () => service.care(world.id),
                "お手入れを受け付けました。",
              )
            }
          >
            お手入れ
          </button>
        </section>
      )}
      {page === "usage" && service.companion && (
        <a href="#companion-usage">観察仲間の利用量</a>
      )}
      {page === "usage" && world && (
        <>
          <section className="settings-card budget-overview">
            <h3 id="world-budget">世界のトークン</h3>
            {tokens ? (
              <>
                <dl className="budget-summary">
                  <div>
                    <dt>世界の上限</dt>
                    <dd>
                      {tokens.mode === "Uncapped" ? "上限なし" : tokens.limit}
                    </dd>
                  </div>
                  <div>
                    <dt>利用可能量</dt>
                    <dd>{tokens.available ?? "上限なし"}</dd>
                  </div>
                  <div>
                    <dt>確定した利用の消費率</dt>
                    <dd>
                      {tokens.limit === "0"
                        ? "表示できません"
                        : tokens.consumptionBasisPoints == null
                          ? "上限なし"
                          : tokenPercent(BigInt(tokens.consumptionBasisPoints))}
                    </dd>
                  </div>
                  <div>
                    <dt>確定した利用</dt>
                    <dd>{tokenQuantity.format(BigInt(tokens.consumed))}</dd>
                  </div>
                  {tokens.overspent != null && tokens.overspent !== "0" && (
                    <div>
                      <dt>確定した超過</dt>
                      <dd>{tokenQuantity.format(BigInt(tokens.overspent))}</dd>
                    </div>
                  )}
                </dl>
                <WorldUsageHistory tokens={tokens} service={service} />
                {tokens.admissionBlocked && (
                  <p className="notice">
                    確定した利用の計上処理を確認するまで、新しい会話を待機します。
                  </p>
                )}
              </>
            ) : (
              <p>世界の上限を確認してから、外部送信を始められます。</p>
            )}
            <ActionDialog
              title="世界の上限設定"
              guideTarget="budget"
              busy={busy}
            >
              <ResourceTokenSettings
                key={tokens?.revision ?? 0}
                value={tokens ?? undefined}
                busy={busy}
                save={(value) =>
                  command(
                    () =>
                      service.configureWorld(
                        world.id,
                        tokens?.revision ?? 0,
                        value,
                      ),
                    "世界の上限を保存しました。",
                  )
                }
              />
            </ActionDialog>
            {tokens?.cycle === "Manual" && (
              <ActionDialog title="新しい期間に更新" busy={busy}>
                <p>
                  過去期間の利用・保留と履歴を残し、新しい期間を始めます。会話は自動開始しません。
                </p>
                <button
                  disabled={busy}
                  onClick={() =>
                    void command(
                      () => service.renewWorldPeriod(world.id, tokens.revision),
                      "新しい期間へ更新しました。",
                    )
                  }
                >
                  期間を更新する
                </button>
              </ActionDialog>
            )}
          </section>
        </>
      )}
      {page === "usage" && (
        <UsagePeriodTools
          key={`${world?.id ?? ""}:${companionUsageWorldId ?? ""}`}
          snapshot={snapshot}
          service={service}
          busy={busy}
          command={command}
          companionUsageWorldId={companionUsageWorldId}
          companionRevision={companionRevision}
        />
      )}
      {page === "usage" &&
      (world || snapshot.settings.retiredUsageWorldIds?.length) ? (
        <ResourceUsage
          key={world?.id ?? "retired-worlds"}
          worldId={world?.id ?? null}
          retiredWorldIds={snapshot.settings.retiredUsageWorldIds}
          service={service}
          busy={busy}
        />
      ) : null}
      {page === "usage" && service.companion && (
        <CompanionUsageSection
          service={service.companion}
          resources={service}
          initialWorldId={companionUsageWorldId ?? world?.id}
          focusOnOpen={companionUsageWorldId !== undefined}
          revision={companionRevision}
        />
      )}
      {!world && (page === "residents" || page === "usage") && (
        <button onClick={() => onNavigate("garden")}>
          箱庭で世界を登録する
        </button>
      )}
      {page === "settings" && (
        <SettingsContents
          snapshot={snapshot}
          service={service}
          busy={busy}
          command={command}
          destination={settingsSection}
          openUsage={() => onNavigate("usage")}
          companionModelId={companionModelId}
          onCompanionModelChange={onCompanionModelChange}
          fileTransfer={
            <SettingsFileTransfer
              snapshot={snapshot}
              service={service}
              busy={busy}
              stale={snapshotStale}
              command={command}
              destination={fileTransferDestination}
              fromPreparation={guideTarget === "world-set-samples"}
              onPrepare={(target) => onNavigate("garden", target)}
            />
          }
        />
      )}
      {snapshot.pending.some((p) => p.status === "Accepted") && (
        <p role="status">
          受け付けた変更は、安全な処理の区切りで反映されます。
        </p>
      )}
    </section>
  );
}

function UsagePeriodTools({
  snapshot,
  service,
  busy,
  command,
  companionUsageWorldId,
  companionRevision,
}: {
  snapshot: Snapshot;
  service: ResourceApplicationService;
  busy: boolean;
  command: ResourceCommand;
  companionUsageWorldId?: string;
  companionRevision: number;
}) {
  const current = snapshot.catalog.world;
  const all = snapshot.observationWorlds?.length
    ? snapshot.observationWorlds
    : current
      ? [current]
      : [];
  const retired = (snapshot.settings.retiredUsageWorldIds ?? []).map(
    (id, index) => ({ id, name: `削除済みの世界 ${index + 1}` }),
  );
  const named = [...all, ...retired];
  const choices = named.map((world, index) => ({
    id: world.id,
    name: distinctName(named, index),
  }));
  const tokens = snapshot.settings.worldTokens;
  return (
    <>
      <PeriodUsageAdjustments
        service={service}
        busy={busy}
        worlds={choices}
        initialWorld={companionUsageWorldId ?? current?.id ?? ""}
        initialAccount={companionUsageWorldId ? "Companion" : "World"}
        revision={JSON.stringify([
          tokens?.periodId,
          tokens?.revision,
          tokens?.consumed,
          companionRevision,
        ])}
      />
      <UsageReviewDetails
        snapshot={snapshot}
        service={service}
        busy={busy}
        command={command}
        worlds={choices.slice(0, all.length)}
      />
    </>
  );
}

function SettingsContents({
  destination,
  openUsage,
  fileTransfer,
  companionModelId,
  onCompanionModelChange,
  ...props
}: {
  snapshot: Snapshot;
  service: ResourceApplicationService;
  busy: boolean;
  command: ResourceCommand;
  destination?: SettingsSection;
  fileTransfer: React.ReactNode;
  openUsage: () => void;
  companionModelId: string;
  onCompanionModelChange: (id: string) => void;
}) {
  const { snapshot, service, busy, command } = props;
  const hasTray = typeof snapshot.trayConfirmationSuppressed === "boolean";
  const [selected, setSelected] = useState<SettingsSectionId | undefined>(
    destination,
  );
  const content = useRef<HTMLDivElement>(null);
  const sections: {
    id: SettingsSectionId;
    label: string;
    body: React.ReactNode;
  }[] = [];

  if (hasTray) {
    sections.push({
      id: "settings-tray",
      label: "タスクトレイ",
      body: (
        <>
          <h3 tabIndex={-1}>タスクトレイ</h3>
          {snapshot.trayConfirmationSuppressed ? (
            <button
              type="button"
              disabled={busy}
              onClick={() =>
                void command(
                  () => service.restoreTrayConfirmation(),
                  "次回から格納前に確認を表示します。",
                  () =>
                    "確認の再表示を保存できませんでした。もう一度お試しください。",
                  false,
                )
              }
            >
              トレイ格納の確認を再表示する
            </button>
          ) : (
            <p>格納前に確認を表示します。</p>
          )}
        </>
      ),
    });
  }
  sections.push(
    {
      id: "settings-connections",
      label: "接続とモデル",
      body: <ResourceConnections {...props} />,
    },
    {
      id: "usage-recovery",
      label: "復旧",
      body: <ResourceRecovery {...props} openUsage={openUsage} />,
    },
    {
      id: "settings-file-transfer",
      label: "インポート・エクスポート",
      body: fileTransfer,
    },
  );
  if (service.companion) {
    sections.push({
      id: "settings-companion",
      label: "観察仲間",
      body: (
        <CompanionSettings
          service={service.companion}
          catalog={snapshot.editingCatalog}
          modelId={companionModelId}
          onModelChange={onCompanionModelChange}
        />
      ),
    });
  }
  sections.push({
    id: "settings-app-info",
    label: "アプリ情報",
    body: (
      <>
        <h3 tabIndex={-1}>アプリ情報</h3>
        <p>Mederium {snapshot.appVersion}</p>
      </>
    ),
  });
  const current = sections.find(({ id }) => id === selected) ?? sections[0];

  function focusSection(id: SettingsSectionId) {
    const heading = content.current?.querySelector<HTMLHeadingElement>(
      `#${id} h3`,
    );
    heading?.focus({ preventScroll: true });
    heading?.scrollIntoView({ block: "start", inline: "nearest" });
  }

  useLayoutEffect(() => {
    if (destination) {
      setSelected(destination);
      focusSection(destination);
    }
  }, [destination]);

  useLayoutEffect(() => {
    if (!hasTray) {
      setSelected((id) => (id === "settings-tray" ? undefined : id));
    }
  }, [hasTray]);

  return (
    <div className="settings-panes">
      <nav className="settings-contents" aria-label="設定の目次">
        <ul>
          {sections.map(({ id, label }) => (
            <li key={id}>
              <button
                type="button"
                aria-current={id === current.id ? "location" : undefined}
                onClick={() => {
                  setSelected(id);
                  focusSection(id);
                }}
              >
                {label}
              </button>
            </li>
          ))}
        </ul>
      </nav>
      <div className="settings-detail" ref={content}>
        {sections.map(({ id, body }) => (
          <div key={id} id={id} className="settings-card">
            {body}
          </div>
        ))}
      </div>
    </div>
  );
}
