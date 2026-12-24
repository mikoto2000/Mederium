type TimelineEvent = { turnNumber: number; kind: string; sequenceKey: string };
type TimelineRow<T> = T & { lastTurnNumber: number; lastSequenceKey: string };

// A disposable player-view projection. Never write these rows back to history.
export function observationTimeline<T extends TimelineEvent>(
  events: readonly T[],
): TimelineRow<T>[] {
  const rows: TimelineRow<T>[] = [];
  for (const event of events) {
    const previous = rows.at(-1);
    if (
      event.kind === "SilenceRecorded" &&
      previous?.kind === "SilenceRecorded" &&
      event.turnNumber === previous.lastTurnNumber + 1
    ) {
      previous.lastTurnNumber = event.turnNumber;
      previous.lastSequenceKey = event.sequenceKey;
    } else {
      rows.push({
        ...event,
        lastTurnNumber: event.turnNumber,
        lastSequenceKey: event.sequenceKey,
      });
    }
  }
  return rows;
}
