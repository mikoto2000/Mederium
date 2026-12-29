import { useCallback, useLayoutEffect, useRef, useState } from "react";
import type { RefObject } from "react";
import type {
  ObservationHistoryDestination,
  ObservationPage,
  PublishedEvent,
  ResourceApplicationService,
  Snapshot,
} from "./resourceApplication.js";

const HISTORY_LIMIT = 150;
const FOLLOW_DISTANCE = 32;

type Anchor = {
  rowId: string;
  theme: boolean;
  offset: number;
};

type Reading = {
  events: PublishedEvent[];
  themes: Snapshot["themes"];
  themesOmitted: boolean;
  knownThemeIds: Set<string>;
  latestAtStart: string | undefined;
  hadOlder: boolean;
  hasOlder: boolean;
  contextKey?: string;
};

export type ObservationReadingSession = {
  reading: Reading | null;
  anchor: Anchor | null;
  pending: Promise<ObservationPage> | null;
};

function compareSequence(a: string, b: string) {
  return a.length - b.length || (a === b ? 0 : a < b ? -1 : 1);
}

function scrollGeometry(log: HTMLDivElement) {
  return `${log.clientWidth}:${log.clientHeight}:${log.scrollHeight}`;
}

function readAnchor(log: HTMLDivElement): Anchor | null {
  const viewport = log.getBoundingClientRect();
  for (const row of log.querySelectorAll<HTMLElement>(
    "article[data-sequence], article[data-theme-id]",
  )) {
    const box = row.getBoundingClientRect();
    if (box.top >= viewport.bottom) break;
    if (box.bottom > viewport.top) {
      return {
        rowId: row.dataset.sequence ?? row.dataset.themeId!,
        theme: row.dataset.themeId !== undefined,
        offset: box.top - viewport.top,
      };
    }
  }
  return null;
}

function rowForAnchor(log: HTMLDivElement, anchor: Anchor) {
  for (const row of log.querySelectorAll<HTMLElement>(
    "article[data-sequence], article[data-theme-id]",
  )) {
    const { sequence, lastSequence, themeId } = row.dataset;
    const matches = anchor.theme
      ? themeId === anchor.rowId
      : sequence !== undefined &&
        lastSequence !== undefined &&
        compareSequence(sequence, anchor.rowId) <= 0 &&
        compareSequence(lastSequence, anchor.rowId) >= 0;
    if (matches) return row;
  }
}

function anchorScrollTop(log: HTMLDivElement, anchor: Anchor) {
  const row = rowForAnchor(log, anchor);
  if (!row) return log.scrollTop;
  const box = row.getBoundingClientRect();
  // A row may become shorter when the window is widened.
  const offset = Math.max(anchor.offset, 1 - box.height);
  return log.scrollTop + box.top - log.getBoundingClientRect().top - offset;
}

export function useObservationReading(
  snapshot: Snapshot,
  loadHistory: ResourceApplicationService["observationHistory"] | undefined,
  sharedSession?: RefObject<ObservationReadingSession>,
) {
  const history = useRef<HTMLDivElement>(null);
  const [session] = useState<ObservationReadingSession>(
    () =>
      sharedSession?.current ?? { reading: null, anchor: null, pending: null },
  );
  const [reading, setReading] = useState(() => session.reading);
  const [loading, setLoading] = useState(() => session.pending !== null);
  const [message, setMessage] = useState("");
  const mounted = useRef(false);
  const alignedGeometry = useRef("");
  const adjustedTop = useRef<number | null>(null);
  const focusContext = useRef(false);

  const events = reading?.events ?? snapshot.timeline;
  const themes = reading?.themes ?? snapshot.themes;
  const themesOmitted = reading?.themesOmitted ?? snapshot.themesOmitted;
  const hasOlder = reading?.hasOlder ?? snapshot.timelineHasOlder;
  const worldId = snapshot.catalog.world?.id;
  const placeId = snapshot.catalog.place?.id;
  const latest = snapshot.timeline.at(-1)?.sequenceKey;
  const unread =
    !!reading &&
    ((latest !== undefined &&
      (reading.latestAtStart === undefined ||
        compareSequence(latest, reading.latestAtStart) > 0)) ||
      snapshot.themes.some(({ id }) => !reading.knownThemeIds.has(id)));

  function enterReading(log: HTMLDivElement) {
    if (session.reading) return session.reading;
    const frozen: Reading = {
      events: snapshot.timeline,
      themes: snapshot.themes,
      themesOmitted: snapshot.themesOmitted,
      knownThemeIds: new Set(snapshot.themes.map(({ id }) => id)),
      latestAtStart: latest,
      hadOlder: snapshot.timelineHasOlder,
      hasOlder: snapshot.timelineHasOlder,
    };
    session.reading = frozen;
    session.anchor = readAnchor(log);
    setReading(frozen);
    return frozen;
  }

  function showContext(
    destination: ObservationHistoryDestination,
    page: ObservationPage,
  ) {
    if (
      !mounted.current ||
      (sharedSession && sharedSession.current !== session) ||
      destination.worldId !== worldId ||
      destination.placeId !== placeId ||
      !page.events.some(
        ({ sequenceKey }) => sequenceKey === destination.sequenceKey,
      )
    )
      return false;
    const context: Reading = {
      events: page.events,
      themes: [],
      themesOmitted: false,
      knownThemeIds: new Set(snapshot.themes.map(({ id }) => id)),
      latestAtStart: latest,
      hadOlder: false,
      hasOlder: false,
      contextKey: destination.sequenceKey,
    };
    session.reading = context;
    session.anchor = {
      rowId: destination.sequenceKey,
      theme: false,
      offset: 0,
    };
    focusContext.current = true;
    setReading(context);
    setMessage("");
    return true;
  }

  function followLatest() {
    focusContext.current = false;
    session.reading = null;
    session.anchor = null;
    setReading(null);
    setMessage("");
  }

  function onScroll(log: HTMLDivElement) {
    // The browser can clamp scrollTop before ResizeObserver delivers the size change.
    if (scrollGeometry(log) !== alignedGeometry.current) {
      align();
      return;
    }
    if (adjustedTop.current !== null) {
      if (Math.abs(adjustedTop.current - log.scrollTop) <= 0.5) return;
      adjustedTop.current = null;
    }
    const atBottom =
      log.scrollHeight - log.scrollTop - log.clientHeight < FOLLOW_DISTANCE;
    const frozen = session.reading;
    if (!frozen) {
      if (!atBottom) enterReading(log);
      return;
    }
    if (atBottom && !frozen.contextKey) {
      const newestVisible = frozen.events.at(-1)?.sequenceKey;
      const reachesLatest =
        newestVisible === undefined
          ? snapshot.timeline.length === 0
          : snapshot.timeline.some(
              (event) => event.sequenceKey === newestVisible,
            );
      if (reachesLatest) {
        followLatest();
        return;
      }
    }
    session.anchor = readAnchor(log);
  }

  const align = useCallback(() => {
    const log = history.current;
    if (!log) return;
    const geometry = scrollGeometry(log);
    const layoutChanged = geometry !== alignedGeometry.current;
    alignedGeometry.current = geometry;
    const requested = session.reading
      ? session.anchor && anchorScrollTop(log, session.anchor)
      : log.scrollHeight;
    if (requested !== null) {
      const top = Math.max(
        0,
        Math.min(requested, log.scrollHeight - log.clientHeight),
      );
      if (Math.abs(log.scrollTop - top) > 0.5) {
        log.scrollTop = top;
        adjustedTop.current = log.scrollTop;
        return;
      }
    }
    // A resize may already have clamped the scroll position to the target.
    if (layoutChanged) adjustedTop.current = log.scrollTop;
  }, [session]);

  useLayoutEffect(align, [
    align,
    events,
    themes,
    themesOmitted,
    loading,
    message,
  ]);
  useLayoutEffect(() => {
    const log = history.current;
    if (!log || !focusContext.current || !reading?.contextKey) return;
    focusContext.current = false;
    rowForAnchor(log, {
      rowId: reading.contextKey,
      theme: false,
      offset: 0,
    })?.focus({ preventScroll: true });
  }, [reading]);
  useLayoutEffect(() => {
    const log = history.current;
    if (!log) return;
    mounted.current = true;
    const resize = new ResizeObserver(align);
    resize.observe(log);
    const pending = session.pending;
    if (pending) {
      // The previous tab instance discards its response. Keep its slot occupied
      // until the request settles, even when the observation screen is reopened.
      const settled = () => {
        if (mounted.current) setLoading(session.pending !== null);
      };
      void pending.then(settled, settled);
    }
    return () => {
      mounted.current = false;
      resize.disconnect();
    };
  }, [align, session]);

  async function loadOlder() {
    const log = history.current;
    if (
      !log ||
      !loadHistory ||
      !worldId ||
      !placeId ||
      session.pending ||
      !hasOlder
    )
      return;
    const frozen = enterReading(log);
    const before = frozen.events[0]?.sequenceKey;
    if (!before) return;

    const request = Promise.resolve().then(() =>
      loadHistory(worldId, placeId, before),
    );
    const isCurrent = () =>
      mounted.current &&
      session.pending === request &&
      session.reading === frozen &&
      (!sharedSession || sharedSession.current === session);
    session.pending = request;
    setLoading(true);
    setMessage("");
    try {
      const page = await request;
      if (!isCurrent()) return;
      const seen = new Set<string>();
      const preceding = page.events.filter(({ sequenceKey }) => {
        if (compareSequence(sequenceKey, before) >= 0 || seen.has(sequenceKey))
          return false;
        seen.add(sequenceKey);
        return true;
      });
      if (page.hasOlder && preceding.length === 0)
        throw new Error("No earlier event in page");

      session.anchor = readAnchor(log) ?? session.anchor;
      const anchor = session.anchor;
      const combined = [...preceding, ...frozen.events];
      const retained = combined.slice(0, HISTORY_LIMIT);
      if (
        anchor &&
        !anchor.theme &&
        combined.findIndex((event) => event.sequenceKey === anchor.rowId) >=
          HISTORY_LIMIT
      ) {
        setMessage("ログを上へ移動すると続きを読み込めます。");
        return;
      }
      const extended = {
        ...frozen,
        events: retained,
        hasOlder: page.hasOlder,
      };
      session.reading = extended;
      setReading(extended);
      if (!page.hasOlder) setMessage("最初の会話まで表示しました。");
    } catch {
      if (isCurrent())
        setMessage(
          "以前の会話を読み込めませんでした。もう一度お試しください。",
        );
    } finally {
      if (session.pending === request) {
        session.pending = null;
        if (mounted.current) setLoading(false);
      }
    }
  }

  return {
    history,
    reading: reading !== null,
    contextKey: reading?.contextKey,
    showContext,
    events,
    themes,
    themesOmitted,
    unread,
    showOlder:
      !!loadHistory && !!(reading?.hadOlder ?? snapshot.timelineHasOlder),
    canLoad: !!hasOlder && !loading && !!worldId && !!placeId,
    message: loading && reading ? "読み込み中…" : message,
    onScroll,
    followLatest,
    loadOlder,
  };
}
