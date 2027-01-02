import type {
  ObservationParticipant,
  ObservationPlace,
  ObservationWorld,
  Snapshot,
} from "./resourceApplication.js";

type PlacedResident = ObservationParticipant & { status: string };

const staminaStatus: ReadonlyMap<string, string> = new Map([
  ["Pending", "持続力未評価"],
  ["Evaluating", "持続力評価中"],
  ["Assessed", "持続力評価済み"],
]);

export function managedPlaceRoster(snapshot: Snapshot, stale: boolean) {
  const residents = stale ? undefined : snapshot.managedResidents;
  const byPlace = new Map<string, PlacedResident[]>();
  for (const resident of residents ?? []) {
    if (resident.worldId === null || resident.placeId === null) continue;
    const key = JSON.stringify([resident.worldId, resident.placeId]);
    const list = byPlace.get(key) ?? [];
    const stamina = staminaStatus.get(resident.assessmentState);
    list.push({
      id: resident.definition.id,
      name: resident.definition.name,
      iconDataUrl: resident.definition.iconDataUrl,
      status: [
        resident.present ? "在席" : "配置済み・未参加",
        stamina,
        "準備状況不明",
      ]
        .filter(Boolean)
        .join(" ／ "),
    });
    byPlace.set(key, list);
  }
  const empty: PlacedResident[] = [];
  return (world: ObservationWorld, place: ObservationPlace) =>
    residents
      ? (byPlace.get(JSON.stringify([world.id, place.id])) ?? empty)
      : undefined;
}
