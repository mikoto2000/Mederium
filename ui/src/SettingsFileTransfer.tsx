import { useLayoutEffect, useRef, useState } from "react";
import { ResidentFileExport, ResidentFileImport } from "./ResidentFiles.js";
import {
  distinctName,
  WorldSetExport,
  WorldSetImport,
} from "./WorldSetFiles.js";
import type { ResourceCommand } from "./ResourceManagement.js";
import type {
  ObservationDestination,
  ObservationWorld,
  ResourceApplicationService,
  Snapshot,
  WorldSetReceipt,
} from "./resourceApplication.js";

export type FileTransferDestination =
  | { operation: "samples" }
  | { operation: "resident-export"; worldId: string; residentId: string };

export function SettingsFileTransfer({
  snapshot,
  service,
  busy,
  stale,
  command,
  destination,
  fromPreparation,
  onPrepare,
}: {
  snapshot: Snapshot;
  service: ResourceApplicationService;
  busy: boolean;
  stale: boolean;
  command: ResourceCommand;
  destination?: FileTransferDestination;
  fromPreparation: boolean;
  onPrepare: (target: "world" | "place") => void;
}) {
  const { world, place, agents } = snapshot.catalog;
  const { worldSets, residentFiles } = service;
  const worlds: ObservationWorld[] =
    snapshot.observationWorlds ??
    (world
      ? [
          {
            ...world,
            selectedPlaceId: place?.id ?? null,
            places: place ? [place] : [],
          },
        ]
      : []);
  const [worldId, setWorldId] = useState(
    destination?.operation === "resident-export"
      ? destination.worldId
      : undefined,
  );
  const [placeId, setPlaceId] = useState<string>();
  const [residentId, setResidentId] = useState(
    destination?.operation === "resident-export" ? destination.residentId : "",
  );
  const [redirect, setRedirect] = useState<{
    operation: "world-import" | "resident-import";
    version: number;
  }>();
  const samplesHeading = useRef<HTMLHeadingElement>(null);
  const worldImportHeading = useRef<HTMLHeadingElement>(null);
  const residentImportHeading = useRef<HTMLHeadingElement>(null);
  const residentExportHeading = useRef<HTMLHeadingElement>(null);

  useLayoutEffect(() => {
    const heading =
      redirect?.operation === "world-import"
        ? worldImportHeading.current
        : redirect?.operation === "resident-import"
          ? residentImportHeading.current
          : destination?.operation === "samples"
            ? samplesHeading.current
            : destination?.operation === "resident-export"
              ? residentExportHeading.current
              : null;
    // SettingsContents focuses its own heading on entry. Move to the operation afterwards.
    if (heading) {
      const frame = requestAnimationFrame(() => heading.focus());
      return () => cancelAnimationFrame(frame);
    }
  }, [destination, redirect]);

  const stopped = snapshot.lifecycle === "Stopped" && !snapshot.runIntent;
  const disabled = !stopped || snapshot.busy || stale;
  const chosenWorld = worlds.find((item) => item.id === (worldId ?? world?.id));
  const chosenPlace = chosenWorld?.places.find(
    (item) => item.id === (placeId ?? chosenWorld.selectedPlaceId),
  );
  const scope =
    world && place
      ? {
          worldId: world.id,
          worldRevision: world.revision,
          placeId: place.id,
          placeRevision: place.revision,
        }
      : null;
  const chosenScope =
    chosenWorld && chosenPlace
      ? {
          worldId: chosenWorld.id,
          worldRevision: chosenWorld.revision,
          placeId: chosenPlace.id,
          placeRevision: chosenPlace.revision,
        }
      : null;
  const target =
    scope &&
    chosenScope?.worldId === scope.worldId &&
    chosenScope.placeId === scope.placeId
      ? { ...scope, operationContext: snapshot.operationContext }
      : null;
  const scopeKey = JSON.stringify([scope, snapshot.operationContext]);
  const targetKey = JSON.stringify([target, residentFiles?.memoryAvailable]);
  const worldName =
    chosenWorld && distinctName(worlds, worlds.indexOf(chosenWorld));
  const placeName =
    chosenWorld &&
    chosenPlace &&
    distinctName(chosenWorld.places, chosenWorld.places.indexOf(chosenPlace));
  const destinationName = `${worldName} / ${placeName}`;
  const residents = chosenWorld?.id === world?.id ? agents : [];
  const selectedResident = residents.find((agent) => agent.id === residentId);
  const activeWorldIndex = worlds.findIndex((item) => item.id === world?.id);
  const activePlaces = worlds[activeWorldIndex]?.places ?? [];
  const activePlaceIndex = activePlaces.findIndex(
    (item) => item.id === place?.id,
  );

  function residentLabel(index: number) {
    const id = residents[index].id;
    const placeId = snapshot.residents.find(
      (resident) => resident.id === id,
    )?.placeId;
    const places = chosenWorld?.places ?? [];
    const indexOfPlace = places.findIndex((item) => item.id === placeId);
    const name =
      indexOfPlace < 0 ? "場の表示なし" : distinctName(places, indexOfPlace);
    return `一覧番号 ${index + 1}　${residents[index].name} / ${name}`;
  }

  function showImport(operation: "world-import" | "resident-import") {
    setRedirect((current) => ({
      operation,
      version: (current?.version ?? 0) + 1,
    }));
  }
  function selectScope(scope: ObservationDestination, opening = false) {
    void command(
      () => service.selectObservationScope(scope),
      opening ? "世界を開きました。" : "観察対象を切り替えました。",
      "切替先の世界・場を開けませんでした。",
      opening && fromPreparation,
    );
  }
  function openWorld(receipt: WorldSetReceipt) {
    const next = worlds.find((item) => item.id === receipt.worldId);
    const first = next?.places.find((item) => item.id === next.selectedPlaceId);
    if (next && first) {
      setWorldId(undefined);
      setPlaceId(undefined);
      setResidentId("");
      selectScope(
        {
          worldId: next.id,
          worldRevision: next.revision,
          placeId: first.id,
          placeRevision: first.revision,
        },
        true,
      );
    }
  }

  return (
    <section aria-label="インポート・エクスポート">
      <h3 tabIndex={-1}>インポート・エクスポート</h3>
      {!stopped && (
        <p>ファイル操作とサンプルの追加は、観察を停止してから行えます。</p>
      )}
      {!worldSets && !residentFiles && (
        <p>この画面ではファイル操作を利用できません。</p>
      )}
      {worldSets && (
        <>
          <h4 ref={samplesHeading} tabIndex={-1}>
            サンプルワールド
          </h4>
          <WorldSetImport
            key={scopeKey}
            source="samples"
            fromPreparation={fromPreparation}
            scope={scope}
            service={worldSets}
            busy={busy}
            disabled={disabled}
            command={command}
            openWorld={openWorld}
          />
          <h4 ref={worldImportHeading} tabIndex={-1}>
            ワールドセットの取り込み
          </h4>
          <WorldSetImport
            key={`${scopeKey}:${redirect?.version ?? 0}`}
            scope={scope}
            service={worldSets}
            busy={busy}
            disabled={disabled}
            command={command}
            openWorld={openWorld}
            onResidentFile={
              residentFiles ? () => showImport("resident-import") : undefined
            }
          />
        </>
      )}
      {(worldSets || residentFiles) && worlds.length > 0 && (
        <fieldset disabled={busy}>
          <legend>書き出し対象・住人の取り込み先</legend>
          {world && place && (
            <p>
              現在の観察対象　
              {activeWorldIndex < 0
                ? world.name
                : distinctName(worlds, activeWorldIndex)}{" "}
              /{" "}
              {activePlaceIndex < 0
                ? place.name
                : distinctName(activePlaces, activePlaceIndex)}
            </p>
          )}
          <label>
            対象の世界
            <select
              value={chosenWorld?.id ?? ""}
              onChange={(event) => {
                setWorldId(event.currentTarget.value);
                setPlaceId(undefined);
                setResidentId("");
              }}
            >
              <option value="" disabled>
                世界を選択
              </option>
              {worlds.map((item, index) => (
                <option key={item.id} value={item.id}>
                  {distinctName(worlds, index)}
                </option>
              ))}
            </select>
          </label>
          {residentFiles && chosenWorld && (
            <label>
              対象の場
              <select
                value={chosenPlace?.id ?? ""}
                onChange={(event) => setPlaceId(event.currentTarget.value)}
              >
                <option value="" disabled>
                  場を選択
                </option>
                {chosenWorld.places.map((item, index) => (
                  <option key={item.id} value={item.id}>
                    {distinctName(chosenWorld.places, index)}
                  </option>
                ))}
              </select>
            </label>
          )}
          {chosenScope && !target && (
            <>
              <p>
                {destinationName}
                で操作するには、観察対象を切り替えてください。ファイル操作を取り消しても切り替え先に留まります。
              </p>
              <button
                type="button"
                disabled={disabled}
                onClick={() => selectScope(chosenScope)}
              >
                選んだ世界・場に切り替える
              </button>
            </>
          )}
        </fieldset>
      )}
      {worldSets && (
        <>
          <h4>ワールドセットの書き出し</h4>
          {target && (
            <p>
              世界の全ての場を含め、{placeName}
              を取り込み後の初期表示場にします。
            </p>
          )}
          <WorldSetExport
            key={scopeKey}
            scope={target ? scope : null}
            service={worldSets}
            busy={busy}
            disabled={disabled}
            command={command}
            worldName={worldName}
          />
        </>
      )}
      {residentFiles && (
        <>
          <h4 ref={residentImportHeading} tabIndex={-1}>
            住人ファイルの取り込み
          </h4>
          {target ? (
            <ResidentFileImport
              key={`${targetKey}:${redirect?.version ?? 0}`}
              service={residentFiles}
              target={target}
              busy={busy}
              stopped={!disabled}
              command={command}
              destinationName={destinationName}
              onWorldSetFile={
                worldSets ? () => showImport("world-import") : undefined
              }
            />
          ) : !scope &&
            snapshot.editingCatalog.world?.id === world?.id &&
            !chosenScope ? (
            <>
              <p>住人を取り込むには世界と場を準備してください。</p>
              <button
                type="button"
                disabled={busy || disabled}
                onClick={() => onPrepare(world ? "place" : "world")}
              >
                {world ? "場を登録する" : "世界を登録する"}
              </button>
            </>
          ) : (
            <p>取り込み先の世界・場を確認してください。</p>
          )}
          <h4 ref={residentExportHeading} tabIndex={-1}>
            住人ファイルの書き出し
          </h4>
          <label>
            書き出す住人
            <select
              value={selectedResident?.id ?? ""}
              disabled={busy || !target}
              onChange={(event) => setResidentId(event.currentTarget.value)}
            >
              <option value="">住人を選択</option>
              {residents.map((resident, index) => (
                <option key={resident.id} value={resident.id}>
                  {residentLabel(index)}
                </option>
              ))}
            </select>
          </label>
          {residentId && target && !selectedResident && (
            <p>
              指定された住人がこの世界に見つかりません。書き出す住人を選び直してください。
            </p>
          )}
          {target && selectedResident && (
            <ResidentFileExport
              key={JSON.stringify([
                targetKey,
                selectedResident.id,
                selectedResident.revision,
                residentLabel(residents.indexOf(selectedResident)),
              ])}
              service={residentFiles}
              target={target}
              busy={busy}
              stopped={!disabled}
              command={command}
              resident={selectedResident}
              subject={`${worldName} / ${residentLabel(residents.indexOf(selectedResident))}`}
            />
          )}
        </>
      )}
    </section>
  );
}
