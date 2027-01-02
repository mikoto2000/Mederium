import { useLayoutEffect, useRef } from "react";
import { WorldSetExport, WorldSetImport } from "./WorldSetFiles.js";
import type { ResourceCommand } from "./ResourceManagement.js";
import type {
  ObservationDestination,
  ObservationPlace,
  ObservationWorld,
  ResourceApplicationService,
  Snapshot,
} from "./resourceApplication.js";

export type FileTransferDestination = { operation: "samples" };

type FileTransferWorld = Pick<
  ObservationWorld,
  "id" | "name" | "revision" | "selectedPlaceId"
> & {
  places: readonly Pick<ObservationPlace, "id" | "name" | "revision">[];
};

function scopeOf(
  world: Pick<ObservationWorld, "id" | "revision"> | null | undefined,
  place: Pick<ObservationPlace, "id" | "revision"> | null | undefined,
): ObservationDestination | null {
  return world && place
    ? {
        worldId: world.id,
        worldRevision: world.revision,
        placeId: place.id,
        placeRevision: place.revision,
      }
    : null;
}

export function SettingsFileTransfer({
  snapshot,
  service,
  busy,
  stale,
  command,
  destination,
  fromPreparation,
}: {
  snapshot: Snapshot;
  service: ResourceApplicationService;
  busy: boolean;
  stale: boolean;
  command: ResourceCommand;
  destination?: FileTransferDestination;
  fromPreparation: boolean;
}) {
  const { world, place } = snapshot.catalog;
  const { worldSets } = service;
  const worlds: readonly FileTransferWorld[] =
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
  const samplesHeading = useRef<HTMLHeadingElement>(null);
  useLayoutEffect(() => {
    const heading = samplesHeading.current;
    if (destination?.operation === "samples" && heading) {
      const frame = requestAnimationFrame(() => heading.focus());
      return () => cancelAnimationFrame(frame);
    }
  }, [destination]);

  const stopped = snapshot.lifecycle === "Stopped" && !snapshot.runIntent;
  const disabled = !stopped || snapshot.busy || stale;
  const scopeKey = JSON.stringify([
    scopeOf(world, place),
    snapshot.operationContext,
  ]);

  function openWorld(worldId: string, placeId: string) {
    const next = worlds.find((item) => item.id === worldId);
    const first = next?.places.find((item) => item.id === placeId);
    const destination = scopeOf(next, first);
    if (destination) {
      void command(
        () => service.selectObservationScope(destination),
        "世界を開きました。",
        "切替先の世界・場を開けませんでした。",
        fromPreparation,
      );
    }
  }

  return (
    <section aria-label="インポート・エクスポート">
      <h3 tabIndex={-1}>インポート・エクスポート</h3>
      {!stopped && (
        <p>ファイル操作とサンプルの追加は、観察を停止してから行えます。</p>
      )}
      {!worldSets && <p>この画面ではファイル操作を利用できません。</p>}
      {worldSets && (
        <>
          <h4 ref={samplesHeading} tabIndex={-1}>
            サンプルワールド
          </h4>
          <WorldSetImport
            key={"samples:" + scopeKey}
            source="samples"
            fromPreparation={fromPreparation}
            service={worldSets}
            busy={busy}
            disabled={disabled}
            command={command}
            openWorld={openWorld}
          />
          <h4>ワールドセットの取り込み</h4>
          <WorldSetImport
            key={"import:" + scopeKey}
            service={worldSets}
            busy={busy}
            disabled={disabled}
            command={command}
            openWorld={openWorld}
          />
          <h4>ワールドセットの書き出し</h4>
          <WorldSetExport
            key={"export:" + scopeKey}
            service={worldSets}
            busy={busy}
            disabled={disabled}
            command={command}
          />
        </>
      )}
    </section>
  );
}
