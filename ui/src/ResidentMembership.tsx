import { useRef, useState } from "react";
import { ActionDialog } from "./ActionDialog.js";
import type { ResourceCommand } from "./ResourceManagement.js";
import type {
  ManagedResident,
  MembershipChange,
  ResourceApplicationService,
  Snapshot,
} from "./resourceApplication.js";
import { distinctName } from "./WorldSetFiles.js";

type Choice = { key: string; label: string; change: MembershipChange };

export function ResidentMembership({
  resident,
  displayName,
  snapshot,
  service,
  busy,
  command,
}: {
  resident: ManagedResident;
  displayName: string;
  snapshot: Snapshot;
  service: ResourceApplicationService;
  busy: boolean;
  command: ResourceCommand;
}) {
  const worlds = snapshot.observationWorlds ?? [];
  const world = worlds.find((item) => item.id === resident.worldId);
  const place = world?.places.find((item) => item.id === resident.placeId);
  const [choice, setChoice] = useState("");
  const [original, setOriginal] = useState<{
    revision: number;
    context: Snapshot["operationContext"];
    options: Choice[];
  }>();
  const operation = useRef<string | undefined>(undefined);
  const stopped =
    snapshot.lifecycle === "Stopped" && !snapshot.runIntent && !snapshot.busy;
  const current =
    original?.revision === resident.definition.revision &&
    original.context.sessionId === snapshot.operationContext.sessionId &&
    original.context.epoch === snapshot.operationContext.epoch;
  const options: Choice[] = worlds.flatMap((candidate, index) =>
    candidate.id === resident.worldId
      ? []
      : [
          {
            key: `world:${candidate.id}`,
            label: `所属する世界を「${distinctName(worlds, index)}」にする`,
            change: {
              kind: "World",
              worldId: candidate.id,
              worldRevision: candidate.revision,
            },
          },
        ],
  );
  if (world) {
    options.push({
      key: "unassign",
      label: "世界との所属を解除する",
      change: { kind: "Unassign" },
    });
    if (place) {
      options.push({
        key: "unplace",
        label: "場の配置を解除する",
        change: { kind: "Unplace" },
      });
    }
    world.places.forEach((destination, index) => {
      if (destination.id !== place?.id) {
        options.push({
          key: `place:${destination.id}`,
          label: `「${distinctName(world.places, index)}」に配置する`,
          change: {
            kind: "Place",
            destination: {
              worldId: world.id,
              worldRevision: world.revision,
              placeId: destination.id,
              placeRevision: destination.revision,
            },
          },
        });
      }
    });
  }
  const selected = original?.options.find(({ key }) => key === choice);
  return (
    <div>
      <p>
        {world ? distinctName(worlds, worlds.indexOf(world)) : "世界未所属"}
        {" ／ "}
        {world && place
          ? distinctName(world.places, world.places.indexOf(place))
          : "場未配置"}
        {" ／ "}
        {resident.present ? "在席" : place ? "招待待ち" : "未参加"}
      </p>
      {options.length > 0 && (
        <ActionDialog
          title={`${displayName}の所属・配置`}
          buttonLabel="所属・配置を変更"
          guideTarget={`placement:${resident.definition.id}`}
          disabled={!stopped}
          busy={busy}
          onOpened={() => {
            operation.current = undefined;
            setChoice("");
            setOriginal({
              revision: resident.definition.revision,
              context: snapshot.operationContext,
              options,
            });
          }}
        >
          <form
            onSubmit={(event) => {
              event.preventDefault();
              if (!selected || !original || !current || !stopped || busy)
                return;
              const id = (operation.current ??= crypto.randomUUID());
              void command(
                () =>
                  service.changeResidentMembership(
                    id,
                    resident.definition.id,
                    original.revision,
                    selected.change,
                    original.context,
                  ),
                "住人の所属・配置を変更しました。",
              );
            }}
          >
            <label>
              変更内容
              <select
                value={choice}
                disabled={busy || !current}
                onChange={(event) => {
                  operation.current = undefined;
                  setChoice(event.currentTarget.value);
                }}
              >
                <option value="">操作を選ぶ</option>
                {original?.options.map(({ key, label }) => (
                  <option value={key} key={key}>
                    {label}
                  </option>
                ))}
              </select>
            </label>
            {resident.present && (
              <p>変更を確定すると、現在の場から退出します。</p>
            )}
            {selected?.change.kind === "World" && (
              <p>所属変更後に、場を選んで配置できます。</p>
            )}
            {selected?.change.kind === "Place" && (
              <p>在席にするには、配置後に場へ招いてください。</p>
            )}
            {!current && (
              <p role="status">
                表示が更新されました。閉じて開き直してください。
              </p>
            )}
            <button disabled={!selected || !current || !stopped || busy}>
              変更を確定
            </button>
          </form>
        </ActionDialog>
      )}
    </div>
  );
}
