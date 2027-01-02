import type {
  Agent,
  Connection,
  Profile,
  Snapshot,
} from "./resourceApplication.js";

export function residentModelLabel(
  profile: Profile,
  connections: Connection[],
) {
  const connection = connections.find(
    (item) => item.id === profile.connectionId,
  );
  if (!connection) return profile.modelId;
  const sameName = connections.some(
    (item) => item.id !== connection.id && item.name === connection.name,
  );
  const destination = sameName
    ? `${connection.name}（${connection.url}）`
    : connection.name;
  return `${destination} · ${profile.modelId}`;
}

// Read-only presentation of the resident's assignment and its registered target.
export function residentModelStatus(
  snapshot: Snapshot,
  resident: Pick<Agent, "id" | "modelProfileId"> & { worldId: string | null },
  snapshotStale: boolean,
) {
  if (snapshotStale)
    return {
      kind: "unreadable",
      text: "最新の状態を取得できません。",
    } as const;

  const { catalog, editingCatalog } = snapshot;
  const matchesResident = ({ id, worldId }: Agent) =>
    id === resident.id && worldId === resident.worldId;
  const applied = catalog.agents.find(matchesResident);
  const editing = editingCatalog.agents.find(matchesResident);
  const pending = { kind: "pending", text: "設定の反映待ちです。" } as const;
  if (
    applied?.revision !== editing?.revision ||
    applied?.modelProfileId !== editing?.modelProfileId
  ) {
    return pending;
  }

  const profileId = (applied ?? resident).modelProfileId;
  if (!profileId)
    return {
      kind: "unset",
      text: "モデル未設定。会話に使うモデルが保存されていません。",
    } as const;

  const profile = editingCatalog.profiles.find(({ id }) => id === profileId);
  const connection = editingCatalog.connections.find(
    ({ id }) => id === profile?.connectionId,
  );
  if (!profile || !connection)
    return {
      kind: "missing",
      text: "参照先なし。保存した接続先またはモデルを利用できません。",
    } as const;

  const appliedProfile = catalog.profiles.find(({ id }) => id === profile.id);
  const appliedConnection = catalog.connections.find(
    ({ id }) => id === connection.id,
  );
  if (
    appliedProfile?.revision !== profile.revision ||
    appliedProfile?.connectionId !== profile.connectionId ||
    appliedConnection?.revision !== connection.revision
  ) {
    return pending;
  }

  return {
    kind: "assigned",
    text: `個別設定済み：${residentModelLabel(profile, editingCatalog.connections)}`,
  } as const;
}
