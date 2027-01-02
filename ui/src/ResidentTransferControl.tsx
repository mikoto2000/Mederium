import { useRef, useState } from "react";
import { ActionDialog } from "./ActionDialog.js";
import type { DialogDisclosure } from "./ActionDialog.js";
import type { ResourceCommand } from "./ResourceManagement.js";
import type {
  Agent,
  LocalTransferKind,
  LocalTransferSource,
  ObservationDestination,
  Resident,
  ResourceApplicationService,
  Snapshot,
} from "./resourceApplication.js";

const actionLabels: Record<LocalTransferKind, string> = {
  Relocate: "同じ世界で場を移動",
  Copy: "記憶付きで複製",
  Move: "記憶付きで別世界へ移住",
};

export function ResidentTransferControl({
  agent,
  resident,
  snapshot,
  service,
  busy,
  command,
  disclosure,
}: {
  agent: Agent;
  resident: Resident | undefined;
  snapshot: Snapshot;
  service: ResourceApplicationService;
  busy: boolean;
  command: ResourceCommand;
  disclosure?: DialogDisclosure;
}) {
  const [kind, setKind] = useState<LocalTransferKind>("Relocate");
  const [destination, setDestination] = useState<ObservationDestination>();
  const [original, setOriginal] = useState<{
    source: LocalTransferSource;
    context: Snapshot["operationContext"];
  }>();
  const operationId = useRef<string | undefined>(undefined);
  const world = snapshot.catalog.world;
  const place = snapshot.catalog.place;
  if (
    !world ||
    !place ||
    !snapshot.observationWorlds ||
    resident?.placeId !== place.id
  ) {
    return disclosure?.expanded ? (
      <p>移動・複製は、選択中の場に配置された住人が対象です。</p>
    ) : null;
  }

  const assessed = resident.assessmentState === "Assessed";
  const targets = snapshot.observationWorlds.flatMap((item) =>
    item.places.map((room) => ({
      name: `${item.name} ／ ${room.name}`,
      worldId: item.id,
      worldRevision: item.revision,
      placeId: room.id,
      placeRevision: room.revision,
    })),
  );
  const allowed = (type: LocalTransferKind, choice: ObservationDestination) =>
    type === "Copy" ||
    (type === "Relocate"
      ? choice.worldId === world.id && choice.placeId !== place.id
      : choice.worldId !== world.id);
  const kinds = (Object.keys(actionLabels) as LocalTransferKind[]).filter(
    (type) =>
      (snapshot.managedResidents === undefined || type === "Copy") &&
      (type === "Relocate" || assessed) &&
      targets.some((choice) => allowed(type, choice)),
  );
  if (!kinds.length) {
    return disclosure?.expanded ? (
      <p>移動できる場がないか、複製に必要な持続力評価が未完了です。</p>
    ) : null;
  }

  const stopped =
    snapshot.lifecycle === "Stopped" && !snapshot.runIntent && !snapshot.busy;
  const currentContext =
    original?.context.sessionId === snapshot.operationContext.sessionId &&
    original.context.epoch === snapshot.operationContext.epoch;
  const choices = targets.filter((choice) => allowed(kind, choice));

  return (
    <ActionDialog
      title={`${agent.name}の移動・複製`}
      buttonLabel="移動・複製"
      busy={busy}
      disabled={!stopped}
      disclosure={disclosure}
      onOpened={() => {
        setKind(kinds[0]);
        setDestination(undefined);
        operationId.current = undefined;
        setOriginal({
          source: {
            residentId: agent.id,
            residentRevision: agent.revision,
            scope: {
              worldId: world.id,
              worldRevision: world.revision,
              placeId: place.id,
              placeRevision: place.revision,
            },
          },
          context: snapshot.operationContext,
        });
      }}
    >
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (!original || !currentContext || !destination || !stopped) return;
          const id = (operationId.current ??= crypto.randomUUID());
          void command(
            () =>
              service.transferLocalResident(
                id,
                original.source,
                destination,
                kind,
                original.context,
              ),
            kind === "Copy"
              ? "記憶付きで複製しました。"
              : kind === "Move"
                ? "別の世界へ移住しました。"
                : "別の場へ移動しました。",
            undefined,
            false,
          );
        }}
      >
        <label>
          操作
          <select
            value={kind}
            onChange={(event) => {
              setKind(event.currentTarget.value as LocalTransferKind);
              setDestination(undefined);
              operationId.current = undefined;
            }}
          >
            {kinds.map((type) => (
              <option key={type} value={type}>
                {actionLabels[type]}
              </option>
            ))}
          </select>
        </label>
        <label>
          行き先
          <select
            required
            value={destination?.placeId ?? ""}
            onChange={(event) => {
              const id = event.currentTarget.value;
              setDestination(choices.find((choice) => choice.placeId === id));
              operationId.current = undefined;
            }}
          >
            <option value="">選択してください</option>
            {choices.map((target) => (
              <option key={target.placeId} value={target.placeId}>
                {target.name}
              </option>
            ))}
          </select>
        </label>
        <p>
          {kind === "Copy"
            ? "元の住人は現在の場で引き続き利用でき、先に新しい住人が登録されます。"
            : kind === "Move"
              ? "先に新しい住人が登録され、元の住人は移住済みになります。"
              : "同じ住人が選んだ場へ移ります。"}
        </p>
        <p>先の場に配置すると、準備が整っていれば会話に参加できます。</p>
        {original && !currentContext ? (
          <p role="status">
            世界か場の状態が変わりました。閉じてから開き直してください。
          </p>
        ) : !stopped ? (
          <p role="status">観察を停止し、処理の完了を待ってください。</p>
        ) : null}
        <button
          type="submit"
          disabled={busy || !stopped || !destination || !currentContext}
        >
          {actionLabels[kind]}を確定
        </button>
      </form>
    </ActionDialog>
  );
}
