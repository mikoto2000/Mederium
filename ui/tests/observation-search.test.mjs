import assert from "node:assert/strict";
import test from "node:test";
import { TauriResourceAdapter } from "../../.test-build/platform/resourceTauri.js";

test("observation search and context send exact scoped cursors without a write context", async () => {
  const calls = [];
  const adapter = new TauriResourceAdapter(async (command, args) => {
    calls.push({ command, args });
    return { events: [] };
  });
  const scope = { worldId: "world", placeId: "place" };
  const criteria = {
    keyword: "お茶%_",
    agentId: "resident",
    firstTurn: "1",
    lastTurn: "4",
  };
  const key = "9007199254740993";
  await adapter.searchObservationHistory(scope, criteria, key);
  await adapter.observationContext({ ...scope, sequenceKey: key });
  assert.deepEqual(calls, [
    {
      command: "search_observation_history",
      args: { ...scope, criteria, beforeSequence: key },
    },
    { command: "observation_context", args: { ...scope, sequenceKey: key } },
  ]);
});
