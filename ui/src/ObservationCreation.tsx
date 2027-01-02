import { useRef, useState } from "react";
import type { MouseEventHandler } from "react";
import type {
  ResourceApplicationService,
  Snapshot,
} from "./resourceApplication.js";
import type { ResourceCommand } from "./ResourceManagement.js";
import {
  CommandTarget,
  InlineCommandFeedback,
  useInputFeedback,
} from "./CommandFeedback.js";

export type ObservationCreationTarget =
  | { kind: "world" }
  | {
      kind: "place";
      worldId: string;
      worldRevision: number;
      name: string;
      operationContext: Snapshot["operationContext"];
    };

export function ObservationAddButton({
  kind,
  worldName,
  disabled,
  onClick,
  buttonRef,
}: {
  kind: "world" | "place";
  worldName?: string;
  disabled: boolean;
  onClick: MouseEventHandler<HTMLButtonElement>;
  buttonRef?: React.Ref<HTMLButtonElement>;
}) {
  const label = kind === "world" ? "世界を追加" : "場を追加";
  const name = worldName ? `${label} — ${worldName}` : label;
  return (
    <button
      type="button"
      className="garden-add"
      ref={buttonRef}
      title={name}
      aria-label={name}
      aria-disabled={disabled}
      onClick={disabled ? undefined : onClick}
    >
      <span className="garden-add-icon" aria-hidden="true">
        <span className={`tree-mark ${kind}-mark`} />
        <span className="garden-add-plus">＋</span>
      </span>
      <span className="garden-add-label">{label}</span>
    </button>
  );
}

export function ObservationCreation({
  target,
  service,
  command,
  disabled,
  onClose,
}: {
  target: ObservationCreationTarget;
  service: ResourceApplicationService;
  command: ResourceCommand;
  disabled: boolean;
  onClose: () => void;
}) {
  const creatingWorld = target.kind === "world";
  const [id] = useState(() => crypto.randomUUID());
  const [firstPlaceId] = useState(() =>
    creatingWorld ? crypto.randomUUID() : "",
  );
  const submitting = useRef(false);
  const validation = useInputFeedback();

  return (
    <CommandTarget
      as="form"
      revision={id}
      className="garden-creation"
      onSubmit={(event) => {
        event.preventDefault();
        if (disabled || submitting.current) return;
        const form = event.currentTarget;
        const names = [];
        for (const input of form.querySelectorAll("input")) {
          const name = input.value.trim();
          if (!name || [...name].length > 100) {
            validation.setErrors({
              [input.name]: "名前を1〜100文字で入力してください。",
            });
            input.focus();
            return;
          }
          names.push(name);
        }
        const [name, placeName] = names;
        submitting.current = true;
        void command(
          () =>
            target.kind === "world"
              ? service.createObservationWorld(
                  {
                    id,
                    revision: 0,
                    intervalSeconds: 180,
                    name,
                    markdown: name,
                  },
                  {
                    id: firstPlaceId,
                    revision: 0,
                    worldId: id,
                    name: placeName,
                    markdown: placeName,
                  },
                )
              : service.createObservationPlace(
                  target.worldId,
                  target.worldRevision,
                  {
                    id,
                    revision: 0,
                    worldId: target.worldId,
                    name,
                    markdown: name,
                  },
                  target.operationContext,
                ),
          () => {
            onClose();
            return creatingWorld
              ? "世界と最初の場を登録しました。"
              : "この世界に場を登録しました。";
          },
          undefined,
          false,
        ).finally(() => {
          submitting.current = false;
        });
      }}
    >
      <fieldset disabled={disabled}>
        <legend>
          {target.kind === "world" ? "新しい世界" : `${target.name}の場`}
        </legend>
        <label>
          {creatingWorld ? "新しい世界の名前" : "新しい場の名前"}
          <input
            name="name"
            required
            autoFocus
            {...validation.props("name")}
            onInvalid={(event) =>
              validation.invalid(event, "名前を入力してください。")
            }
            onChange={() => validation.clear("name")}
          />
        </label>
        {validation.message("name")}
        {creatingWorld && (
          <>
            <label>
              最初の場の名前
              <input
                name="placeName"
                required
                {...validation.props("placeName")}
                onInvalid={(event) =>
                  validation.invalid(
                    event,
                    "最初の場の名前を入力してください。",
                  )
                }
                onChange={() => validation.clear("placeName")}
              />
            </label>
            {validation.message("placeName")}
          </>
        )}
        <button type="submit">
          {creatingWorld ? "世界を追加" : "場を追加"}
        </button>
      </fieldset>
      <InlineCommandFeedback />
      <button type="button" disabled={disabled} onClick={onClose}>
        取り消す
      </button>
    </CommandTarget>
  );
}
