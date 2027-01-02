import { distinctName } from "./WorldSetFiles.js";
import { SettingsFileTransfer } from "./SettingsFileTransfer.js";
import type { FileTransferDestination } from "./SettingsFileTransfer.js";
import { useLayoutEffect, useRef, useState } from "react";
import { WorldPlaceTree } from "./WorldPlaceTree.js";
import { managedPlaceRoster } from "./managedPlaceRoster.js";
import type { WorldTreeExpansion } from "./useWorldTreeExpansion.js";
import type {
  GardenDeletionGuard,
  GardenTarget,
  ObservationDestination,
  ResourceApplicationService,
  SampleDraft,
  Snapshot,
} from "./resourceApplication.js";
import { ActionDialog } from "./ActionDialog.js";
import { CommandTarget, InlineCommandFeedback } from "./CommandFeedback.js";
import type { CommandCompletion } from "./CommandFeedback.js";
import { ResidentMembership } from "./ResidentMembership.js";
import {
  GardenDetails,
  ResourcePlaceEditor,
  useGardenDetail,
} from "./GardenDetails.js";
import { ResourceConnections } from "./ResourceConnections.js";
import { CompanionSettings } from "./CompanionSettings.js";
import {
  ResourceRecovery,
  UsageReviewDetails,
  WORLDLESS_REVIEW_WORLD,
} from "./ResourceRecovery.js";
import { ResourceUsage } from "./ResourceUsage.js";
import { ResourceUsageHistory } from "./ResourceUsageHistory.js";
import {
  ObservationAddButton,
  ObservationCreation,
} from "./ObservationCreation.js";
import type { ObservationCreationTarget } from "./ObservationCreation.js";
import { ResourceResidentCard } from "./ResourceResidentCard.js";
import {
  ResourceResidentEditor,
  ResourceSampleEditor,
  ResourceWorldEditor,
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
export type ResourceNavigation = (
  page: ManagementPage | "observe",
  target?: string,
  section?: SettingsSection | FileTransferDestination,
) => void;
export type ResourceCommand = (
  work: () => Promise<unknown>,
  notice: string | (() => string),
  failureContext?: string | ((error: unknown) => string),
  completesGuide?: boolean,
  options?: {
    completion?: CommandCompletion;
    source?: Element;
    noticeInDialog?: boolean;
  },
) => Promise<boolean>;

export function ResourceManagement({
  snapshot,
  service,
  busy,
  command,
  settingsSection,
  fileTransferDestination,
  companionUsageWorldId,
  page,
  onNavigate,
  onRecoveryUsage = () => onNavigate("usage"),
  guideTarget,
  onReturnFromPreparation,
  gardenWorldAdd,
  gardenExpansion,
  membershipExpansion,
  onMembershipOpened,
  snapshotPending,
  snapshotStale,
  gardenTarget,
  onGardenTarget,
  residentTarget,
  usageWorldId,
  onGardenResidents,
  onGardenUsage,
  onObserveTarget,
  onDeleteGardenTarget,
}: {
  gardenTarget?: GardenTarget;
  onGardenTarget: (target: GardenTarget) => void;
  residentTarget?: GardenTarget;
  usageWorldId?: string;
  onGardenResidents: (target: GardenTarget) => void;
  onGardenUsage: (target: GardenTarget) => void;
  onObserveTarget: (target: ObservationDestination) => void;
  onDeleteGardenTarget: (
    target: GardenDeletionGuard,
    context: NonNullable<Snapshot["operationContext"]>,
  ) => Promise<boolean>;
  settingsSection?: SettingsSection;
  fileTransferDestination?: FileTransferDestination;
  companionUsageWorldId?: string;
  guideTarget?: string;
  onReturnFromPreparation?: () => void;
  gardenWorldAdd: React.RefObject<HTMLButtonElement | null>;
  gardenExpansion: WorldTreeExpansion;
  membershipExpansion: WorldTreeExpansion;
  onMembershipOpened: (worldId: string | null) => void;
  snapshotPending: boolean;
  snapshotStale: boolean;
  page: ManagementPage;
  onNavigate: ResourceNavigation;
  onRecoveryUsage?: () => void;
  snapshot: Snapshot;
  service: ResourceApplicationService;
  busy: boolean;
  command: ResourceCommand;
}) {
  const residentListHeading = useRef<HTMLHeadingElement>(null);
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
            places: catalog.place
              ? [{ ...catalog.place, participants: [] }]
              : [],
          },
        ]
      : []);
  const [residentFilter, setResidentFilter] = useState(residentTarget);
  const linkedResidents =
    page === "residents" && residentFilter === residentTarget
      ? residentTarget
      : undefined;
  const filterWorld = gardenWorlds.find(
    ({ id }) => id === residentFilter?.worldId,
  );
  const filterPlaceMissing =
    !!residentFilter?.placeId &&
    !filterWorld?.places.some(({ id }) => id === residentFilter.placeId);
  const filterMissing =
    !!residentFilter && (!filterWorld || filterPlaceMissing);
  const residentScopeIsLocal =
    !residentFilter ||
    (residentFilter.worldId === snapshot.catalog.world?.id &&
      (!residentFilter.placeId ||
        residentFilter.placeId === snapshot.catalog.place?.id));
  const residentOperationKey = JSON.stringify([
    snapshot.catalog.world?.id,
    snapshot.catalog.place?.id,
    residentFilter?.worldId,
    residentFilter?.placeId,
  ]);
  const selectedTarget =
    page === "garden"
      ? gardenTarget
      : linkedResidents
        ? residentTarget
        : undefined;
  const treeWorldIndex = gardenWorlds.findIndex(
    (item) => item.id === selectedTarget?.worldId,
  );
  const treeWorld = gardenWorlds[treeWorldIndex];
  const treePlaceIndex =
    treeWorld?.places.findIndex(
      (item) => item.id === selectedTarget?.placeId,
    ) ?? -1;
  const selectedExists =
    !!treeWorld && (!selectedTarget?.placeId || treePlaceIndex >= 0);
  const loaded = useGardenDetail(
    selectedExists ? selectedTarget : undefined,
    snapshot,
    service,
  );
  const missing =
    !!selectedTarget && (!selectedExists || loaded.detail === null);
  const placeRegistration =
    guideTarget === "place" && !catalog.place ? world : null;
  const displayWorldName =
    treeWorld && distinctName(gardenWorlds, treeWorldIndex);
  const displayPlaceName =
    treeWorld && treePlaceIndex >= 0
      ? distinctName(treeWorld.places, treePlaceIndex)
      : undefined;
  const getRoster = managedPlaceRoster(snapshot, snapshotStale);
  const creationDisabled =
    busy ||
    snapshot.busy ||
    snapshotPending ||
    snapshot.runIntent ||
    !["Stopped", "Paused"].includes(snapshot.lifecycle);

  const linkedUsageWorldId = usageWorldId ?? companionUsageWorldId;
  const initialUsageWorldId = linkedUsageWorldId ?? snapshot.catalog.world?.id;
  const retiredUsageWorldIds = snapshot.settings.retiredUsageWorldIds ?? [];
  const namedUsageWorlds = [
    ...(page === "usage" ? gardenWorlds : []),
    ...(page === "usage" ? retiredUsageWorldIds : []).map((id) => ({
      id,
      name: "削除済みの世界（" + id + "）",
    })),
  ];
  const usageWorlds = namedUsageWorlds.map(({ id }, index) => ({
    id,
    name: distinctName(namedUsageWorlds, index),
  }));
  const tokens = snapshot.settings.worldTokens;
  const blockedWorldIndex = tokens?.admissionBlocked
    ? gardenWorlds.findIndex(({ id }) => id === tokens.worldId)
    : -1;
  const memberships = new Map(
    snapshot.editingMemberships.map((m) => [m.agentId, m.present]),
  );
  const residents = new Map(snapshot.residents.map((r) => [r.id, r]));
  const managedInScope = snapshot.managedResidents?.filter(
    (entry) =>
      !residentFilter ||
      (entry.worldId === residentFilter.worldId &&
        (!residentFilter.placeId || entry.placeId === residentFilter.placeId)),
  );
  const linkedEntries = loaded.detail?.residents.filter(
    (entry) =>
      !linkedResidents ||
      !linkedResidents.placeId ||
      entry.placeId === linkedResidents.placeId,
  );
  const residentEntries = managedInScope
    ? managedInScope.map((managed) => ({
        identity: {
          ...managed.definition,
          worldId: managed.worldId,
          placeId: managed.placeId,
          present: managed.present,
          iconDataUrl:
            managed.definition.iconDataUrl ??
            linkedEntries?.find(({ id }) => id === managed.definition.id)
              ?.iconDataUrl,
        },
        managed,
      }))
    : linkedResidents
      ? (linkedEntries?.map((entry) => ({
          identity: { ...entry, worldId: linkedResidents.worldId },
          managed: undefined,
        })) ?? [])
      : catalog.agents.map((agent) => {
          const resident = residents.get(agent.id);
          return {
            identity: {
              ...agent,
              placeId: resident?.placeId,
              present: memberships.get(agent.id) === true,
            },
            managed: undefined,
          };
        });
  const residentIdentities = residentEntries.map(({ identity }) => identity);
  const initialGarden =
    page === "garden" && !gardenWorlds.length && !guideTarget;
  return (
    <section
      className={
        initialGarden ? "management-hub initial-garden" : "management-hub"
      }
      aria-label={pageNames[page]}
    >
      {!(
        (gardenWorlds.length && page === "garden") ||
        page === "residents"
      ) && <h2>{pageNames[page]}</h2>}
      {page === "settings" && <p className="scope-caption">アプリ共通設定</p>}
      <InlineCommandFeedback />
      {page === "garden" && (
        <>
          {snapshot.legacyDataPresent && (
            <p className="notice">
              以前の保存データはそのまま残しています。この画面では新しい保存領域の箱庭を使います。
            </p>
          )}
          {!gardenWorlds.length && (
            <section className="settings-card" id="world-registration">
              <h3>ローカルから箱庭を始める</h3>
              <p>
                サンプルを確認して箱庭を登録できます。登録時に外部送信はありません。
              </p>
              {!!snapshot.managedResidents?.length && (
                <button type="button" onClick={() => onNavigate("residents")}>
                  全住人を見る
                </button>
              )}
              {snapshot.worldSetAvailable ? (
                <button
                  type="button"
                  disabled={
                    busy ||
                    snapshot.lifecycle !== "Stopped" ||
                    snapshot.runIntent
                  }
                  onClick={() =>
                    onNavigate("settings", undefined, { operation: "samples" })
                  }
                >
                  サンプルワールドを選ぶ
                </button>
              ) : guideTarget === "samples" ? (
                <ActionDialog
                  title="サンプルを確認"
                  guideTarget="samples"
                  closeOnSuccess={false}
                  busy={busy}
                  onOpened={(dialog) =>
                    void command(
                      async () => {
                        setSamples(await service.sampleDefinitions());
                      },
                      "",
                      undefined,
                      false,
                      { source: dialog },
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
              {!snapshot.worldSetAvailable &&
                samples &&
                guideTarget !== "samples" && (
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
          <div
            className={
              gardenWorlds.length || !guideTarget ? "garden-panes" : undefined
            }
          >
            {(gardenWorlds.length > 0 || !guideTarget) && (
              <WorldPlaceTree
                mode="garden"
                worlds={
                  snapshot.observationWorlds || world ? gardenWorlds : undefined
                }
                selected={selectedTarget}
                expansion={gardenExpansion}
                getRoster={getRoster}
                onSelectWorld={(item) => onGardenTarget({ worldId: item.id })}
                onSelectPlace={(item, place) =>
                  onGardenTarget({ worldId: item.id, placeId: place.id })
                }
                renderHeaderAction={
                  guideTarget
                    ? undefined
                    : () => (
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
                      )
                }
                renderWorldAction={
                  guideTarget
                    ? undefined
                    : (item, displayName) => (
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
                      )
                }
              />
            )}
            <CommandTarget
              as="section"
              className="settings-card garden-detail"
              revision={JSON.stringify([
                selectedTarget?.worldId,
                selectedTarget?.placeId,
                treeWorld?.revision,
                treeWorld?.places[treePlaceIndex]?.revision,
              ])}
            >
              {selectedExists && !placeRegistration && (
                <small>
                  {selectedTarget?.placeId
                    ? `${displayWorldName} / 場`
                    : "世界"}
                </small>
              )}
              <h3>
                {placeRegistration
                  ? "場を登録"
                  : missing && gardenWorlds.length
                    ? "対象を選択"
                    : (displayPlaceName ?? displayWorldName ?? "世界を登録")}
              </h3>
              <InlineCommandFeedback />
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
              {placeRegistration && (
                <ActionDialog title="場の設定" guideTarget="place" busy={busy}>
                  <ResourcePlaceEditor
                    value={null}
                    worldId={placeRegistration.id}
                    busy={busy}
                    save={(value) =>
                      command(
                        () => service.savePlace(value),
                        "場の設定を受け付けました。",
                      )
                    }
                  />
                </ActionDialog>
              )}
              {gardenWorlds.length === 0 && !placeRegistration && (
                <ActionDialog
                  title="自分で世界を登録"
                  guideTarget="world"
                  busy={busy}
                >
                  <ResourceWorldEditor
                    busy={busy}
                    save={(value) =>
                      command(
                        () => service.saveWorld(value),
                        "世界の設定を受け付けました。",
                      )
                    }
                  />
                </ActionDialog>
              )}
              {!placeRegistration && missing && gardenWorlds.length > 0 && (
                <p role="status">
                  対象が見つかりません。箱庭一覧から選び直してください。
                </p>
              )}
              {!placeRegistration &&
                !missing &&
                selectedTarget &&
                (loaded.error ? (
                  <p role="status">
                    箱庭の詳細を読み込めませんでした。{" "}
                    <button type="button" onClick={loaded.retry}>
                      詳細を読み直す
                    </button>
                  </p>
                ) : loaded.detail ? (
                  <>
                    <GardenDetails
                      key={JSON.stringify(selectedTarget)}
                      detail={loaded.detail}
                      snapshot={snapshot}
                      stale={snapshotStale}
                      detailFresh={loaded.fresh}
                      busy={busy}
                      service={service}
                      command={command}
                      onResidents={onGardenResidents}
                      onUsage={onGardenUsage}
                      onObserve={onObserveTarget}
                      onDelete={onDeleteGardenTarget}
                      displayWorldName={
                        displayWorldName ?? loaded.detail.world.name
                      }
                      displayPlaceName={displayPlaceName}
                    />
                  </>
                ) : (
                  <p role="status">箱庭の詳細を読み込んでいます…</p>
                ))}
            </CommandTarget>
          </div>
        </>
      )}
      {page === "residents" && (
        <section
          className="settings-card"
          aria-label={linkedResidents ? "選んだ対象の住人" : undefined}
        >
          <div className="section-heading resident-list-heading">
            <h2 id="world-residents" ref={residentListHeading} tabIndex={-1}>
              {linkedResidents
                ? `${displayPlaceName ?? displayWorldName ?? "選んだ対象"}の住人`
                : "住人"}
            </h2>
            {!linkedResidents &&
              (managedInScope ? (
                <ActionDialog
                  title="新しい住人を登録"
                  guideTarget="new-resident"
                  busy={busy}
                  disabled={
                    snapshot.lifecycle !== "Stopped" || snapshot.runIntent
                  }
                  onOpened={() =>
                    setDefaultAtRegistrationOpen(
                      snapshot.settings.defaultResidentModelProfileId,
                    )
                  }
                >
                  <ResourceResidentEditor
                    worldId=""
                    defaultModelProfileId={defaultAtRegistrationOpen}
                    profiles={snapshot.catalog.profiles}
                    connections={snapshot.catalog.connections}
                    busy={busy}
                    saveDefinition={(operation, definition) =>
                      command(
                        () =>
                          service.saveManagedResident(
                            operation,
                            definition,
                            snapshot.operationContext,
                          ),
                        `${definition.name}を世界未所属で登録しました。`,
                      )
                    }
                  />
                </ActionDialog>
              ) : world ? (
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
                            NotSent:
                              "未送信。住人カードから準備を確認してください",
                            CheckResult: "住人カードで結果を確認してください",
                            ReviewAccounting:
                              "利用実績と復旧を確認してください",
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
              ) : null)}
          </div>
          {snapshot.managedResidents && (
            <div className="resident-filters">
              <label>
                所属世界で絞り込む
                <select
                  value={residentFilter?.worldId ?? ""}
                  onChange={(event) => {
                    const worldId = event.currentTarget.value;
                    setResidentFilter(worldId ? { worldId } : undefined);
                  }}
                >
                  <option value="">すべての住人</option>
                  {residentFilter && !filterWorld && (
                    <option value={residentFilter.worldId} disabled>
                      選んだ世界が見つかりません
                    </option>
                  )}
                  {gardenWorlds.map((item, index) => (
                    <option key={item.id} value={item.id}>
                      {distinctName(gardenWorlds, index)}
                    </option>
                  ))}
                </select>
              </label>
              {filterWorld && (
                <label>
                  配置先の場で絞り込む
                  <select
                    value={residentFilter?.placeId ?? ""}
                    onChange={(event) => {
                      const placeId = event.currentTarget.value;
                      setResidentFilter({
                        worldId: filterWorld.id,
                        placeId: placeId || undefined,
                      });
                    }}
                  >
                    <option value="">
                      世界内のすべての住人（場未配置を含む）
                    </option>
                    {residentFilter?.placeId && filterPlaceMissing && (
                      <option value={residentFilter.placeId} disabled>
                        選んだ場が見つかりません
                      </option>
                    )}
                    {filterWorld.places.map((place, index) => (
                      <option key={place.id} value={place.id}>
                        {distinctName(filterWorld.places, index)}
                      </option>
                    ))}
                  </select>
                </label>
              )}
            </div>
          )}
          {missing ? (
            <p role="status">
              対象が見つかりません。箱庭から選び直してください。
            </p>
          ) : filterMissing ? (
            <p role="status">
              絞り込み先が見つかりません。世界または場を選び直してください。
            </p>
          ) : loaded.error ? (
            <p role="status">
              住人を読み込めませんでした。{" "}
              <button type="button" onClick={loaded.retry}>
                詳細を読み直す
              </button>
            </p>
          ) : linkedResidents && !loaded.detail ? (
            <p role="status">住人を読み込んでいます…</p>
          ) : residentEntries.length ? (
            <div className="resident-cards" key={residentOperationKey}>
              {residentEntries.map(({ identity, managed }, index) => {
                const agent = catalog.agents.find(
                  ({ id, worldId }) =>
                    id === identity.id && worldId === identity.worldId,
                );
                const displayName = distinctName(residentIdentities, index);
                return (
                  <ResourceResidentCard
                    key={JSON.stringify([identity.id, catalog.place?.id])}
                    identity={identity}
                    displayName={displayName}
                    agent={agent}
                    resident={agent ? residents.get(agent.id) : undefined}
                    managed={managed}
                    membership={
                      managed && (
                        <ResidentMembership
                          resident={managed}
                          displayName={displayName}
                          snapshot={snapshot}
                          snapshotStale={snapshotStale}
                          expansion={membershipExpansion}
                          onOpened={onMembershipOpened}
                          getRoster={getRoster}
                          service={service}
                          busy={busy}
                          command={command}
                        />
                      )
                    }
                    scopedActions={residentScopeIsLocal}
                    snapshot={snapshot}
                    snapshotStale={snapshotStale}
                    service={service}
                    busy={busy}
                    command={command}
                    onNavigate={onNavigate}
                    guideTarget={guideTarget}
                    listHeading={residentListHeading}
                  />
                );
              })}
            </div>
          ) : (
            <p role="status">
              {linkedResidents
                ? "この対象に住人はいません。"
                : "登録済みの住人はいません。"}
            </p>
          )}
          {linkedResidents && (
            <div className="detail-links">
              {!residentScopeIsLocal && (
                <p>
                  招待や退出を行うには、対象の場を観察先に切り替えてください。
                </p>
              )}
              <button type="button" onClick={() => onNavigate("garden")}>
                箱庭に戻る
              </button>
              {snapshot.managedResidents && (
                <button type="button" onClick={() => onNavigate("residents")}>
                  住人一覧を開く
                </button>
              )}
            </div>
          )}
          {world &&
            residentScopeIsLocal &&
            !missing &&
            (!linkedResidents || (!loaded.error && loaded.detail)) && (
              <>
                {!managedInScope && (
                  <p>
                    お手入れは、参加中かどうかにかかわらず準備済みの住人へ届きます。外部送信は行いません。
                  </p>
                )}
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
              </>
            )}
        </section>
      )}
      {page === "usage" && (
        <ResourceUsageHistory
          key={JSON.stringify([usageWorldId, companionUsageWorldId])}
          worlds={usageWorlds}
          retiredWorldIds={retiredUsageWorldIds}
          initialWorldId={initialUsageWorldId}
          fromCompanion={companionUsageWorldId !== undefined}
          service={service}
        />
      )}
      {page === "usage" && tokens?.admissionBlocked && (
        <p className="notice">
          世界「
          {blockedWorldIndex < 0
            ? tokens.worldId
            : distinctName(gardenWorlds, blockedWorldIndex)}
          」の案内。{" "}
          確定した利用の計上処理を確認するまで、新しい会話を待機します。
        </p>
      )}
      {page === "usage" && (
        <UsageReviewDetails
          key={JSON.stringify(["usage-review", linkedUsageWorldId])}
          snapshot={snapshot}
          service={service}
          busy={busy}
          command={command}
          worlds={[
            ...usageWorlds.slice(0, gardenWorlds.length),
            {
              id: WORLDLESS_REVIEW_WORLD,
              name: "世界に所属しない確認（接続確認）",
            },
          ]}
          initialWorldId={linkedUsageWorldId}
        />
      )}
      {page === "usage" && usageWorlds.length > 0 && (
        <ResourceUsage
          key={JSON.stringify(["usage-report", linkedUsageWorldId])}
          worlds={usageWorlds}
          initialWorldId={initialUsageWorldId}
          service={service}
          busy={busy}
        />
      )}
      {((page === "residents" &&
        !world &&
        !linkedResidents &&
        !snapshot.managedResidents) ||
        (page === "usage" && !usageWorlds.length)) && (
        <button onClick={() => onNavigate("garden")}>
          箱庭で世界を登録する
        </button>
      )}
      {page === "settings" && (
        <SettingsContents
          snapshot={snapshot}
          snapshotStale={snapshotStale}
          service={service}
          busy={busy}
          command={command}
          destination={settingsSection}
          openUsage={onRecoveryUsage}
          fileTransfer={
            <SettingsFileTransfer
              snapshot={snapshot}
              service={service}
              busy={busy}
              stale={snapshotStale}
              command={command}
              destination={fileTransferDestination}
              onReturnFromPreparation={onReturnFromPreparation}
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

function SettingsContents({
  destination,
  openUsage,
  fileTransfer,
  ...props
}: {
  snapshot: Snapshot;
  snapshotStale: boolean;
  service: ResourceApplicationService;
  busy: boolean;
  command: ResourceCommand;
  destination?: SettingsSection;
  fileTransfer: React.ReactNode;
  openUsage: () => void;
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
    commandRevision?: string;
    body: React.ReactNode;
  }[] = [];

  if (hasTray) {
    sections.push({
      id: "settings-tray",
      label: "タスクトレイ",
      commandRevision: `settings-tray:${snapshot.trayConfirmationSuppressed}`,
      body: (
        <>
          <h3 tabIndex={-1}>タスクトレイ</h3>
          <InlineCommandFeedback />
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
        {sections.map(({ id, body, commandRevision }) => (
          <CommandTarget
            as="div"
            key={id}
            id={id}
            className="settings-card"
            revision={commandRevision}
          >
            {body}
          </CommandTarget>
        ))}
      </div>
    </div>
  );
}
