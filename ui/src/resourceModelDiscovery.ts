import { createContext } from "react";
import type {
  Connection,
  DiscoveredModel,
  Snapshot,
} from "./resourceApplication.js";

export type DiscoveryResults = ReadonlyMap<string, DiscoveryResult>;
export type DiscoveryResult =
  | { key: string; models: DiscoveredModel[] }
  | { key: string; error: string; needsApproval: boolean };

export const ModelDiscoveryContext = createContext<{
  results: DiscoveryResults;
  stale: boolean;
  fetchModels: (
    connection: Connection,
    failure: (error: unknown) => string,
  ) => void;
  isEditingCurrent: (connection: Connection) => boolean;
  isCurrent: (connection: Connection, candidateScope?: string) => boolean;
}>({
  results: new Map(),
  stale: true,
  fetchModels: () => {},
  isEditingCurrent: () => false,
  isCurrent: () => false,
});

export function discoveryScope(snapshot: Snapshot, connection: Connection) {
  const applied = snapshot.catalog.connections.some(
    (item) =>
      item.id === connection.id &&
      item.revision === connection.revision &&
      item.url === connection.url &&
      item.authMode === connection.authMode,
  );
  const projection = applied
    ? snapshot.connectionDiscovery?.find(
        (item) =>
          item.connectionId === connection.id &&
          item.connectionRevision === connection.revision,
      )
    : undefined;
  const credential = snapshot.credentialStates.find(
    (item) => item.connectionId === connection.id,
  )?.metadata;
  const credentialReady =
    connection.authMode === "none" ||
    (credential?.state === "Stored" &&
      credential.connectionRevision === connection.revision);
  const routeKey =
    projection?.approvalRevision == null
      ? undefined
      : JSON.stringify([
          snapshot.operationContext.sessionId,
          connection.revision,
          projection.approvalRevision,
        ]);
  const key =
    routeKey && credentialReady
      ? JSON.stringify([
          routeKey,
          connection.authMode === "bearer" ? credential?.revision : null,
        ])
      : undefined;
  return { applied, projection, credential, credentialReady, routeKey, key };
}

export function relevantDiscovery(
  scope: ReturnType<typeof discoveryScope>,
  result: DiscoveryResult | undefined,
) {
  const key =
    result && "error" in result && result.needsApproval
      ? scope.routeKey
      : scope.key;
  return result?.key === key ? result : undefined;
}

export function discoveryState(
  snapshot: Snapshot,
  connection: Connection,
  results: DiscoveryResults,
) {
  const scope = discoveryScope(snapshot, connection);
  const result = relevantDiscovery(scope, results.get(connection.id));
  const needsApproval = Boolean(
    scope.projection &&
    (!scope.routeKey || (result && "error" in result && result.needsApproval)),
  );
  const needsCredential = Boolean(
    scope.projection && !needsApproval && !scope.credentialReady,
  );
  const reason = !scope.applied
    ? "接続先の変更が反映されるまでお待ちください。"
    : !scope.projection
      ? "現在の接続設定と送信先承認の状態を確認できません。"
      : !snapshot.realInferenceEnabled
        ? "外部通信を利用できません。モデルIDは手入力できます。"
        : snapshot.runIntent ||
            !["Stopped", "Paused"].includes(snapshot.lifecycle)
          ? "会話を停止または一時停止してから取得してください。"
          : snapshot.busy
            ? "別の処理が完了してから取得してください。"
            : undefined;
  return {
    ...scope,
    result,
    reason,
    needsApproval,
    needsCredential,
    canFetch: !reason && !needsApproval && !needsCredential && !!scope.key,
  };
}
