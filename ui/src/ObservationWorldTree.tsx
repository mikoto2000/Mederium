import { WorldPlaceTree } from "./WorldPlaceTree.js";
import type {
  ObservationPlace,
  ObservationWorld,
  Snapshot,
} from "./resourceApplication.js";
import type { WorldTreeExpansion } from "./useWorldTreeExpansion.js";

export function ObservationWorldTree({
  worlds,
  catalog,
  expansion,
  locked,
  onSelect,
}: {
  worlds: ObservationWorld[];
  catalog: Snapshot["catalog"];
  expansion: WorldTreeExpansion;
  locked: boolean;
  onSelect: (world: ObservationWorld, place: ObservationPlace) => void;
}) {
  const icons = new Map(
    catalog.agents.map(({ id, iconDataUrl }) => [id, iconDataUrl]),
  );
  return (
    <WorldPlaceTree
      mode="observation"
      worlds={worlds}
      selected={
        catalog.world && catalog.place
          ? { worldId: catalog.world.id, placeId: catalog.place.id }
          : undefined
      }
      expansion={expansion}
      locked={locked}
      notice={locked ? "観察を停止すると場を切り替えられます。" : undefined}
      onSelectPlace={onSelect}
      getRoster={(world, place) =>
        world.id === catalog.world?.id
          ? place.participants?.map((resident) => ({
              ...resident,
              iconDataUrl: resident.iconDataUrl ?? icons.get(resident.id),
            }))
          : place.participants
      }
    />
  );
}
