import { useLayoutEffect, useRef } from "react";
import { WorldSetExport, WorldSetImport } from "./WorldSetFiles.js";
import type { ResourceCommand } from "./ResourceManagement.js";
import type {
  ObservationDestination,
  ResourceApplicationService,
  Snapshot,
} from "./resourceApplication.js";

export type FileTransferDestination = { operation: "samples" | "import" };

export function SettingsFileTransfer({
  snapshot,
  service,
  busy,
  stale,
  command,
  destination,
  onReturnFromPreparation,
}: {
  snapshot: Snapshot;
  service: ResourceApplicationService;
  busy: boolean;
  stale: boolean;
  command: ResourceCommand;
  destination?: FileTransferDestination;
  onReturnFromPreparation?: () => void;
}) {
  const { world, place } = snapshot.catalog;
  const { worldSets } = service;
  const samplesHeading = useRef<HTMLHeadingElement>(null);
  const importHeading = useRef<HTMLHeadingElement>(null);
  useLayoutEffect(() => {
    const heading =
      destination?.operation === "samples"
        ? samplesHeading.current
        : destination?.operation === "import"
          ? importHeading.current
          : null;
    if (heading) {
      const frame = requestAnimationFrame(() => heading.focus());
      return () => cancelAnimationFrame(frame);
    }
  }, [destination]);

  const stopped = snapshot.lifecycle === "Stopped" && !snapshot.runIntent;
  const disabled = !stopped || snapshot.busy || stale;
  const scope: ObservationDestination | null =
    world && place
      ? {
          worldId: world.id,
          worldRevision: world.revision,
          placeId: place.id,
          placeRevision: place.revision,
        }
      : null;
  const scopeKey = JSON.stringify([scope, snapshot.operationContext]);

  return (
    <section aria-label="インポート・エクスポート">
      <h3 tabIndex={-1}>インポート・エクスポート</h3>
      {!stopped && <p>取り込みと書き出しは、観察を停止してから行えます。</p>}
      {!worldSets && <p>この画面ではファイル操作を利用できません。</p>}
      {worldSets && (
        <>
          <h4 ref={samplesHeading} tabIndex={-1}>
            サンプルワールド
          </h4>
          <WorldSetImport
            key={"samples:" + scopeKey}
            source="samples"
            onImportClosed={onReturnFromPreparation}
            service={worldSets}
            busy={busy}
            disabled={disabled}
            command={command}
          />
          <h4 ref={importHeading} tabIndex={-1}>
            ワールドセットの取り込み
          </h4>
          <WorldSetImport
            key={"import:" + scopeKey}
            service={worldSets}
            busy={busy}
            disabled={disabled}
            command={command}
            onImportClosed={onReturnFromPreparation}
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
