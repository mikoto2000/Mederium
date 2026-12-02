type TimelineEvent = { turnNumber: number; kind: string };

// A disposable player-view projection. Never write these rows back to history.
export function observationTimeline<T extends TimelineEvent>(
  events: readonly T[],
): (T & { lastTurnNumber: number })[] {
  const rows: (T & { lastTurnNumber: number })[] = [];
  for (const event of events) {
    const previous = rows.at(-1);
    if (
      event.kind === "SilenceRecorded" &&
      previous?.kind === "SilenceRecorded" &&
      event.turnNumber === previous.lastTurnNumber + 1
    ) {
      previous.lastTurnNumber = event.turnNumber;
    } else {
      rows.push({ ...event, lastTurnNumber: event.turnNumber });
    }
  }
  return rows;
}
