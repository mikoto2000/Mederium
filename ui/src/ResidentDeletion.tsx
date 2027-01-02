import { useRef, useState } from "react";
import { ActionDialog } from "./ActionDialog.js";
import { distinctName } from "./WorldSetFiles.js";
import type { ResourceCommand } from "./ResourceManagement.js";
import type {
  ManagedResident,
  ResidentDeletionTarget,
  ResourceApplicationService,
  Snapshot,
} from "./resourceApplication.js";

export function ResidentDeletion({
  resident,
  displayName,
  snapshot,
  service,
  busy,
  command,
  onDeleted,
}: {
  resident: ManagedResident;
  displayName: string;
  snapshot: Snapshot;
  service: ResourceApplicationService;
  busy: boolean;
  command: ResourceCommand;
  onDeleted: () => void;
}) {
  const [confirmation, setConfirmation] = useState<{
    target: ResidentDeletionTarget;
    context: Snapshot["operationContext"];
    name: string;
    location: string;
  }>();
  const operation = useRef<string | undefined>(undefined);
  const target: ResidentDeletionTarget = {
    id: resident.definition.id,
    revision: resident.definition.revision,
    worldId: resident.worldId,
    placeId: resident.placeId,
    present: resident.present,
    membershipRevision: resident.membershipRevision ?? null,
  };
  const worlds = snapshot.observationWorlds ?? [];
  const worldIndex = worlds.findIndex(({ id }) => id === target.worldId);
  const places = worlds[worldIndex]?.places ?? [];
  const placeIndex = places.findIndex(({ id }) => id === target.placeId);
  const worldName =
    worldIndex >= 0 ? distinctName(worlds, worldIndex) : "世界未所属";
  const placeName =
    placeIndex >= 0 ? distinctName(places, placeIndex) : "場未配置";
  const location = `${worldName} ／ ${placeName}`;
  const scopeReady =
    (target.worldId === null || worldIndex >= 0) &&
    (target.placeId === null || placeIndex >= 0);
  const stopped =
    snapshot.lifecycle === "Stopped" && !snapshot.runIntent && !snapshot.busy;
  const current =
    confirmation?.target.id === target.id &&
    confirmation.target.revision === target.revision &&
    confirmation.target.worldId === target.worldId &&
    confirmation.target.placeId === target.placeId &&
    confirmation.target.present === target.present &&
    confirmation.target.membershipRevision === target.membershipRevision &&
    confirmation.name === displayName &&
    confirmation.location === location &&
    confirmation.context.sessionId === snapshot.operationContext.sessionId &&
    confirmation.context.epoch === snapshot.operationContext.epoch;

  return (
    <ActionDialog
      title={`${confirmation?.name ?? displayName}の削除`}
      buttonLabel="削除"
      busy={busy}
      onOpened={() => {
        operation.current = undefined;
        setConfirmation({
          target,
          context: snapshot.operationContext,
          name: displayName,
          location,
        });
      }}
      onClosed={() => setConfirmation(undefined)}
    >
      {confirmation && (
        <>
          <p>{confirmation.location}</p>
          <p>住人ID {confirmation.target.id}</p>
          <p>
            このアプリでは元に戻せません。本人の設定・アイコン・記憶・経験・現在の状態と評価を、このアプリの保存データから削除します。
          </p>
          <p>
            公開済みの記録と当時の名前、他の住人の記憶、確定した利用実績は残ります。端末のバックアップや書き出し済みのファイル、外部に送信済みのコピーにもデータが残る場合があります。
          </p>
          <p>
            旧元気口座の再精算が必要な利用実績は、削除後に訂正できません。世界口座だけで精算する利用実績は、従来の条件で訂正できます。
          </p>
          {!current || !scopeReady ? (
            <p role="alert">
              住人や観察の状態を確認し直してから、削除画面を開き直してください。
            </p>
          ) : target.present ? (
            <p>
              この住人は場に配置されています。先に所属・配置から場未配置へ変更してください。
            </p>
          ) : !stopped ? (
            <p>観察を停止してから削除してください。</p>
          ) : null}
          <form method="dialog" className="resident-deletion-actions">
            <button type="submit" disabled={busy}>
              取り消す
            </button>
            <button
              type="button"
              disabled={
                busy || !stopped || !current || !scopeReady || target.present
              }
              onClick={() => {
                const id = (operation.current ??= crypto.randomUUID());
                void command(
                  () =>
                    service.deleteResident(
                      id,
                      confirmation.target,
                      confirmation.context,
                    ),
                  `${confirmation.name}を削除しました。`,
                  "住人の削除を確定できませんでした。",
                  false,
                ).then((deleted) => {
                  if (deleted) onDeleted();
                });
              }}
            >
              この住人を削除
            </button>
          </form>
        </>
      )}
    </ActionDialog>
  );
}
