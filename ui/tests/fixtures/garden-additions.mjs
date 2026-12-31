export function createGardenAdditions(snapshot, empty, calls) {
  const catalog = snapshot.catalog;
  const sameName = "長い世界の名前".repeat(12);
  const worldA = { ...catalog.world, name: sameName };
  const worldB = { id: "world-b", name: sameName, revision: 7 };
  const placeB = { id: "place-b", name: "Bの場", revision: 1 };
  const worldC = { id: "world-c", name: "LongWorld".repeat(11), revision: 2 };
  catalog.world = worldA;
  snapshot.lifecycle = "Stopped";
  snapshot.startPreparation = ["BudgetMissing"];
  snapshot.observationWorlds = [
    { ...worldA, selectedPlaceId: catalog.place.id, places: [catalog.place] },
    { ...worldB, selectedPlaceId: placeB.id, places: [placeB] },
    { ...worldC, selectedPlaceId: null, places: [] },
  ];
  if (empty) {
    Object.assign(catalog, { world: null, place: null, agents: [] });
    snapshot.observationWorlds = [];
  }
  const state = {
    snapshot,
    calls,
    error: null,
    failRead: false,
    release: null,
  };
  window.gardenAdditions = state;
  return {
    async write(command, args) {
      if (state.hold) {
        state.hold = false;
        await new Promise((resolve) => {
          state.release = resolve;
        });
        state.release = null;
      }
      if (state.error) throw state.error;
      const place = { ...args.place, revision: 1 };
      if (command === "create_observation_place") {
        const target = snapshot.observationWorlds.find(
          (world) =>
            world.id === args.worldId && world.revision === args.worldRevision,
        );
        if (!target || place.worldId !== target.id) throw "Conflict";
        target.places.push(place);
      } else {
        const world = { ...args.world, revision: 1 };
        snapshot.observationWorlds.push({
          ...world,
          selectedPlaceId: place.id,
          places: [place],
        });
        if (!catalog.world) Object.assign(catalog, { world, place });
      }
      return state.failRead;
    },
  };
}
