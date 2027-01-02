export function residentMembershipFixture(snapshot, world, place) {
  const key = "fixture-resident-membership";
  const managed = JSON.parse(localStorage.getItem(key) ?? "[]");
  const calls = [];
  const params = new URLSearchParams(location.search);
  const withWorld = params.has("withWorld");
  const withTree = params.has("withTree");
  const second = {
    ...place,
    id: "second-place",
    revision: 3,
    participants: [],
  };
  const otherWorld = {
    ...world,
    id: "other-world",
    revision: 4,
    places: [
      {
        ...place,
        id: "other-place",
        worldId: "other-world",
        revision: 5,
        participants: [],
      },
    ],
  };
  Object.assign(snapshot, {
    lifecycle: "Stopped",
    worldSetAvailable: !withWorld,
    managedResidents: managed,
    timeline: [],
    observationWorlds: withWorld
      ? [
          {
            ...world,
            selectedPlaceId: place.id,
            places: [{ ...place, participants: [] }],
          },
        ]
      : [],
  });
  if (withTree) {
    snapshot.observationWorlds[0].places.push(second);
    snapshot.observationWorlds.push(otherWorld);
    snapshot.observationPreparation = "Ready";
  }
  const sync = () => {
    const scoped = managed.filter((entry) => entry.worldId === world.id);
    Object.assign(snapshot.catalog, {
      world: withWorld ? world : null,
      place: withWorld ? place : null,
      agents: scoped.map(({ definition }) => definition),
    });
    snapshot.residents = scoped.map(({ definition, placeId }) => ({
      id: definition.id,
      placeId,
      assessmentState: "Pending",
      gauge: { ratio: null, label: "未評価" },
    }));
    snapshot.memberships = scoped.map(
      ({ definition, present, membershipRevision }) => ({
        agentId: definition.id,
        present,
        revision: membershipRevision ?? 1,
      }),
    );
    snapshot.editingMemberships = snapshot.memberships;
    if (withTree) {
      for (const branch of snapshot.observationWorlds ?? []) {
        for (const listedPlace of branch.places) {
          listedPlace.participants = managed
            .filter(
              (entry) =>
                entry.worldId === branch.id &&
                entry.placeId === listedPlace.id &&
                entry.present,
            )
            .map(({ definition }) => ({
              id: definition.id,
              name: definition.name,
            }));
        }
      }
    }
    localStorage.setItem(key, JSON.stringify(managed));
  };
  sync();
  const append = (definition) => {
    managed.push({
      definition: { ...definition, worldId: null, revision: 1 },
      worldId: null,
      placeId: null,
      present: false,
      assessmentState: "Pending",
    });
    sync();
  };
  const state = {
    calls,
    snapshot,
    holdChange() {
      this.pending = new Promise((resolve) => {
        this.release = resolve;
      });
    },
  };
  window.residentMembershipFixture = state;
  return async (command, args) => {
    calls.push({ command, args });
    switch (command) {
      case "save_managed_resident": {
        const { definition } = args;
        if (definition.revision === 0) {
          append(definition);
          break;
        }
        const target = managed.find(
          (entry) => entry.definition.id === definition.id,
        );
        if (target?.definition.revision !== definition.revision)
          throw "Conflict";
        target.definition = {
          ...target.definition,
          ...definition,
          revision: definition.revision + 1,
        };
        sync();
        break;
      }
      case "change_resident_membership": {
        if (state.pending) {
          await state.pending;
          state.pending = undefined;
        }
        if (snapshot.lifecycle !== "Stopped" || snapshot.runIntent)
          throw "GateClosed";
        if (
          args.operationContext.sessionId !==
            snapshot.operationContext.sessionId ||
          args.operationContext.epoch !== snapshot.operationContext.epoch
        )
          throw "Conflict";
        const target = managed.find(
          ({ definition }) => definition.id === args.id,
        );
        if (target?.definition.revision !== args.revision) throw "Conflict";
        const change = args.change;
        if (change.kind === "Place") {
          const destination = change.destination;
          const world = snapshot.observationWorlds.find(
            ({ id }) => id === destination.worldId,
          );
          const place = world?.places.find(
            ({ id }) => id === destination.placeId,
          );
          if (
            world?.revision !== destination.worldRevision ||
            place?.revision !== destination.placeRevision
          )
            throw "Conflict";
        } else if (
          change.kind === "World" &&
          !snapshot.observationWorlds.some(
            ({ id, revision }) =>
              id === change.worldId && revision === change.worldRevision,
          )
        ) {
          throw "Conflict";
        }
        if (change.kind === "Place") {
          target.worldId = change.destination.worldId;
          target.definition.worldId = target.worldId;
        } else if (change.kind === "World" || change.kind === "Unassign") {
          target.worldId = change.worldId ?? null;
          target.definition.worldId = target.worldId;
        }
        target.placeId = change.destination?.placeId ?? null;
        // Placement is the participation intent: a placed resident is present.
        target.present = change.kind === "Place";
        target.definition.revision++;
        if (state.failReadAfterChange) {
          state.failReadAfterChange = false;
          state.failRead = true;
        }
        sync();
        break;
      }
      case "delete_resident": {
        const index = managed.findIndex(
          ({ definition }) => definition.id === args.target.id,
        );
        const target = managed[index];
        if (
          !target ||
          target.definition.revision !== args.target.revision ||
          target.worldId !== args.target.worldId ||
          target.placeId !== args.target.placeId ||
          target.present !== args.target.present ||
          (target.membershipRevision ?? null) !==
            args.target.membershipRevision ||
          args.operationContext.sessionId !==
            snapshot.operationContext.sessionId ||
          args.operationContext.epoch !== snapshot.operationContext.epoch
        )
          throw "Conflict";
        if (
          target.present ||
          snapshot.lifecycle !== "Stopped" ||
          snapshot.runIntent
        )
          throw "GateClosed";
        managed.splice(index, 1);
        snapshot.operationContext = {
          ...snapshot.operationContext,
          epoch: (BigInt(snapshot.operationContext.epoch) + 1n).toString(),
        };
        sync();
        break;
      }
      case "preview_world_set_import":
        return {
          id: "fixture-preview",
          version: 3,
          sample: false,
          items: [
            {
              key: "resident-1",
              kind: "resident",
              name: "ファイルの住人",
              parent: null,
              hasMemory: false,
            },
          ],
        };
      case "review_world_set_import":
        if (
          args.previewId !== "fixture-preview" ||
          args.additionalCopy ||
          args.selection.definitions.join() !== "resident-1" ||
          args.selection.memory.length
        )
          throw "Conflict";
        return {
          id: "fixture-review",
          items: [{ key: "resident-1", kind: "resident" }],
          memoryKeys: [],
          existing: null,
        };
      case "accept_world_set":
        if (args.previewId !== "fixture-review") throw "Conflict";
        append({
          id: "fixture-file-resident",
          name: "ファイルの住人",
          markdown: "合成の定義",
        });
        return {
          items: [
            {
              key: "resident-1",
              kind: "resident",
              id: "fixture-file-resident",
              name: "ファイルの住人",
              worldId: null,
              deleted: false,
            },
          ],
        };
      case "cancel_world_set_preview":
        break;
      default:
        throw new Error("Unexpected resident membership command: " + command);
    }
  };
}
