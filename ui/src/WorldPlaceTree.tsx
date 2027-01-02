import { useId, useLayoutEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import type {
  ObservationParticipant,
  ObservationPlace,
  ObservationWorld,
  GardenTarget,
} from "./resourceApplication.js";
import { AgentAvatar } from "./AgentAvatar.js";
import type { WorldTreeExpansion } from "./useWorldTreeExpansion.js";

const avatarSlot = 26;
type TreeResident = ObservationParticipant & { status?: string };
const emptyRoster: readonly TreeResident[] = [];

function distinctLabels(items: readonly { name: string }[]) {
  const nameCounts = new Map<string, number>();
  for (const { name } of items)
    nameCounts.set(name, (nameCounts.get(name) ?? 0) + 1);

  // Registered names retain their spelling. Reserve them before assigning numbers.
  const used = new Set(nameCounts.keys());
  const nextNumbers = new Map<string, number>();
  return items.map(({ name }) => {
    if (nameCounts.get(name) === 1) return name;
    let number = nextNumbers.get(name) ?? 1;
    let label = `${name}（${number}）`;
    while (used.has(label)) {
      number += 1;
      label = `${name}（${number}）`;
    }
    used.add(label);
    nextNumbers.set(name, number + 1);
    return label;
  });
}

function PlaceRoster({
  name,
  participants,
  managed,
  placeButtonId,
  worldButtonId,
}: {
  name: string;
  participants: readonly TreeResident[] | undefined;
  managed: boolean;
  placeButtonId: string;
  worldButtonId: string;
}) {
  const roster = useRef<HTMLDivElement>(null);
  const disclosure = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const hovered = useRef(false);
  const panelId = useId();
  const [width, setWidth] = useState(0);
  const [open, setOpen] = useState(false);
  const [overflowFocused, setOverflowFocused] = useState(false);
  const residents = participants ?? emptyRoster;
  const badgeWidth = 36 + 8 * (String(residents.length).length - 1);
  const capacity = Math.floor(width / avatarSlot);
  const visible =
    !managed && residents.length <= capacity
      ? residents.length
      : Math.max(0, Math.floor((width - badgeWidth) / avatarSlot));
  const omitted = residents.length - visible;
  const rosterLabel = managed ? "配置済み住人" : "在席者";
  const hasDetails = omitted > 0 || (managed && residents.length > 0);
  // Keep a focused disclosure mounted until focus can move to a surviving control.
  const showDisclosure = hasDetails || overflowFocused;
  const showRoster = residents.length > 0 || showDisclosure;

  useLayoutEffect(() => {
    const element = roster.current;
    if (!element) return;
    const resize = new ResizeObserver(([entry]) =>
      setWidth(entry.contentRect.width),
    );
    resize.observe(element);
    setWidth(element.clientWidth);
    return () => resize.disconnect();
  }, [showRoster]);

  useLayoutEffect(() => {
    if (hasDetails) return;
    if (
      overflowFocused &&
      disclosure.current?.contains(document.activeElement)
    ) {
      const place = document.getElementById(placeButtonId);
      const fallback =
        place instanceof HTMLButtonElement && !place.disabled
          ? place
          : document.getElementById(worldButtonId);
      fallback?.focus();
    }
    setOverflowFocused(false);
    setOpen(false);
    hovered.current = false;
  }, [hasDetails, overflowFocused, placeButtonId, worldButtonId]);

  useLayoutEffect(() => {
    const popover = panel.current;
    const button = trigger.current;
    if (!open || !showDisclosure || !popover || !button) return;
    popover.showPopover();
    const viewport = window.visualViewport;
    const align = () => {
      // Rectangles are measured in viewport pixels; inset and size styles
      // are applied in the popover's CSS coordinates, including inherited zoom.
      const zoom =
        popover.currentCSSZoom ??
        (popover.offsetWidth
          ? popover.getBoundingClientRect().width / popover.offsetWidth
          : 1);
      const viewportWidth = viewport?.width ?? window.innerWidth;
      const viewportHeight = viewport?.height ?? window.innerHeight;
      const gutter = Math.min(8, viewportWidth / 4, viewportHeight / 4);
      const leftEdge = (viewport?.offsetLeft ?? 0) + gutter;
      const topEdge = (viewport?.offsetTop ?? 0) + gutter;
      const availableWidth = viewportWidth - 2 * gutter;
      const availableHeight = viewportHeight - 2 * gutter;
      const rightEdge = leftEdge + availableWidth;
      const bottomEdge = topEdge + availableHeight;
      popover.style.setProperty(
        "--roster-available-width",
        `${availableWidth / zoom}px`,
      );
      popover.style.setProperty(
        "--roster-available-height",
        `${Math.min(availableHeight, viewportHeight * 0.4) / zoom}px`,
      );

      const anchor = button.getBoundingClientRect();
      const { width, height } = popover.getBoundingClientRect();
      const preferredTop =
        anchor.bottom + height <= bottomEdge
          ? anchor.bottom - 1
          : anchor.top - height + 1;
      const top = Math.max(
        topEdge,
        Math.min(preferredTop, bottomEdge - height),
      );
      const left = Math.max(
        leftEdge,
        Math.min(anchor.right - width, rightEdge - width),
      );
      popover.style.top = `${top / zoom}px`;
      popover.style.left = `${left / zoom}px`;
    };
    const escape = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented) return;
      const modalOpen = document.querySelector("dialog:modal");
      const ownsFocus = disclosure.current?.contains(document.activeElement);
      if (ownsFocus && popover.contains(document.activeElement)) button.focus();
      setOpen(false);
      if (!modalOpen || (ownsFocus && modalOpen.contains(popover)))
        event.preventDefault();
    };
    align();
    const resize = new ResizeObserver(align);
    resize.observe(popover);
    window.addEventListener("scroll", align, true);
    window.addEventListener("resize", align);
    viewport?.addEventListener("resize", align);
    viewport?.addEventListener("scroll", align);
    window.addEventListener("keydown", escape);
    return () => {
      popover.hidePopover();
      resize.disconnect();
      window.removeEventListener("scroll", align, true);
      window.removeEventListener("resize", align);
      viewport?.removeEventListener("resize", align);
      viewport?.removeEventListener("scroll", align);
      window.removeEventListener("keydown", escape);
    };
  }, [open, showDisclosure]);

  if (!showRoster)
    return participants === undefined ? (
      <small className="tree-roster-empty">{rosterLabel}を確認できません</small>
    ) : managed ? (
      <small className="tree-roster-empty">配置済み0人</small>
    ) : null;
  const labels = distinctLabels(residents);

  const avatar = (participant: ObservationParticipant) => (
    <AgentAvatar
      name={participant.name}
      iconDataUrl={participant.iconDataUrl}
    />
  );

  return (
    <div className="observation-roster" ref={roster}>
      {residents.slice(0, visible).map((participant, index) => {
        const label = participant.status
          ? `${labels[index]} ／ ${participant.status}`
          : labels[index];
        return (
          <span
            key={participant.id}
            role="img"
            aria-label={label}
            title={label}
          >
            {avatar(participant)}
          </span>
        );
      })}
      {showDisclosure && (
        <div
          className="observation-roster-more"
          ref={disclosure}
          onPointerEnter={(event) => {
            if (event.pointerType === "touch") return;
            hovered.current = true;
            setOpen(true);
          }}
          onPointerLeave={(event) => {
            hovered.current = false;
            if (!event.currentTarget.contains(document.activeElement))
              setOpen(false);
          }}
          onFocus={() => setOverflowFocused(true)}
          onBlur={(event) => {
            if (event.currentTarget.contains(event.relatedTarget)) return;
            setOverflowFocused(false);
            if (!hovered.current) setOpen(false);
          }}
        >
          <button
            type="button"
            ref={trigger}
            style={{ width: badgeWidth }}
            aria-label={`${name}の${rosterLabel}を全員表示${omitted > 0 ? `（ほか${omitted}人）` : ""}`}
            aria-expanded={open}
            aria-controls={panelId}
            onFocus={() => setOpen(true)}
            onClick={() => setOpen(true)}
          >
            {omitted > 0 ? `+${omitted}` : "詳細"}
          </button>
          <div
            className="observation-roster-popover"
            id={panelId}
            ref={panel}
            role="region"
            aria-label={`${name}の${rosterLabel}一覧`}
            tabIndex={0}
            popover="manual"
          >
            {open && (
              <ul>
                {residents.map((participant, index) => (
                  <li key={participant.id}>
                    {avatar(participant)}
                    <span>
                      {labels[index]}
                      {participant.status && (
                        <small>{participant.status}</small>
                      )}
                    </span>
                  </li>
                ))}
              </ul>
            )}
          </div>
        </div>
      )}
    </div>
  );
}

export function WorldPlaceTree({
  mode,
  worlds,
  selected,
  expansion: { expanded, isWorldOpen, toggleExpanded, toggleWorld },
  notice,
  renderHeaderAction,
  renderWorldAction,
  getRoster,
  locked = false,
  onSelectWorld,
  onSelectPlace,
}: {
  mode: "observation" | "garden" | "membership";
  worlds: readonly ObservationWorld[] | undefined;
  selected?: GardenTarget;
  expansion: WorldTreeExpansion;
  notice?: string;
  renderHeaderAction?: () => ReactNode;
  renderWorldAction?: (world: ObservationWorld, name: string) => ReactNode;
  getRoster: (
    world: ObservationWorld,
    place: ObservationPlace,
  ) => readonly TreeResident[] | undefined;
  locked?: boolean;
  onSelectWorld?: (world: ObservationWorld, name: string) => void;
  onSelectPlace: (
    world: ObservationWorld,
    place: ObservationPlace,
    worldName: string,
    placeName: string,
  ) => void;
}) {
  const listId = useId();
  const garden = mode === "garden";
  const managed = mode !== "observation";
  const Tree = garden ? "aside" : "section";
  const label = garden ? "箱庭一覧" : "世界と場";
  const worldLabels = worlds && expanded ? distinctLabels(worlds) : [];
  const selectionMark = garden ? "true" : "location";

  return (
    <Tree
      className={
        garden
          ? "garden-tree world-place-tree"
          : `${mode === "observation" ? "observation-world-tree" : "membership-world-tree"} world-place-tree`
      }
      aria-label="世界と場"
    >
      <div
        className={garden ? "garden-tree-heading" : "world-place-tree-heading"}
      >
        <button
          type="button"
          className={garden ? "garden-tree-toggle" : "observation-tree-toggle"}
          aria-label={`${label}を${expanded ? "閉じる" : "開く"}`}
          aria-expanded={expanded}
          aria-controls={listId}
          onClick={toggleExpanded}
        >
          <span aria-hidden="true">{expanded ? "«" : "»"}</span>
          {!garden && expanded && " 世界と場"}
        </button>
        {garden && <h2>箱庭一覧</h2>}
        {renderHeaderAction?.()}
      </div>
      <div className="observation-tree-scroll" id={listId} hidden={!expanded}>
        {expanded && (
          <>
            {notice && <p className="hint">{notice}</p>}
            {worlds === undefined ? (
              <p className="hint">世界と場を確認できません。</p>
            ) : worlds.length === 0 ? (
              <p className="hint">世界はありません。</p>
            ) : (
              <ul>
                {worlds.map((world, index) => {
                  const name = worldLabels[index];
                  const currentWorld = world.id === selected?.worldId;
                  const open = isWorldOpen(world.id);
                  const placesId = `${listId}-${index}`;
                  const worldButtonId = `${placesId}-toggle`;
                  const placeLabels = open ? distinctLabels(world.places) : [];
                  const branchLabel = open
                    ? "場の一覧を閉じる"
                    : "場の一覧を開く";
                  return (
                    <li key={world.id}>
                      <div className="tree-row">
                        <button
                          type="button"
                          id={worldButtonId}
                          className={
                            onSelectWorld
                              ? "tree-toggle"
                              : "observation-tree-world"
                          }
                          aria-label={
                            onSelectWorld && !garden
                              ? `${branchLabel} — ${name}`
                              : onSelectWorld
                                ? branchLabel
                                : undefined
                          }
                          aria-expanded={open}
                          aria-controls={placesId}
                          onClick={() => toggleWorld(world.id)}
                        >
                          <span aria-hidden="true">{open ? "▾" : "▸"} </span>
                          {!onSelectWorld && name}
                        </button>
                        {onSelectWorld && (
                          <button
                            type="button"
                            className="tree-world-name"
                            title={name}
                            aria-current={
                              currentWorld && !selected?.placeId
                                ? selectionMark
                                : undefined
                            }
                            disabled={locked}
                            onClick={() => onSelectWorld(world, name)}
                          >
                            <span
                              className="tree-mark world-mark"
                              aria-hidden="true"
                            />
                            {name}
                          </button>
                        )}
                        {renderWorldAction?.(world, name)}
                      </div>
                      <div id={placesId} hidden={!open}>
                        {open &&
                          (world.places.length > 0 ? (
                            <ul className="observation-tree-places">
                              {world.places.map((place, placeIndex) => {
                                const placeName = placeLabels[placeIndex];
                                const placeButtonId = `${placesId}-place-${placeIndex}`;
                                const current =
                                  currentWorld &&
                                  place.id === selected?.placeId;
                                const disabled =
                                  locked && (managed || !current);
                                return (
                                  <li key={place.id}>
                                    <button
                                      type="button"
                                      id={placeButtonId}
                                      className="observation-tree-place"
                                      aria-current={
                                        current ? selectionMark : undefined
                                      }
                                      disabled={disabled}
                                      onClick={() => {
                                        if (managed || !current)
                                          onSelectPlace(
                                            world,
                                            place,
                                            name,
                                            placeName,
                                          );
                                      }}
                                    >
                                      {managed && (
                                        <span
                                          className="tree-mark place-mark"
                                          aria-hidden="true"
                                        />
                                      )}
                                      {placeName}
                                    </button>
                                    <PlaceRoster
                                      name={placeName}
                                      participants={getRoster(world, place)}
                                      managed={managed}
                                      placeButtonId={placeButtonId}
                                      worldButtonId={worldButtonId}
                                    />
                                  </li>
                                );
                              })}
                            </ul>
                          ) : (
                            <p className="hint">場はありません。</p>
                          ))}
                      </div>
                    </li>
                  );
                })}
              </ul>
            )}
          </>
        )}
      </div>
    </Tree>
  );
}
