import type {
  Agent,
  Connection,
  Profile,
  Snapshot,
} from "./resourceApplication.js";

export function residentModelLabel(
  profile: Profile,
  profiles: Profile[],
  connections: Connection[],
) {
  const connection = connections.find(
    (item) => item.id === profile.connectionId,
  );
  const sameName =
    connection &&
    connections.some(
      (item) => item.id !== connection.id && item.name === connection.name,
    );
  const destination = sameName
    ? `${connection.name}（${connection.url}）`
    : connection?.name;
  const label = destination
    ? `${destination} · ${profile.modelId}`
    : profile.modelId;
  const duplicates = profiles.filter(
    (item) =>
      item.id !== profile.id &&
      item.connectionId === profile.connectionId &&
      item.modelId === profile.modelId,
  );
  if (!duplicates.length) return label;
  const prefix = profile.id.slice(0, 8);
  const registrationId = duplicates.some(({ id }) => id.startsWith(prefix))
    ? profile.id
    : prefix;
  return `${label}（登録ID ${registrationId}）`;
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

  const assignedProfileId = (applied ?? resident).modelProfileId;
  const defaultProfileId =
    snapshot.settings?.defaultResidentModelProfileId ?? null;
  const profileId = assignedProfileId ?? defaultProfileId;
  const inherited = !assignedProfileId;

  if (!profileId)
    return {
      kind: "unset",
      text: "モデル未設定。既定のモデルも会話に使うモデルも保存されていません。",
    } as const;

  const profile = editingCatalog.profiles.find(({ id }) => id === profileId);
  const connection = editingCatalog.connections.find(
    ({ id }) => id === profile?.connectionId,
  );
  if (!profile || !connection)
    return {
      kind: "missing",
      text: inherited
        ? "既定のモデルの参照先がありません。接続先またはモデルを利用できません。"
        : "参照先なし。保存した接続先またはモデルを利用できません。",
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

  const label = residentModelLabel(
    appliedProfile,
    catalog.profiles,
    catalog.connections,
  );
  return {
    kind: "assigned",
    inherited,
    profileId,
    text: inherited
      ? `既定のモデルを使う：${label}`
      : `個別設定済み：${label}`,
  } as const;
}
