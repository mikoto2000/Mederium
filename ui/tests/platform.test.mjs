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
test("historical execution lookup is a single metadata read", async () => {
  const calls = [];
  const adapter = new TauriPlatformAdapter(async (cmd, args) => {
    calls.push({ cmd, args });
    return null;
  });
  assert.equal(await adapter.accountingExecution("old-execution"), null);
  assert.deepEqual(calls, [
    { cmd: "accounting_execution", args: { executionId: "old-execution" } },
  ]);
});
test("manual reconciliation sends only confirmed exact numeric facts once", async () => {
  const calls = [];
  const adapter = new TauriPlatformAdapter(async (cmd, args) => {
    calls.push({ cmd, args });
  });
  const value = {
    executionId: "e",
    expectedRevision: 2,
    source: "BillingRecord",
    requests: null,
    tokens: null,
    money: "9007199.254740993",
  };
  await adapter.reconcileExecution(value);
  assert.equal(calls.length, 1);
  assert.equal(calls[0].cmd, "reconcile_execution");
  assert.deepEqual(calls[0].args.value, value);
});
test("mode selection only saves a native revision without starting or retrying", async () => {
  const calls = [];
  const adapter = new TauriPlatformAdapter(async (cmd, args) => {
    calls.push({ cmd, args });
  });
  await adapter.setInferenceMode("Native", 4);
  assert.equal(calls.length, 1);
  assert.equal(calls[0].cmd, "set_inference_mode");
  assert.equal(calls[0].args.mode, "Native");
  assert.equal(calls[0].args.expectedRevision, 4);
  assert.match(calls[0].args.commandId, /^[0-9a-f-]{36}$/);
});
test("credential writes use raw native revision envelopes and clear their byte buffer without retry", async () => {
  const target = {
    connectionId: "c",
    connectionRevision: 2,
    credentialRevision: 3,
  };
  const seen = [];
  const buffers = [];
  const adapter = new TauriPlatformAdapter(async (cmd, args) => {
    assert.ok(args instanceof Uint8Array);
    buffers.push(args);
    seen.push({ cmd, value: JSON.parse(new TextDecoder().decode(args)) });
    return { revision: 4, replayed: false, cleanupPending: false };
  });
  await adapter.setCredential(target, "DUMMY-UI-KEY");
  await adapter.deleteCredential(target);
  assert.deepEqual(
    seen.map((x) => x.cmd),
    ["set_credential", "delete_credential"],
  );
  assert.equal(seen[0].value.secret, "DUMMY-UI-KEY");
  assert.equal(seen[0].value.connectionRevision, 2);
  assert.equal(seen[0].value.credentialRevision, 3);
  assert.match(seen[0].value.commandId, /^[0-9a-f-]{36}$/);
  assert.equal(Object.hasOwn(seen[1].value, "secret"), false);
  assert.ok(buffers.every((bytes) => bytes.every((byte) => byte === 0)));
  let attempts = 0;
  let rejectedBuffer;
  const failing = new TauriPlatformAdapter(async (_cmd, args) => {
    attempts++;
    rejectedBuffer = args;
    throw "CredentialUnavailable";
  });
  await assert.rejects(failing.setCredential(target, "DUMMY-UI-KEY"));
  assert.equal(attempts, 1);
  assert.ok(rejectedBuffer.every((byte) => byte === 0));
});
test("connection test sends only native owner IDs and review handle, without HTTP payload or retry", async () => {
  const calls = [];
  const adapter = new TauriPlatformAdapter(async (cmd, args) => {
    calls.push({ cmd, args });
    return {};
  });
  await adapter.reviewConnectionTest("world", "profile");
  await adapter.approveConnectionTest("native-review");
  await adapter.cancelConnectionTest();
  assert.deepEqual(calls[0], {
    cmd: "review_connection_test",
    args: { worldId: "world", profileId: "profile" },
  });
  assert.equal(calls[1].cmd, "approve_connection_test");
  assert.deepEqual(Object.keys(calls[1].args).sort(), [
    "commandId",
    "reviewId",
  ]);
  assert.equal(calls[2].cmd, "cancel_connection_test");
});
test("connection test budget uses a separate management target and string capacity", async () => {
  const calls = [];
  const adapter = new TauriPlatformAdapter(async (cmd, args) => {
    calls.push({ cmd, args });
  });
  const value = {
    id: "world",
    accountId: "account",
    unit: "requests",
    refill: "manual",
    capacity: "9007199254740993",
    timezone: "UTC",
    newAccount: true,
    revision: 0,
  };
  await adapter.saveConnectionTestBudget(value);
  assert.equal(calls[0].cmd, "save_connection_test_budget");
  assert.deepEqual(calls[0].args.value, value);
  assert.equal(calls[0].args.expectedAccepted, 0);
  assert.equal(calls[0].args.expectedApplied, 0);
});
test("model contract saves native revisions and exact decimal metadata once", async () => {
  const calls = [];
  const value = {
    id: "profile",
    profileRevision: 3,
    connectionRevision: 2,
    revision: 5,
    spec: {
      pricing: { kind: "FixedRequest", moneyPerRequest: "9007199.254740993" },
    },
  };
  const adapter = new TauriPlatformAdapter(async (cmd, args) => {
    calls.push({ cmd, args });
  });
  await adapter.saveModelContract(value);
  assert.equal(calls.length, 1);
  assert.equal(calls[0].cmd, "save_model_contract");
  assert.deepEqual(calls[0].args.value, value);
  assert.match(calls[0].args.commandId, /^[0-9a-f-]{36}$/);
  let attempts = 0;
  const rejected = new TauriPlatformAdapter(async () => {
    attempts++;
    throw "Conflict";
  });
  await assert.rejects(rejected.saveModelContract(value));
  assert.equal(attempts, 1);
});

test("route consent passes native handles and explicit plaintext choice without route injection or retry", async () => {
  const calls = [];
  const adapter = new TauriPlatformAdapter(async (cmd, args) => {
    calls.push({ cmd, args });
    return { reviewId: "native-review" };
  });
  await adapter.reviewConnectionRoute("connection", 3, null);
  await adapter.approveConnectionRoute("native-review", "BodyOnly");
  assert.equal(calls[0].cmd, "review_connection_route");
  assert.deepEqual(calls[0].args, {
    connectionId: "connection",
    connectionRevision: 3,
    interface: null,
  });
  assert.equal(calls[1].cmd, "approve_connection_route");
  assert.equal(calls[1].args.reviewId, "native-review");
  assert.equal(calls[1].args.plaintext, "BodyOnly");
  assert.match(calls[1].args.commandId, /^[0-9a-f-]{36}$/);
  assert.equal(Object.hasOwn(calls[1].args, "addresses"), false);
  const rejected = new TauriPlatformAdapter(async () => {
    throw "GateClosed";
  });
  await assert.rejects(
    rejected.approveConnectionRoute("native-review", "BodyOnly"),
  );
});

test("application timezone saves through its own revision target", async () => {
  const writes = [];
  const adapter = new TauriPlatformAdapter(async (cmd, args) => {
    if (cmd === "snapshot") {
      const value = raw();
      value.targets.push({
        target: `budget-timezone:${world.id}`,
        acceptedRevision: 3,
        appliedRevision: 1,
        preview: null,
      });
      return value;
    }
    writes.push({ cmd, args });
  });
  await adapter.snapshot();
  await adapter.saveBudgetTimezone({
    id: world.id,
    timezone: "Asia/Tokyo",
    revision: 1,
  });
  assert.equal(writes[0].cmd, "save_budget_timezone");
  assert.equal(writes[0].args.expectedAccepted, 3);
  assert.equal(writes[0].args.expectedApplied, 1);
  assert.equal(writes[0].args.value.timezone, "Asia/Tokyo");
});

test("clock confirmation sends the native review revision and observed instant once", async () => {
  const writes = [];
  const adapter = new TauriPlatformAdapter(async (cmd, args) => {
    writes.push({ cmd, args });
  });
  await adapter.confirmBudgetClock(12, 172800000);
  assert.equal(writes.length, 1);
  assert.equal(writes[0].cmd, "confirm_budget_clock");
  assert.equal(writes[0].args.expectedRevision, 12);
  assert.equal(writes[0].args.approvedUtcMs, 172800000);
});
test("budget edits keep decimal strings and command target revisions without retry", async () => {
  const writes = [];
  const adapter = new TauriPlatformAdapter(async (cmd, args) => {
    if (cmd === "snapshot") {
      const v = raw();
      v.targets.push({
        target: `activity-budget:${world.id}`,
        acceptedRevision: 4,
        appliedRevision: 2,
        preview: null,
      });
      return v;
    }
    writes.push({ cmd, args });
  });
  await adapter.snapshot();
  const value = {
    id: world.id,
    accountId: world.id,
    unit: "money",
    refill: "manual",
    capacity: "9223372036.854775807",
    timezone: "UTC",
    newAccount: false,
    revision: 2,
  };
  await adapter.saveActivityBudget(value);
  assert.equal(writes[0].cmd, "save_activity_budget");
  assert.equal(writes[0].args.value.capacity, "9223372036.854775807");
  assert.equal(writes[0].args.expectedAccepted, 4);
  assert.equal(writes[0].args.expectedApplied, 2);
  await adapter.saveGlobalBudget({
    id: world.id,
    revision: 0,
    appDaily: "0.000000001",
  });
  assert.equal(writes[1].cmd, "save_global_budget");
  assert.equal(writes[1].args.value.appDaily, "0.000000001");
  await adapter.grantActivityBudget({
    id: world.id,
    unit: "requests",
    amount: "9007199254740993",
    revision: 0,
  });
  assert.equal(writes[2].cmd, "grant_activity_budget");
  assert.equal(writes[2].args.value.amount, "9007199254740993");
  assert.equal(new Set(writes.map((v) => v.args.commandId)).size, 3);
});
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

test("explicit count consent sends one new command without a renderer count or body", async () => {
  const calls = [];
  const adapter = new TauriPlatformAdapter(async (cmd, args) => {
    calls.push({ cmd, args });
    return {};
  });
  await adapter.reviewConnectionTest("world", "profile", true);
  assert.equal(calls.length, 1);
  assert.equal(calls[0].cmd, "review_connection_test");
  assert.match(calls[0].args.countingCommandId, /^[0-9a-f-]{36}$/);
  assert.deepEqual(Object.keys(calls[0].args).sort(), [
    "countingCommandId",
    "profileId",
    "worldId",
  ]);
});

test("memory recovery uses native metadata handles without a payload, token count or retry", async () => {
  const calls = [];
  const adapter = new TauriPlatformAdapter(async (cmd, args) => {
    calls.push({ cmd, args });
    return { reviewId: "r", generation: 2 };
  });
  await adapter.reviewMemoryRecovery("job", {
    action: "Continue",
    maxSteps: 8,
  });
  await adapter.approveMemoryRecovery("r");
  assert.deepEqual(calls[0], {
    cmd: "review_memory_recovery",
    args: { jobId: "job", choice: { action: "Continue", maxSteps: 8 } },
  });
  assert.equal(calls[1].cmd, "approve_memory_recovery");
  assert.equal(calls[1].args.reviewId, "r");
  assert.deepEqual(Object.keys(calls[1].args).sort(), [
    "commandId",
    "reviewId",
  ]);
  assert.match(calls[1].args.commandId, /^[0-9a-f-]{36}$/);
  assert.equal(calls.length, 2);
});
