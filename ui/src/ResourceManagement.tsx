import { distinctName } from "./WorldSetFiles.js";
import { SettingsFileTransfer } from "./SettingsFileTransfer.js";
import type { FileTransferDestination } from "./SettingsFileTransfer.js";
import { useId, useLayoutEffect, useRef, useState } from "react";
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
import { AgentAvatar } from "./AgentAvatar.js";
import {
  GardenDetails,
  GardenResidentList,
  ResourcePlaceEditor,
  useGardenDetail,
} from "./GardenDetails.js";
import { ResourceConnections } from "./ResourceConnections.js";
import { CompanionSettings } from "./CompanionSettings.js";
import { ResourceRecovery, UsageReviewDetails } from "./ResourceRecovery.js";
import { ResourceUsage } from "./ResourceUsage.js";
import { ResourceUsageHistory } from "./ResourceUsageHistory.js";
import {
  ObservationAddButton,
  ObservationCreation,
} from "./ObservationCreation.js";
import type { ObservationCreationTarget } from "./ObservationCreation.js";
import { ResidentMembership } from "./ResidentMembership.js";
import { ResidentDeletion } from "./ResidentDeletion.js";
import { ResourceResidentCard } from "./ResourceResidentCard.js";
import { residentModelStatus } from "./resourceResidentModel.js";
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
  preparation,
  gardenWorldAdd,
  gardenExpansion,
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
  preparation?: React.ReactNode;
  gardenWorldAdd: React.RefObject<HTMLButtonElement | null>;
  gardenExpansion: WorldTreeExpansion;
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
  const gardenListId = useId();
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
    page === "residents" && residentTarget && residentFilter === residentTarget;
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
  const gardenExpanded = page === "garden" && gardenExpansion.expanded;
  const visibleGardenWorlds = gardenExpanded ? gardenWorlds : [];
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
  const managedDefinitions =
    managedInScope?.map(({ definition }) => definition) ?? [];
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
        (world && page === "residents")
      ) && <h2>{pageNames[page]}</h2>}
      {page === "settings" && <p className="scope-caption">アプリ共通設定</p>}
      <InlineCommandFeedback />
      {page === "garden" && (
        <>
          {!gardenWorlds.length && preparation}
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
              <aside aria-label="世界と場" className="garden-tree">
                <div className="garden-tree-heading">
                  <button
                    className="garden-tree-toggle"
                    type="button"
                    aria-label={
                      gardenExpanded ? "箱庭一覧を閉じる" : "箱庭一覧を開く"
                    }
                    aria-expanded={gardenExpanded}
                    aria-controls={gardenListId}
                    onClick={gardenExpansion.toggleExpanded}
                  >
                    <span aria-hidden="true">{gardenExpanded ? "«" : "»"}</span>
                  </button>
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
                <ul id={gardenListId} hidden={!gardenExpanded}>
                  {visibleGardenWorlds.map((item, index) => {
                    const expanded = gardenExpansion.isWorldOpen(item.id);
                    const displayName = distinctName(gardenWorlds, index);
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
                            onClick={() => gardenExpansion.toggleWorld(item.id)}
                          >
                            {expanded ? "▾" : "▸"}
                          </button>
                          <button
                            className="tree-world-name"
                            type="button"
                            title={displayName}
                            aria-current={
                              selectedTarget?.worldId === item.id &&
                              !selectedTarget.placeId
                                ? "true"
                                : undefined
                            }
                            onClick={() => onGardenTarget({ worldId: item.id })}
                          >
                            <span
                              className="tree-mark world-mark"
                              aria-hidden="true"
                            />
                            {displayName}
                          </button>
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
                        {expanded && item.places.length > 0 && (
                          <ul>
                            {item.places.map((place, placeIndex) => (
                              <li key={place.id}>
                                <button
                                  type="button"
                                  aria-current={
                                    selectedTarget?.worldId === item.id &&
                                    selectedTarget.placeId === place.id
                                      ? "true"
                                      : undefined
                                  }
                                  onClick={() =>
                                    onGardenTarget({
                                      worldId: item.id,
                                      placeId: place.id,
                                    })
                                  }
                                >
                                  <span
                                    className="tree-mark place-mark"
                                    aria-hidden="true"
                                  />
                                  {distinctName(item.places, placeIndex)}
                                </button>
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
                      treeWorld={treeWorld}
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
      {page === "residents" && snapshot.managedResidents && (
        <>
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
          {filterMissing && (
            <p role="status">
              絞り込み先が見つかりません。世界または場を選び直してください。
            </p>
          )}
        </>
      )}
      {linkedResidents && (
        <section className="settings-card" aria-label="選んだ対象の住人">
          <h2>{displayPlaceName ?? displayWorldName ?? "選んだ対象"}の住人</h2>
          {missing ? (
            <p>対象が見つかりません。箱庭から選び直してください。</p>
          ) : loaded.error ? (
            <p>
              住人を読み込めませんでした。{" "}
              <button type="button" onClick={loaded.retry}>
                詳細を読み直す
              </button>
            </p>
          ) : loaded.detail ? (
            <GardenResidentList detail={loaded.detail} world={treeWorld} />
          ) : (
            <p role="status">住人を読み込んでいます…</p>
          )}
          {!residentScopeIsLocal && (
            <p>招待や退出を行うには、対象の場を観察先に切り替えてください。</p>
          )}
          <button type="button" onClick={() => onNavigate("garden")}>
            箱庭に戻る
          </button>
          {snapshot.managedResidents && (
            <button
              type="button"
              onClick={() => {
                setResidentFilter(undefined);
                onNavigate("residents");
              }}
            >
              住人一覧を開く
            </button>
          )}
        </section>
      )}
      {page === "residents" &&
        managedInScope &&
        !filterMissing &&
        (!linkedResidents || (selectedExists && loaded.detail)) && (
          <section key={residentOperationKey} className="settings-card">
            <div className="section-heading">
              <h2 id="world-residents" ref={residentListHeading} tabIndex={-1}>
                {linkedResidents ? "所属・配置" : "住人"}
              </h2>
              {!linkedResidents && (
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
              )}
            </div>
            <div className="resident-cards">
              {managedInScope.map((entry, index) => {
                const definition = entry.definition;
                const displayName = distinctName(managedDefinitions, index);
                const scoped = residentScopeIsLocal
                  ? catalog.agents.find(({ id }) => id === definition.id)
                  : undefined;
                const savedModel = scoped
                  ? undefined
                  : residentModelStatus(snapshot, definition, snapshotStale)
                      .text;
                return (
                  <div className="settings-card" key={definition.id}>
                    {scoped ? (
                      <ResourceResidentCard
                        key={JSON.stringify([scoped.id, catalog.place?.id])}
                        agent={scoped}
                        displayName={displayName}
                        resident={residents.get(scoped.id)}
                        present={entry.present}
                        snapshot={snapshot}
                        snapshotStale={snapshotStale}
                        service={service}
                        busy={busy}
                        command={command}
                        onNavigate={onNavigate}
                        guideTarget={guideTarget}
                        listHeading={residentListHeading}
                      />
                    ) : (
                      <>
                        <h3>{displayName}</h3>
                        <AgentAvatar
                          name={definition.name}
                          iconDataUrl={definition.iconDataUrl}
                        />
                        <p>{savedModel}</p>
                        {entry.worldId !== null && (
                          <p>
                            個別設定を変更するには、所属する世界の場を観察先にして、住人一覧を開いてください。
                          </p>
                        )}
                        {entry.worldId === null && (
                          <>
                            <ActionDialog
                              title={`${displayName}の設定`}
                              buttonLabel="設定を見る"
                              busy={busy}
                              disabled={
                                snapshot.lifecycle !== "Stopped" ||
                                snapshot.runIntent
                              }
                            >
                              <p>{savedModel}</p>
                              <ResourceResidentEditor
                                key={definition.revision}
                                value={{
                                  ...definition,
                                  worldId: "",
                                  markdown: definition.markdown ?? "",
                                }}
                                worldId=""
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
                                  )
                                }
                              />
                            </ActionDialog>
                            <DefinitionCorrection
                              definition={{
                                ...definition,
                                worldId: "",
                                markdown: definition.markdown ?? "",
                              }}
                              definitionName="SOUL"
                              operationContext={snapshot.operationContext}
                              stopped={
                                snapshot.lifecycle === "Stopped" &&
                                !snapshot.runIntent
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
                          </>
                        )}
                      </>
                    )}
                    <ResidentMembership
                      resident={entry}
                      displayName={displayName}
                      snapshot={snapshot}
                      service={service}
                      busy={busy}
                      command={command}
                    />
                    {!linkedResidents && (
                      <ResidentDeletion
                        resident={entry}
                        displayName={displayName}
                        snapshot={snapshot}
                        service={service}
                        busy={busy}
                        command={command}
                        onDeleted={() => residentListHeading.current?.focus()}
                      />
                    )}
                  </div>
                );
              })}
            </div>
            {world && residentScopeIsLocal && (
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
            )}
          </section>
        )}
      {page === "residents" &&
        world &&
        residentScopeIsLocal &&
        !snapshot.managedResidents && (
          <section key={residentOperationKey} className="settings-card">
            <div className="section-heading">
              <h2 id="world-residents" ref={residentListHeading} tabIndex={-1}>
                住人
              </h2>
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
              {catalog.agents.map((agent, index) => (
                <ResourceResidentCard
                  key={JSON.stringify([agent.id, catalog.place?.id])}
                  agent={agent}
                  displayName={distinctName(catalog.agents, index)}
                  resident={residents.get(agent.id)}
                  present={memberships.get(agent.id) === true}
                  snapshot={snapshot}
                  snapshotStale={snapshotStale}
                  service={service}
                  busy={busy}
                  command={command}
                  onNavigate={onNavigate}
                  guideTarget={guideTarget}
                  listHeading={residentListHeading}
                />
              ))}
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
          worlds={usageWorlds.slice(0, gardenWorlds.length)}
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
              fromPreparation={guideTarget === "world-set-samples"}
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
