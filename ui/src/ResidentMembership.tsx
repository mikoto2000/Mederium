import { useRef, useState } from "react";
import { ActionDialog } from "./ActionDialog.js";
import type { managedPlaceRoster } from "./managedPlaceRoster.js";
import type { ResourceCommand } from "./ResourceManagement.js";
import type {
  GardenTarget,
  ManagedResident,
  MembershipChange,
  ObservationWorld,
  ResourceApplicationService,
  Snapshot,
} from "./resourceApplication.js";
import type { WorldTreeExpansion } from "./useWorldTreeExpansion.js";
import { WorldPlaceTree } from "./WorldPlaceTree.js";
import { distinctName } from "./WorldSetFiles.js";

type Choice = {
  target: GardenTarget | null;
  label: string;
  change?: MembershipChange;
};

const unaffiliated = "世界未所属 ／ 場未配置";

function destinationCurrent(
  change: MembershipChange | undefined,
  worlds: readonly ObservationWorld[],
) {
  if (change?.kind === "World")
    return worlds.some(
      ({ id, revision }) =>
        id === change.worldId && revision === change.worldRevision,
    );
  if (change?.kind === "Place") {
    const { destination } = change;
    const world = worlds.find(({ id }) => id === destination.worldId);
    return (
      world?.revision === destination.worldRevision &&
      world.places.some(
        ({ id, revision }) =>
          id === destination.placeId && revision === destination.placeRevision,
      )
    );
  }
  return true;
}

export function ResidentMembership({
  resident,
  displayName,
  snapshot,
  snapshotStale,
  expansion,
  onOpened,
  getRoster,
  service,
  busy,
  command,
}: {
  resident: ManagedResident;
  displayName: string;
  snapshot: Snapshot;
  snapshotStale: boolean;
  expansion: WorldTreeExpansion;
  onOpened: (worldId: string | null) => void;
  getRoster: ReturnType<typeof managedPlaceRoster>;
  service: ResourceApplicationService;
  busy: boolean;
  command: ResourceCommand;
}) {
  const worlds = snapshot.observationWorlds ?? [];
  const worldIndex = worlds.findIndex(({ id }) => id === resident.worldId);
  const world = worlds[worldIndex];
  const placeIndex =
    world?.places.findIndex(({ id }) => id === resident.placeId) ?? -1;
  const currentLocation = [
    world
      ? distinctName(worlds, worldIndex)
      : resident.worldId == null
        ? "世界未所属"
        : "所属先を確認できません",
    placeIndex >= 0
      ? distinctName(world.places, placeIndex)
      : resident.placeId == null
        ? "場未配置"
        : "配置先を確認できません",
  ].join(" ／ ");
  const [choice, setChoice] = useState<Choice>();
  const [original, setOriginal] = useState<{
    resident: ManagedResident;
    context: Snapshot["operationContext"];
  }>();
  const operation = useRef<string | undefined>(undefined);
  const stopped =
    snapshot.lifecycle === "Stopped" && !snapshot.runIntent && !snapshot.busy;
  const current =
    original?.resident.definition.revision === resident.definition.revision &&
    original.resident.worldId === resident.worldId &&
    original.resident.placeId === resident.placeId &&
    original.resident.present === resident.present &&
    original.resident.membershipRevision === resident.membershipRevision &&
    original.context.sessionId === snapshot.operationContext.sessionId &&
    original.context.epoch === snapshot.operationContext.epoch;
  const destinationAvailable =
    destinationCurrent(choice?.change, worlds) &&
    (choice?.change?.kind !== "Unplace" || !!world);
  const selectLocked =
    !current ||
    !stopped ||
    busy ||
    snapshotStale ||
    !snapshot.observationWorlds;
  const canConfirm = !selectLocked && destinationAvailable && !!choice?.change;
  const selection = choice
    ? (choice.target ?? undefined)
    : resident.worldId == null
      ? undefined
      : { worldId: resident.worldId, placeId: resident.placeId ?? undefined };

  function choose(next?: Choice) {
    operation.current = undefined;
    setChoice(next);
  }

  return (
    <div>
      <p>
        {currentLocation}
        {" ／ "}
        {resident.present
          ? "在席"
          : resident.placeId != null
            ? "招待待ち"
            : "未参加"}
      </p>
      {(original || worlds.length > 0) && (
        <ActionDialog
          title={`${displayName}の所属・配置`}
          buttonLabel="所属・配置を変更"
          guideTarget={`placement:${resident.definition.id}`}
          disabled={!stopped || snapshotStale || !worlds.length}
          busy={busy}
          onOpened={() => {
            choose();
            setOriginal({ resident, context: snapshot.operationContext });
            onOpened(resident.worldId);
          }}
          onClosed={() => setOriginal(undefined)}
        >
          {original && (
            <form
              onSubmit={(event) => {
                event.preventDefault();
                if (!canConfirm || !choice?.change) return;
                const change = choice.change;
                const id = (operation.current ??= crypto.randomUUID());
                const source =
                  (event.nativeEvent as SubmitEvent).submitter ??
                  event.currentTarget;
                void command(
                  () =>
                    service.changeResidentMembership(
                      id,
                      original.resident.definition.id,
                      original.resident.definition.revision,
                      change,
                      original.context,
                    ),
                  "住人の所属・配置を変更しました。",
                  undefined,
                  true,
                  { source },
                );
              }}
            >
              <p>現在の所属・配置　{currentLocation}</p>
              <WorldPlaceTree
                mode="membership"
                worlds={snapshot.observationWorlds}
                selected={selection}
                expansion={expansion}
                getRoster={getRoster}
                locked={selectLocked}
                onSelectWorld={(destination, name) => {
                  const change: MembershipChange | undefined =
                    destination.id !== resident.worldId
                      ? {
                          kind: "World",
                          worldId: destination.id,
                          worldRevision: destination.revision,
                        }
                      : resident.placeId != null
                        ? { kind: "Unplace" }
                        : undefined;
                  choose(
                    change && {
                      target: { worldId: destination.id },
                      label: `${name} ／ 場未配置`,
                      change,
                    },
                  );
                }}
                onSelectPlace={(destination, place, worldName, placeName) => {
                  if (
                    place.id === resident.placeId &&
                    destination.id === resident.worldId
                  ) {
                    choose();
                    return;
                  }
                  const target = { worldId: destination.id, placeId: place.id };
                  choose({
                    target,
                    label: `${worldName} ／ ${placeName}`,
                    change:
                      destination.id === resident.worldId
                        ? {
                            kind: "Place",
                            destination: {
                              ...target,
                              worldRevision: destination.revision,
                              placeRevision: place.revision,
                            },
                          }
                        : undefined,
                  });
                }}
              />
              {world && (
                <button
                  type="button"
                  disabled={selectLocked}
                  aria-pressed={choice?.change?.kind === "Unassign"}
                  onClick={() =>
                    choose({
                      target: null,
                      label: unaffiliated,
                      change: { kind: "Unassign" },
                    })
                  }
                >
                  世界との所属を解除する
                </button>
              )}
              <p aria-live="polite">
                {choice
                  ? `変更候補　${choice.label}`
                  : "変更先を選んでください。"}
              </p>
              {choice && !choice.change && (
                <p>
                  先にこの場の世界を選び、所属を確定してから場を選び直してください。
                </p>
              )}
              {choice?.change && resident.present && (
                <p>変更を確定すると、現在の場から退出します。</p>
              )}
              {choice?.change?.kind === "World" && (
                <p>所属変更後に、場を選んで配置できます。</p>
              )}
              {choice?.change?.kind === "Place" && (
                <p>在席にするには、配置後に場へ招いてください。</p>
              )}
              {!stopped && (
                <p role="status">観察を停止すると所属・配置を変更できます。</p>
              )}
              {snapshotStale && (
                <p role="status">最新の所属・配置を確認できません。</p>
              )}
              {(!current || !destinationAvailable) && (
                <p role="status">
                  表示が更新されました。閉じて開き直してください。
                </p>
              )}
              <button disabled={!canConfirm}>変更を確定</button>
            </form>
          )}
        </ActionDialog>
      )}
    </div>
  );
}
