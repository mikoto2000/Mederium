import type { SimulationSnapshot } from "./application.js";

type Event = SimulationSnapshot["timeline"][number];
type DisplayEvent = Event & { lastTurnNumber: number };

// A disposable player-view projection. Never write these rows back to history.
export function observationTimeline(events: readonly Event[]): DisplayEvent[] {
  const rows: DisplayEvent[] = [];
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
