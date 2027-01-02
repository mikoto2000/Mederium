import { useEffect, useId, useRef, useState } from "react";
import { ActionDialog } from "./ActionDialog.js";
import { AgentAvatar } from "./AgentAvatar.js";
import {
  DefinitionCorrection,
  ResourceVigorSettings,
  ResourceWorldEditor,
} from "./ResourceEditors.js";
import { distinctName } from "./WorldSetFiles.js";
import type { ResourceCommand } from "./ResourceManagement.js";
import type {
  GardenDeletionGuard,
  GardenDetail,
  GardenTarget,
  ObservationDestination,
  ObservationWorld,
  Place,
  ResourceApplicationService,
  Snapshot,
} from "./resourceApplication.js";

export function useGardenDetail(
  target: GardenTarget | undefined,
  snapshot: Snapshot,
  service: ResourceApplicationService,
) {
  const worldId = target?.worldId;
  const placeId = target?.placeId;
  const key = JSON.stringify([worldId, placeId]);
  const [result, setResult] = useState<{
    key: string;
    snapshot: Snapshot;
    detail?: GardenDetail | null;
    error?: boolean;
  }>();
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    if (!worldId) return;
    let current = true;
    void service.gardenDetail({ worldId, placeId }).then(
      (detail) => {
        if (!current) return;
        const matches =
          detail === null ||
          (detail.world.id === worldId &&
            detail.vigor.worldId === worldId &&
            detail.deletion?.world.id === worldId &&
            detail.deletion.world.name === detail.world.name &&
            detail.deletion.world.versions.appliedRevision ===
              detail.world.revision &&
            (placeId
              ? detail.place?.id === placeId &&
                detail.place.worldId === worldId &&
                detail.deletion.place?.id === placeId &&
                detail.deletion.place.name === detail.place.name &&
                detail.deletion.place.versions.appliedRevision ===
                  detail.place.revision
              : detail.place === null && detail.deletion.place === null));
        setResult(
          matches ? { key, snapshot, detail } : { key, snapshot, error: true },
        );
      },
      () => {
        if (current) setResult({ key, snapshot, error: true });
      },
    );
    return () => {
      current = false;
    };
  }, [worldId, placeId, key, snapshot, service, attempt]);
  return {
    detail: result?.key === key ? result.detail : undefined,
    fresh: result?.key === key && result.snapshot === snapshot,
    error: result?.key === key && result.error,
    retry: () => setAttempt((previous) => previous + 1),
  };
}

export function ResourcePlaceEditor({
  value,
  worldId,
  busy,
  save,
}: {
  value: Place | null;
  worldId: string;
  busy: boolean;
  save: (value: Place) => Promise<boolean>;
}) {
  const [id] = useState(() => value?.id ?? crypto.randomUUID());
  const submitting = useRef(false);
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        if (busy || submitting.current) return;
        submitting.current = true;
        const form = new FormData(event.currentTarget);
        void save({
          id,
          worldId,
          name: String(form.get("name") ?? ""),
          markdown: String(form.get("markdown") ?? ""),
          revision: value?.revision ?? 0,
        }).finally(() => {
          submitting.current = false;
        });
      }}
    >
      <label>
        場の名前
        <input
          name="name"
          required
          maxLength={100}
          defaultValue={value?.name ?? ""}
          disabled={busy}
        />
      </label>
      <label>
        場の様子
        <textarea
          name="markdown"
          defaultValue={value?.markdown ?? ""}
          disabled={busy}
        />
      </label>
      <button disabled={busy}>場を保存</button>
    </form>
  );
}

export function GardenResidentList({
  detail,
  world,
  presentOnly = false,
}: {
  detail: GardenDetail;
  world: ObservationWorld | undefined;
  presentOnly?: boolean;
}) {
  const residents = detail.residents.filter(
    (resident) =>
      (!detail.place || resident.placeId === detail.place.id) &&
      (!presentOnly || resident.present),
  );
  if (!residents.length)
    return (
      <p>
        {presentOnly
          ? "在席中の住人はいません。"
          : "この対象に住人はいません。"}
      </p>
    );
  return (
    <ul className="place-occupants">
      {residents.map((resident, index) => {
        const places = world?.places ?? [];
        const placeIndex = places.findIndex(
          (place) => place.id === resident.placeId,
        );
        return (
          <li key={resident.id}>
            {presentOnly && (
              <AgentAvatar
                name={resident.name}
                iconDataUrl={resident.iconDataUrl}
              />
            )}
            <span>{distinctName(residents, index)}</span>
            {!presentOnly && (
              <small>
                {placeIndex < 0 ? "場未配置" : distinctName(places, placeIndex)}
                {resident.present ? " ／ 在席中" : " ／ 不在"}
              </small>
            )}
          </li>
        );
      })}
    </ul>
  );
}

export function GardenDetails({
  detail,
  treeWorld,
  snapshot,
  stale,
  busy,
  service,
  command,
  onResidents,
  onUsage,
  onObserve,
  onDelete,
  displayWorldName,
  displayPlaceName,
  detailFresh,
}: {
  detail: GardenDetail;
  treeWorld: ObservationWorld | undefined;
  snapshot: Snapshot;
  stale: boolean;
  busy: boolean;
  service: ResourceApplicationService;
  command: ResourceCommand;
  onResidents: (target: GardenTarget) => void;
  onUsage: (target: GardenTarget) => void;
  onObserve: (target: ObservationDestination) => void;
  onDelete: (
    guard: GardenDeletionGuard,
    context: NonNullable<Snapshot["operationContext"]>,
  ) => Promise<boolean>;
  displayWorldName: string;
  displayPlaceName?: string;
  detailFresh: boolean;
}) {
  const { world, place, versions, vigor, pending } = detail;
  const target = { worldId: world.id, placeId: place?.id };
  const context = snapshot.operationContext;
  const [edit, setEdit] = useState<{
    detail: GardenDetail;
    context: typeof context;
  }>();
  const [vigorEdit, setVigorEdit] = useState<{
    vigor: typeof vigor;
    context: typeof context;
  }>();
  const switchHint = useId();
  const sameContext = (original: typeof context) =>
    original.sessionId === context.sessionId &&
    original.epoch === context.epoch;
  const stopped =
    snapshot.lifecycle === "Stopped" && !snapshot.runIntent && !snapshot.busy;
  const currentPlace =
    world.id === snapshot.catalog.world?.id &&
    place?.id === snapshot.catalog.place?.id;
  const processingOtherWork =
    snapshot.busy && snapshot.turnTiming?.kind !== "processing";
  const editUnavailable = stale || pending || processingOtherWork;
  const editChanged =
    edit &&
    (!sameContext(edit.context) ||
      edit.detail.versions.acceptedRevision !== versions.acceptedRevision ||
      edit.detail.versions.appliedRevision !== versions.appliedRevision);
  const vigorUnavailable = stale || snapshot.busy;
  const vigorChanged =
    vigorEdit &&
    (!sameContext(vigorEdit.context) ||
      vigorEdit.vigor.revision !== vigor.revision);
  const unavailable = Boolean(busy || editUnavailable || editChanged);
  const editDefinition = (
    change: Parameters<typeof service.editGardenDefinition>[2],
  ) => {
    if (!edit || unavailable) return Promise.resolve(false);
    return command(
      () =>
        service.editGardenDefinition(
          target,
          edit.detail.versions,
          change,
          edit.context,
        ),
      place ? "場の設定を受け付けました。" : "世界の設定を受け付けました。",
      (error) =>
        error === "GateClosed"
          ? "処理の終了後、最新の設定を開き直してください。"
          : "設定が保存できませんでした。最新の設定を開き直してください。",
    );
  };
  return (
    <>
      {place ? (
        <>
          <h4>場の定義 — PLACE</h4>
          <pre className="registered-definition">{place.markdown}</pre>
        </>
      ) : (
        <>
          <p>
            場 {detail.placeCount} 件　住人 {detail.residents.length} 人
          </p>
          <h4>世界の背景</h4>
          <pre className="registered-definition">{world.markdown}</pre>
        </>
      )}
      <ActionDialog
        title={place ? "場の設定" : "世界の設定"}
        guideTarget={place ? "place" : "world"}
        busy={busy}
        disabled={editUnavailable}
        onOpened={() => setEdit({ detail, context })}
        onClosed={() => setEdit(undefined)}
      >
        {editChanged && (
          <p role="status">
            設定が変わりました。閉じてから開き直してください。
          </p>
        )}
        {place ? (
          <ResourcePlaceEditor
            key={edit?.detail.place?.revision ?? place.revision}
            value={edit?.detail.place ?? place}
            worldId={world.id}
            busy={unavailable}
            save={({ name, markdown }) =>
              editDefinition({ kind: "Place", name, markdown })
            }
          />
        ) : (
          <ResourceWorldEditor
            key={edit?.detail.world.revision ?? world.revision}
            value={edit?.detail.world ?? world}
            busy={unavailable}
            save={({ name, intervalSeconds }) =>
              editDefinition({ kind: "World", name, intervalSeconds })
            }
          />
        )}
      </ActionDialog>
      {pending && (
        <p role="status">この設定は安全な処理の区切りで反映されます。</p>
      )}
      {processingOtherWork && <p>処理の終了後に設定を保存できます。</p>}
      {!place && (
        <>
          <DefinitionCorrection
            definition={world}
            definitionName="WORLD"
            operationContext={context}
            revisionGuard={versions.acceptedRevision}
            stopped={stopped && !stale && !pending}
            busy={busy}
            save={(value, markdown, originalContext) =>
              command(
                () =>
                  service.correctGardenWorld(
                    value.id,
                    versions,
                    markdown,
                    originalContext,
                  ),
                "WORLDを訂正しました。",
              )
            }
          />
          <ActionDialog
            title="世界の活気"
            busy={busy}
            disabled={vigorUnavailable}
            onOpened={() => setVigorEdit({ vigor, context })}
            onClosed={() => setVigorEdit(undefined)}
          >
            {vigorChanged && (
              <p role="status">
                設定が変わりました。閉じてから開き直してください。
              </p>
            )}
            <ResourceVigorSettings
              key={vigorEdit?.vigor.revision ?? vigor.revision}
              value={vigorEdit?.vigor.value ?? vigor.value}
              busy={Boolean(busy || vigorUnavailable || vigorChanged)}
              save={(value) => {
                if (!vigorEdit || vigorUnavailable || vigorChanged)
                  return Promise.resolve(false);
                return command(
                  () =>
                    service.saveGardenVigor(
                      world.id,
                      vigorEdit.vigor.revision,
                      value,
                      vigorEdit.context,
                    ),
                  "世界の活気を保存しました。",
                  "処理の終了後、最新の活気の設定を開き直してください。",
                );
              }}
            />
          </ActionDialog>
          {snapshot.busy && <p>処理の終了後に世界の活気を保存できます。</p>}
        </>
      )}
      {place && (
        <>
          <h4>在席中の住人</h4>
          <GardenResidentList detail={detail} world={treeWorld} presentOnly />
        </>
      )}
      <div className="detail-links">
        <button onClick={() => onResidents(target)}>
          {place && currentPlace ? "住人を招く・退出する" : "住人を見る"}
        </button>
        <button onClick={() => onUsage(target)}>利用量を見る</button>
        {place && (
          <button
            className="primary"
            disabled={busy || stale || (!currentPlace && !stopped)}
            aria-describedby={
              !currentPlace && !stopped ? switchHint : undefined
            }
            onClick={() =>
              onObserve({
                worldId: world.id,
                worldRevision: world.revision,
                placeId: place.id,
                placeRevision: place.revision,
              })
            }
          >
            この場を観察する
          </button>
        )}
      </div>
      {place && !currentPlace && !stopped && (
        <small id={switchHint}>
          会話を停止すると観察する場を切り替えられます。
        </small>
      )}
      <GardenDeletion
        detail={detail}
        context={context}
        worldName={displayWorldName}
        placeName={displayPlaceName}
        busy={busy}
        stale={stale || !detailFresh}
        stopped={stopped}
        onDelete={onDelete}
      />
    </>
  );
}

function GardenDeletion({
  detail,
  context,
  worldName,
  placeName,
  busy,
  stale,
  stopped,
  onDelete,
}: {
  detail: GardenDetail;
  context: Snapshot["operationContext"];
  worldName: string;
  placeName?: string;
  busy: boolean;
  stale: boolean;
  stopped: boolean;
  onDelete: (
    guard: GardenDeletionGuard,
    context: NonNullable<Snapshot["operationContext"]>,
  ) => Promise<boolean>;
}) {
  const [confirmed, setConfirmed] = useState<{
    guard: GardenDeletionGuard;
    context: NonNullable<Snapshot["operationContext"]>;
    worldName: string;
    placeName?: string;
  }>();
  const attempted = useRef(false);
  const [submitted, setSubmitted] = useState(false);
  const kind = detail.place ? "場" : "世界";
  const guard = detail.deletion;
  const changed =
    confirmed &&
    (confirmed.context.sessionId !== context?.sessionId ||
      confirmed.context.epoch !== context?.epoch ||
      confirmed.worldName !== worldName ||
      confirmed.placeName !== placeName ||
      JSON.stringify(confirmed.guard) !== JSON.stringify(guard));
  const available =
    confirmed && stopped && !busy && !stale && !detail.pending && !changed;

  return (
    <ActionDialog
      title={`${kind}の削除を確認`}
      buttonLabel={`${kind}を削除する`}
      cancelLabel="取消"
      busy={busy}
      disabled={stale || !context || !guard}
      closeOnSuccess="delete-garden-target"
      onOpened={() => {
        if (!context || !guard) return;
        attempted.current = false;
        setSubmitted(false);
        setConfirmed({ guard, context, worldName, placeName });
      }}
      onClosed={() => setConfirmed(undefined)}
    >
      {confirmed && (
        <>
          <p>世界「{confirmed.worldName}」</p>
          {confirmed.placeName && <p>場「{confirmed.placeName}」</p>}
          <p>
            {detail.place
              ? "この場の定義、公開待ち・公開履歴、観察仲間の履歴を削除します。住人は世界に残り、場未配置・未参加に戻ります。"
              : `世界と配下の場 ${confirmed.guard.places.length} 件の定義、公開待ち・公開履歴、観察仲間の履歴を削除します。住人は世界未所属・場未配置・未参加に戻ります。`}
          </p>
          <p>
            対象の住人 {confirmed.guard.residents.length}{" "}
            人の定義、本人の記憶・経験とその出典、確定済みの利用実績は残ります。
          </p>
          <p>削除は確定すると取り消せません。</p>
        </>
      )}
      {!stopped && !busy && (
        <p>観察画面で「停止」を選び、処理が終わってから開き直してください。</p>
      )}
      {detail.pending && <p>受け付けた設定変更の反映を待ってください。</p>}
      {(changed || (submitted && !busy)) && (
        <p role="status">
          閉じて最新の対象を確認してから、開き直してください。
        </p>
      )}
      <button
        type="button"
        disabled={!available || submitted}
        onClick={() => {
          if (!confirmed || !available || attempted.current) return;
          attempted.current = true;
          setSubmitted(true);
          void onDelete(confirmed.guard, confirmed.context);
        }}
      >
        この{kind}を削除する
      </button>
    </ActionDialog>
  );
}
