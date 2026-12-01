import test from "node:test";
import assert from "node:assert/strict";
import { TauriResourceAdapter } from "../../.test-build/platform/resourceTauri.js";

const world = {
  id: "world",
  revision: 1,
  name: "world",
  markdown: "WORLD",
  intervalSeconds: 180,
  memoryTurns: 100,
  compressionPercent: 20,
};
test("G2 service reads and saves without implicit assessment, inference, or legacy budget calls", async () => {
  const calls = [];
  const adapter = new TauriResourceAdapter(
    async (command, args) => {
      calls.push({ command, args });
      return { catalog: { world }, targets: [], memberships: [] };
    },
    () => "new-command",
  );
  await adapter.snapshot();
  await adapter.saveWorld({ ...world, name: "renamed" });
  await adapter.configureWorld("world", 1, {
    mode: "Capped",
    limit: "9007199254740993",
    cycle: "Manual",
    timezone: "UTC",
    alertEnabled: true,
    alertThreshold: 20,
  });
  await adapter.registerResident(
    {
      id: "resident",
      worldId: "world",
      name: "resident",
      markdown: "SOUL",
      revision: 0,
      modelProfileId: null,
    },
    true,
  );
  assert.deepEqual(
    calls.map((c) => c.command),
    ["snapshot", "apply_change", "save_world_tokens", "register_resident"],
  );
  assert.equal(calls[2].args.value.limit, "9007199254740993");
  assert.equal(calls[3].args.assessWhenReady, true);
  for (const forbidden of [
    "grantActivityBudget",
    "saveMoneyPolicy",
    "setInferenceMode",
    "grantMock",
    "readCredential",
    "openDatastore",
    "migrateLegacy",
  ])
    assert.equal(adapter[forbidden], undefined);
});
test("G2 protocol carries the accepted/applied target versions without retrying failures", async () => {
  const calls = [];
  const adapter = new TauriResourceAdapter(
    async (command, args) => {
      calls.push({ command, args });
      if (command === "snapshot")
        return {
          catalog: {},
          targets: [
            {
              target: "world:world",
              acceptedRevision: 3,
              appliedRevision: 1,
              preview: null,
            },
          ],
          memberships: [],
        };
      throw new Error("Conflict");
    },
    () => "same-command",
  );
  await adapter.snapshot();
  await assert.rejects(
    adapter.saveWorld({ ...world, revision: 3 }),
    /Conflict/,
  );
  assert.equal(calls.length, 2);
  assert.deepEqual(calls[1], {
    command: "apply_change",
    args: {
      commandId: "same-command",
      value: { kind: "World", value: { ...world, revision: 3 } },
      expectedAccepted: 3,
      expectedApplied: 1,
    },
  });
});
test("credential transport is binary and zeroed on rejection without a read API", async () => {
  let buffer;
  let decoded;
  const adapter = new TauriResourceAdapter(
    async (command, args) => {
      assert.equal(command, "set_credential");
      buffer = args;
      decoded = JSON.parse(new TextDecoder().decode(args));
      throw new Error("GateClosed");
    },
    () => "credential-command",
  );
  await assert.rejects(
    adapter.setCredential(
      {
        connectionId: "connection",
        connectionRevision: 2,
        credentialRevision: 1,
      },
      "fixed-test-secret",
    ),
    /GateClosed/,
  );
  assert.equal(decoded.secret, "fixed-test-secret");
  assert.equal(decoded.commandId, "credential-command");
  assert.ok(buffer instanceof Uint8Array);
  assert.ok(buffer.every((byte) => byte === 0));
  assert.equal(adapter.readCredential, undefined);
});
