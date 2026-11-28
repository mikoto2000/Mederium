import test from "node:test";
import assert from "node:assert/strict";
import { TauriPlatformAdapter } from "../../.test-build/platform/tauri.js";

const world = {
  id: "11111111-1111-4111-8111-111111111111",
  name: "world",
  markdown: "world",
  revision: 1,
  intervalSeconds: 180,
  memoryTurns: 100,
  compressionPercent: 20,
};
function raw(accepted = 3, applied = 1) {
  return {
    catalog: { world, place: null, agents: [], connections: [], profiles: [] },
    editingCatalog: {
      world,
      place: null,
      agents: [],
      connections: [],
      profiles: [],
    },
    targets: [
      {
        target: `world:${world.id}`,
        acceptedRevision: accepted,
        appliedRevision: applied,
        preview: { kind: "World", value: world },
      },
    ],
    memberships: [],
    editingMemberships: [],
    pending: [],
    lifecycle: "Paused",
    runIntent: false,
    turnNumber: 0,
    waitingMillis: null,
    agents: [],
    timeline: [],
    continuousEnabled: false,
    allowedControls: ["step"],
    realInferenceEnabled: false,
    credentialStorageEnabled: false,
    automaticRunEnabled: false,
  };
}
test("adapter sends both target revisions for rebase and fresh command IDs without retries", async () => {
  const calls = [];
  const adapter = new TauriPlatformAdapter(async (cmd, args) => {
    calls.push({ cmd, args });
    if (cmd === "snapshot") return raw();
  });
  const snapshot = await adapter.snapshot();
  assert.equal(snapshot.simulation.turnNumber, 0);
  await adapter.saveWorld(world);
  await adapter.saveWorld(world);
  const writes = calls.filter((c) => c.cmd === "save_world");
  assert.equal(writes.length, 2);
  assert.equal(writes[0].args.expectedAccepted, 3);
  assert.equal(writes[0].args.expectedApplied, 1);
  assert.notEqual(writes[0].args.commandId, writes[1].args.commandId);
  const rejected = new TauriPlatformAdapter(async (cmd) => {
    if (cmd === "snapshot") return raw();
    calls.push({ cmd });
    throw new Error("offline");
  });
  await rejected.snapshot();
  await assert.rejects(rejected.saveWorld(world));
  assert.equal(calls.filter((c) => c.cmd === "save_world").length, 3);
});
test("an older snapshot response cannot roll back the adapter revision cache", async () => {
  const resolvers = [];
  const writes = [];
  const adapter = new TauriPlatformAdapter((cmd, args) => {
    if (cmd === "snapshot")
      return new Promise((resolve) => resolvers.push(resolve));
    writes.push(args);
    return Promise.resolve();
  });
  const older = adapter.snapshot();
  const latest = adapter.snapshot();
  resolvers[1](raw(5, 5));
  await latest;
  resolvers[0](raw(3, 1));
  await older;
  await adapter.saveWorld({ ...world, revision: 5 });
  assert.equal(writes[0].expectedAccepted, 5);
  assert.equal(writes[0].expectedApplied, 5);
});
