export function gardenRecords(snapshot, { worldId, placeId }) {
  const catalog = snapshot.editingCatalog ?? snapshot.catalog;
  const worlds = snapshot.observationWorlds ?? [];
  const treeWorld = worlds.find(({ id }) => id === worldId);
  const world = catalog.world?.id === worldId ? catalog.world : treeWorld;
  if (!world) return null;
  const places = treeWorld?.places ?? (catalog.place ? [catalog.place] : []);
  const place = placeId && places.find(({ id }) => id === placeId);
  if (placeId && !place) return null;
  return { catalog, world, treeWorld, places, place: place || null };
}

export function gardenDetail(snapshot, target) {
  const records = gardenRecords(snapshot, target);
  if (!records) return null;
  const { catalog, world, places, place } = records;
  const storedVigor = snapshot.settings.worldVigor;
  const revision = (place ?? world).revision;
  const targetKey = place ? `place:${place.id}` : `world:${world.id}`;
  const version = snapshot.targets?.find(({ target }) => target === targetKey);
  const detail = {
    world: {
      id: world.id,
      name: world.name,
      revision: world.revision,
      markdown: world.markdown ?? "合成WORLD",
      intervalSeconds: world.intervalSeconds ?? 180,
    },
    place: place && {
      id: place.id,
      name: place.name,
      revision: place.revision,
      markdown: place.markdown ?? "合成PLACE",
      worldId: world.id,
    },
    versions: {
      acceptedRevision: version?.acceptedRevision ?? revision,
      appliedRevision: version?.appliedRevision ?? revision,
    },
    pending: snapshot.pending.some(
      ({ target, status }) => target === targetKey && status === "Accepted",
    ),
    placeCount: places.length,
    vigor:
      storedVigor?.worldId === world.id
        ? storedVigor
        : { worldId: world.id, value: "Moderate", revision: 0 },
    residents: snapshot.managedResidents
      ? snapshot.managedResidents
          .filter(
            (entry) =>
              entry.worldId === world.id &&
              (!place || entry.placeId === place.id),
          )
          .map(({ definition, placeId, present }) => ({
            id: definition.id,
            name: definition.name,
            placeId,
            present,
          }))
      : [
          ...(world.id === catalog.world?.id
            ? catalog.agents.map(({ id, name }) => ({
                id,
                name,
                placeId: catalog.place?.id ?? null,
                present: snapshot.memberships.some(
                  (member) => member.agentId === id && member.present,
                ),
              }))
            : []),
          ...places
            .filter(
              ({ id }) =>
                world.id !== catalog.world?.id || id !== catalog.place?.id,
            )
            .flatMap(({ id: placeId, participants }) =>
              (participants ?? []).map(({ id, name }) => ({
                id,
                name,
                placeId,
                present: true,
              })),
            ),
        ].filter((resident) => !place || resident.placeId === place.id),
  };
  const worldVersion = snapshot.targets?.find(
    ({ target }) => target === `world:${world.id}`,
  );
  return structuredClone({
    ...detail,
    deletion: {
      world: {
        id: world.id,
        name: world.name,
        versions: {
          acceptedRevision: worldVersion?.acceptedRevision ?? world.revision,
          appliedRevision: worldVersion?.appliedRevision ?? world.revision,
        },
      },
      place: place && {
        id: place.id,
        name: place.name,
        versions: detail.versions,
      },
      places: place ? [] : places.map(({ id, revision }) => [id, revision]),
      residents: detail.residents.map(({ id, placeId, present }) => [
        id,
        snapshot.managedResidents?.find(
          ({ definition }) => definition.id === id,
        )?.definition.revision ??
          catalog.agents.find((agent) => agent.id === id)?.revision ??
          1,
        placeId,
        present,
      ]),
    },
  });
}

export function createGardenManagement(snapshot, calls, withMembership) {
  const options = snapshot.observationWorlds;
  const first = options[0];
  first.places.push({
    id: "other-a",
    name: first.places[0].name,
    revision: 3,
    participants: [{ id: "resident-a2", name: "別の場の住人" }],
  });
  const [second] = options[1].places;
  second.participants = [{ id: "resident-b", name: "別の世界の住人" }];
  if (withMembership) {
    const selection = [
      {
        id: "resident-a2",
        name: "別の場の住人",
        worldId: first.id,
        placeId: "other-a",
        present: true,
      },
      {
        id: "resident-b",
        name: "別の世界の住人",
        worldId: options[1].id,
        placeId: second.id,
        present: true,
      },
      {
        id: "unplaced-b",
        name: "場未配置の住人B",
        worldId: options[1].id,
        placeId: null,
        present: false,
      },
      {
        id: "unassigned",
        name: "世界未所属の住人",
        worldId: null,
        placeId: null,
        present: false,
      },
    ];
    snapshot.managedResidents = selection.map(
      ({ id, name, worldId, placeId, present }) => ({
        definition: {
          id,
          name,
          worldId,
          revision: 1,
          markdown: null,
          modelProfileId: null,
        },
        worldId,
        placeId,
        present,
        assessmentState: "Pending",
      }),
    );
  }
  const observations = () => [
    snapshot.catalog.world?.id ?? null,
    snapshot.catalog.place?.id ?? null,
  ];
  const state = {
    calls,
    observations,
    snapshot,
    readGates: new Map(),
    holdRead(worldId) {
      let release;
      const promise = new Promise((resolve) => {
        release = resolve;
      });
      this.readGates.set(worldId, promise);
      this.release = release;
    },
  };
  window.gardenManagement = state;

  return {
    async detail(target) {
      if (state.failDeletionRead) throw "Storage";
      const result = gardenDetail(snapshot, target);
      await state.readGates.get(target.worldId);
      return result;
    },
    async write(command, args) {
      if (args.operationContext.epoch !== snapshot.operationContext.epoch)
        throw "GateClosed";
      if (command === "edit_garden_definition") {
        const records = gardenRecords(snapshot, args.target);
        if (!records) throw "Conflict";
        const record = records.place ?? records.world;
        if (record.revision !== args.versions.appliedRevision) throw "Conflict";
        const { kind, ...fields } = args.edit;
        const update = () => {
          Object.assign(record, fields, { revision: record.revision + 1 });
        };
        if (snapshot.busy) {
          const key = records.place
            ? `place:${record.id}`
            : `world:${record.id}`;
          snapshot.pending.push({
            id: args.commandId,
            target: key,
            status: "Accepted",
          });
          const previous = state.finish;
          state.finish = () => {
            previous?.();
            update();
            snapshot.pending = [];
          };
        } else update();
      }
      if (command === "correct_garden_world") {
        const record = gardenRecords(snapshot, {
          worldId: args.worldId,
        })?.world;
        if (!record || record.revision !== args.versions.appliedRevision)
          throw "Conflict";
        if (snapshot.lifecycle !== "Stopped" || snapshot.busy)
          throw "GateClosed";
        Object.assign(record, {
          markdown: args.markdown,
          revision: record.revision + 1,
        });
      }
      if (command === "save_garden_vigor") {
        const current = gardenDetail(snapshot, {
          worldId: args.worldId,
        })?.vigor;
        if (!current || current.revision !== args.revision) throw "Conflict";
        if (snapshot.busy) throw "GateClosed";
        snapshot.settings.worldVigor = {
          worldId: args.worldId,
          value: args.value,
          revision: current.revision + 1,
        };
      }
      if (command === "select_observation_scope") {
        const records = gardenRecords(snapshot, args.destination);
        if (
          !records?.place ||
          records.world.revision !== args.destination.worldRevision ||
          records.place.revision !== args.destination.placeRevision
        )
          throw "Conflict";
        if (snapshot.lifecycle !== "Stopped" || snapshot.busy)
          throw "GateClosed";
        snapshot.catalog = {
          ...snapshot.catalog,
          world: records.world,
          place: records.place,
        };
        snapshot.editingCatalog = snapshot.catalog;
      }
      if (command === "delete_garden_target") {
        if (state.holdDeletion) {
          await new Promise((resolve) => {
            state.releaseDeletion = resolve;
          });
          state.releaseDeletion = undefined;
        }
        if (state.deletionError) throw state.deletionError;
        if (
          snapshot.lifecycle !== "Stopped" ||
          snapshot.runIntent ||
          snapshot.busy
        )
          throw "GateClosed";
        const { world, place } = args.target;
        const target = { worldId: world.id, placeId: place?.id };
        if (
          JSON.stringify(gardenDetail(snapshot, target)?.deletion) !==
          JSON.stringify(args.target)
        )
          throw "Conflict";
        const entry = options.find(({ id }) => id === world.id);
        if (place) {
          entry.places = entry.places.filter(({ id }) => id !== place.id);
          if (entry.selectedPlaceId === place.id) entry.selectedPlaceId = null;
        } else {
          options.splice(options.indexOf(entry), 1);
          const retired = snapshot.settings.retiredUsageWorldIds ?? [];
          snapshot.settings.retiredUsageWorldIds = [...retired, world.id];
        }
        for (const resident of snapshot.managedResidents ?? []) {
          if (
            resident.worldId !== world.id ||
            (place && resident.placeId !== place.id)
          )
            continue;
          if (!place) {
            resident.worldId = null;
            resident.definition.worldId = null;
          }
          resident.present = false;
          resident.placeId = null;
          resident.definition.revision++;
        }
        if (
          snapshot.catalog.world?.id === world.id &&
          (!place || snapshot.catalog.place?.id === place.id)
        ) {
          snapshot.catalog = {
            ...snapshot.catalog,
            world: place ? snapshot.catalog.world : null,
            place: null,
            agents: [],
          };
          snapshot.editingCatalog = snapshot.catalog;
          snapshot.timeline = [];
          snapshot.residents = [];
          snapshot.memberships = [];
          snapshot.editingMemberships = [];
        }
        snapshot.operationContext.epoch = String(
          Number(snapshot.operationContext.epoch) + 1,
        );
        if (state.loseDeletionResponse) {
          state.failDeletionRead = state.loseDeletionRead;
          throw "Storage";
        }
      }
      return state.failSnapshot;
    },
  };
}
