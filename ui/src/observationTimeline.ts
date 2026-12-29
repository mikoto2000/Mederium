type TimelineEvent = { turnNumber: number; kind: string; sequenceKey: string };
type TimelineRow<T> = T & { lastTurnNumber: number; lastSequenceKey: string };

const kinds: Record<string, string> = {
  UtterancePublished: "会話",
  ThemeIntroduced: "話題の種",
  SceneIntroduced: "情景",
  AgentJoined: "参加",
  AgentLeft: "退出",
  SilenceRecorded: "静かな時間",
  ActivityChanged: "行動",
};

export function observationKindLabel(kind: string) {
  return kinds[kind] ?? "出来事";
}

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
