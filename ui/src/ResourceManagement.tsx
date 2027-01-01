import { distinctName } from "./WorldSetFiles.js";
import { SettingsFileTransfer } from "./SettingsFileTransfer.js";
import type { FileTransferDestination } from "./SettingsFileTransfer.js";
import { useId, useLayoutEffect, useRef, useState } from "react";
import type { WorldTreeExpansion } from "./useWorldTreeExpansion.js";
import type {
  Place,
  ResourceApplicationService,
  SampleDraft,
  Snapshot,
} from "./resourceApplication.js";
import { ActionDialog } from "./ActionDialog.js";
import { AgentAvatar } from "./AgentAvatar.js";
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
import { ResourceResidentCard } from "./ResourceResidentCard.js";
import {
  ResourceResidentEditor,
  ResourceSampleEditor,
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
        場の様子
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
export function ResourceManagement({
  snapshot,
  service,
  busy,
  command,
  settingsSection,
  fileTransferDestination,
  companionUsageWorldId,
  companionRevision,
  page,
  onNavigate,
  guideTarget,
  preparation,
  gardenWorldAdd,
  gardenExpansion,
  snapshotPending,
  snapshotStale,
}: {
  settingsSection?: SettingsSection;
  fileTransferDestination?: FileTransferDestination;
  companionUsageWorldId?: string;
  companionRevision: number;
  guideTarget?: string;
  preparation?: React.ReactNode;
  gardenWorldAdd: React.RefObject<HTMLButtonElement | null>;
  gardenExpansion: WorldTreeExpansion;
  snapshotPending: boolean;
  snapshotStale: boolean;
  page: ManagementPage;
  onNavigate: ResourceNavigation;
  snapshot: Snapshot;
  service: ResourceApplicationService;
  busy: boolean;
  command: ResourceCommand;
}) {
  const residentListHeading = useRef<HTMLHeadingElement>(null);
  const [selection, setSelection] = useState<"world" | "place">(
    guideTarget === "place" ? "place" : "world",
  );
  useLayoutEffect(() => {
    if (guideTarget === "place") setSelection("place");
  }, [guideTarget]);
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
            places: catalog.place ? [catalog.place] : [],
          },
        ]
      : []);
  const gardenExpanded = page === "garden" && gardenExpansion.expanded;
  const visibleGardenWorlds = gardenExpanded ? gardenWorlds : [];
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
  const managedDefinitions =
    snapshot.managedResidents?.map(({ definition }) => definition) ?? [];
  const presentIds = new Set(
    snapshot.memberships
      ?.filter((member) => member.present)
      .map((member) => member.agentId),
  );
  const occupants = snapshot.catalog.agents.filter((agent) =>
    presentIds.has(agent.id),
  );
  const initialGarden = page === "garden" && !world && !guideTarget;
  return (
    <section
      className={
        initialGarden ? "management-hub initial-garden" : "management-hub"
      }
      aria-label={pageNames[page]}
    >
      {!(world && (page === "garden" || page === "residents")) && (
        <h2>{pageNames[page]}</h2>
      )}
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
                サンプルを確認して箱庭を登録できます。登録時に外部送信はありません。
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
                    const current = item.id === world?.id;
                    const expanded = gardenExpansion.isWorldOpen(item.id);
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
                            onClick={() => gardenExpansion.toggleWorld(item.id)}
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
                      <h4>世界の背景</h4>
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
      {page === "residents" && snapshot.managedResidents && (
        <section className="settings-card">
          <div className="section-heading">
            <h2 id="world-residents" ref={residentListHeading} tabIndex={-1}>
              住人
            </h2>
            <ActionDialog
              title="新しい住人を登録"
              guideTarget="new-resident"
              busy={busy}
              disabled={snapshot.lifecycle !== "Stopped" || snapshot.runIntent}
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
          </div>
          <div className="resident-cards">
            {snapshot.managedResidents.map((entry, index) => {
              const definition = entry.definition;
              const displayName = distinctName(managedDefinitions, index);
              const scoped = catalog.agents.find(
                ({ id }) => id === definition.id,
              );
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
                </div>
              );
            })}
          </div>
          {world && (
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
      {page === "residents" && world && !snapshot.managedResidents && (
        <section className="settings-card">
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
            {catalog.agents.map((agent, index) => (
              <ResourceResidentCard
                key={JSON.stringify([agent.id, catalog.place?.id])}
                agent={agent}
                displayName={distinctName(catalog.agents, index)}
                resident={residents.get(agent.id)}
                present={memberships.get(agent.id) === true}
                snapshot={snapshot}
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
          key={JSON.stringify([
            snapshot.catalog.world?.id,
            companionUsageWorldId,
          ])}
          liveWorlds={gardenWorlds}
          retiredWorldIds={snapshot.settings.retiredUsageWorldIds ?? []}
          initialWorldId={companionUsageWorldId ?? snapshot.catalog.world?.id}
          fromCompanion={companionUsageWorldId !== undefined}
          service={service}
        />
      )}
      {page === "usage" && tokens?.admissionBlocked && (
        <p className="notice">
          確定した利用の計上処理を確認するまで、新しい会話を待機します。
        </p>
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
      {!world &&
        ((page === "residents" && !snapshot.managedResidents) ||
          page === "usage") && (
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
  return (
    <>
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
  ...props
}: {
  snapshot: Snapshot;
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
