import { useLayoutEffect, useState } from "react";

export type WorldTreeExpansion = {
  expanded: boolean;
  isWorldOpen: (id: string) => boolean;
  toggleExpanded: () => void;
  toggleWorld: (id: string) => void;
};

export function useWorldTreeExpansion({
  worlds,
  currentWorldId,
  visible,
  collapseOnNarrowScreen = false,
}: {
  worlds: readonly { id: string }[] | undefined;
  currentWorldId?: string;
  visible: boolean;
  collapseOnNarrowScreen?: boolean;
}): WorldTreeExpansion {
  const [expanded, setExpanded] = useState<boolean>();
  const [openWorldIds, setOpenWorldIds] = useState<ReadonlySet<string>>();
  useLayoutEffect(() => {
    if (visible && expanded === undefined) {
      setExpanded(
        !(
          collapseOnNarrowScreen &&
          window.matchMedia("(max-width: 680px)").matches
        ),
      );
    }

    if (openWorldIds === undefined) {
      // The garden can display its current world when the list is unavailable.
      if (!visible || !(worlds ? worlds.length : currentWorldId)) return;
      const initialWorldId = worlds
        ? worlds.find(({ id }) => id === currentWorldId)?.id
        : currentWorldId;
      setOpenWorldIds(new Set(initialWorldId ? [initialWorldId] : []));
      return;
    }

    if (!worlds || openWorldIds.size === 0) return;
    const listedIds = new Set(worlds.map(({ id }) => id));
    const remaining = [...openWorldIds].filter((id) => listedIds.has(id));
    if (remaining.length !== openWorldIds.size)
      setOpenWorldIds(new Set(remaining));
  }, [
    collapseOnNarrowScreen,
    currentWorldId,
    expanded,
    openWorldIds,
    visible,
    worlds,
  ]);

  return {
    expanded: expanded ?? true,
    isWorldOpen: (id) => openWorldIds?.has(id) ?? false,
    toggleExpanded: () => setExpanded((value) => !(value ?? true)),
    toggleWorld: (id) =>
      setOpenWorldIds((previous) => {
        const next = new Set(previous);
        if (next.has(id)) next.delete(id);
        else next.add(id);
        return next;
      }),
  };
}
