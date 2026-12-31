import { useId, useLayoutEffect, useRef, useState } from "react";
import type {
  ObservationParticipant,
  ObservationPlace,
  ObservationWorld,
  Snapshot,
} from "./resourceApplication.js";
import { AgentAvatar } from "./AgentAvatar.js";

const avatarSlot = 26;
const emptyRoster: ObservationParticipant[] = [];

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
  catalogIcons,
  placeButtonId,
  worldButtonId,
}: {
  name: string;
  participants: ObservationParticipant[];
  catalogIcons?: ReadonlyMap<string, string | null | undefined>;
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
  const badgeWidth = 36 + 8 * (String(participants.length).length - 1);
  const capacity = Math.floor(width / avatarSlot);
  const visible =
    participants.length <= capacity
      ? participants.length
      : Math.max(0, Math.floor((width - badgeWidth) / avatarSlot));
  const omitted = participants.length - visible;
  const hasOverflow = omitted > 0;
  // Keep a focused disclosure mounted until focus can move to a surviving control.
  const showDisclosure = hasOverflow || overflowFocused;
  const showRoster = participants.length > 0 || showDisclosure;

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
    if (hasOverflow) return;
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
  }, [hasOverflow, overflowFocused, placeButtonId, worldButtonId]);

  useLayoutEffect(() => {
    const popover = panel.current;
    const button = trigger.current;
    if (!open || !showDisclosure || !popover || !button) return;
    popover.showPopover();
    const align = () => {
      const anchor = button.getBoundingClientRect();
      const { width, height } = popover.getBoundingClientRect();
      const top =
        anchor.bottom + height <= window.innerHeight - 8
          ? anchor.bottom - 1
          : Math.max(8, anchor.top - height + 1);
      popover.style.top = `${top}px`;
      popover.style.left = `${Math.max(8, Math.min(anchor.right - width, window.innerWidth - width - 8))}px`;
    };
    const escape = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented) return;
      const modalOpen = document.querySelector("dialog:modal");
      if (!modalOpen && popover.contains(document.activeElement))
        button.focus();
      setOpen(false);
      if (!modalOpen) event.preventDefault();
    };
    align();
    const resize = new ResizeObserver(align);
    resize.observe(popover);
    window.addEventListener("scroll", align, true);
    window.addEventListener("resize", align);
    window.addEventListener("keydown", escape);
    return () => {
      popover.hidePopover();
      resize.disconnect();
      window.removeEventListener("scroll", align, true);
      window.removeEventListener("resize", align);
      window.removeEventListener("keydown", escape);
    };
  }, [open, showDisclosure]);

  if (!showRoster) return null;
  const labels = distinctLabels(participants);

  const avatar = (participant: ObservationParticipant) => (
    <AgentAvatar
      name={participant.name}
      iconDataUrl={participant.iconDataUrl ?? catalogIcons?.get(participant.id)}
    />
  );

  return (
    <div className="observation-roster" ref={roster}>
      {participants.slice(0, visible).map((participant, index) => {
        const label = labels[index];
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
            aria-label={`${name}の在席者を全員表示（ほか${omitted}人）`}
            aria-expanded={open}
            aria-controls={panelId}
            onFocus={() => setOpen(true)}
            onClick={() => setOpen(true)}
          >
            +{omitted}
          </button>
          <div
            className="observation-roster-popover"
            id={panelId}
            ref={panel}
            role="region"
            aria-label={`${name}の在席者一覧`}
            tabIndex={0}
            popover="manual"
          >
            {open && (
              <ul>
                {participants.map((participant, index) => (
                  <li key={participant.id}>
                    {avatar(participant)}
                    <span>{labels[index]}</span>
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

export function ObservationWorldTree({
  worlds,
  catalog,
  locked,
  onSelect,
}: {
  worlds: ObservationWorld[];
  catalog: Snapshot["catalog"];
  locked: boolean;
  onSelect: (world: ObservationWorld, place: ObservationPlace) => void;
}) {
  const listId = useId();
  const [expanded, setExpanded] = useState(
    () => !window.matchMedia("(max-width: 680px)").matches,
  );
  const [worldExpansion, setWorldExpansion] = useState(
    () => new Map<string, boolean>(),
  );
  const catalogIcons = new Map(
    catalog.agents.map(({ id, iconDataUrl }) => [id, iconDataUrl]),
  );
  const worldLabels = expanded ? distinctLabels(worlds) : [];

  return (
    <section className="observation-world-tree" aria-label="世界と場">
      <button
        type="button"
        className="observation-tree-toggle"
        aria-label={expanded ? "世界と場を閉じる" : "世界と場を開く"}
        aria-expanded={expanded}
        aria-controls={listId}
        onClick={() => setExpanded(!expanded)}
      >
        <span aria-hidden="true">{expanded ? "«" : "»"}</span>
        {expanded && " 世界と場"}
      </button>
      <div className="observation-tree-scroll" id={listId} hidden={!expanded}>
        {expanded && (
          <>
            {locked && (
              <p className="hint">観察を停止すると場を切り替えられます。</p>
            )}
            <ul>
              {worlds.map((world, index) => {
                const currentWorld = world.id === catalog.world?.id;
                const open = worldExpansion.get(world.id) ?? currentWorld;
                const placesId = `${listId}-${index}`;
                const worldButtonId = `${placesId}-toggle`;
                const placeLabels = open ? distinctLabels(world.places) : [];
                return (
                  <li key={world.id}>
                    <button
                      type="button"
                      id={worldButtonId}
                      className="observation-tree-world"
                      aria-expanded={open}
                      aria-controls={placesId}
                      onClick={() =>
                        setWorldExpansion((previous) =>
                          new Map(previous).set(world.id, !open),
                        )
                      }
                    >
                      <span aria-hidden="true">{open ? "▾" : "▸"} </span>
                      {worldLabels[index]}
                    </button>
                    <div id={placesId} hidden={!open}>
                      {open &&
                        (world.places.length > 0 ? (
                          <ul className="observation-tree-places">
                            {world.places.map((place, placeIndex) => {
                              const name = placeLabels[placeIndex];
                              const placeButtonId = `${placesId}-place-${placeIndex}`;
                              const current =
                                currentWorld && place.id === catalog.place?.id;
                              return (
                                <li key={place.id}>
                                  <button
                                    type="button"
                                    id={placeButtonId}
                                    className="observation-tree-place"
                                    aria-current={
                                      current ? "location" : undefined
                                    }
                                    disabled={!current && locked}
                                    onClick={() => {
                                      if (!current && !locked)
                                        onSelect(world, place);
                                    }}
                                  >
                                    {name}
                                  </button>
                                  <PlaceRoster
                                    name={name}
                                    participants={
                                      place.participants ?? emptyRoster
                                    }
                                    catalogIcons={
                                      currentWorld ? catalogIcons : undefined
                                    }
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
          </>
        )}
      </div>
    </section>
  );
}
