import test from "node:test";
import assert from "node:assert/strict";
import { TauriResourceAdapter } from "../../.test-build/platform/resourceTauri.js";

test("local evaluation delegates only fixed start, status and stop operations", async () => {
  const calls = [];
  const adapter = new TauriResourceAdapter(async (...args) => calls.push(args));
  await adapter.localEvaluationStatus();
  await adapter.startLocalEvaluation();
  await adapter.stopLocalEvaluation();
  assert.deepEqual(calls, [
    ["local_evaluation_status", {}],
    ["start_local_evaluation", {}],
    ["stop_local_evaluation", {}],
  ]);
});

const world = {
  id: "world",
  revision: 1,
  name: "world",
  markdown: "WORLD",
  intervalSeconds: 180,
};
test("known usage repair sends only immutable execution and usage revision once", async () => {
  const calls = [];
  const adapter = new TauriResourceAdapter(async (command, args) =>
    calls.push({ command, args }),
  );
  await adapter.repairKnownUsage("execution", 3);
  assert.deepEqual(calls, [
    {
      command: "repair_known_usage",
      args: { executionId: "execution", usageRevision: 3 },
    },
  ]);
});
test("renderer network intents carry the native epoch and Stop requires a fresh snapshot", async () => {
  const calls = [];
  const context = { sessionId: "native-session", epoch: "9007199254740993" };
  const adapter = new TauriResourceAdapter(
    async (command, args) => {
      calls.push({ command, args });
      return command === "snapshot"
        ? { operationContext: context, targets: [], memberships: [] }
        : undefined;
    },
    () => "request",
  );
  await assert.rejects(
    () => adapter.assessStamina("resident"),
    (error) => error === "GateClosed",
  );
  assert.equal(calls.length, 0);
  await adapter.snapshot();
  await adapter.assessStamina("resident");
  assert.deepEqual(calls[1].args.operationContext, context);
  await adapter.control("Stop");
  await assert.rejects(
    () => adapter.assessStamina("resident"),
    (error) => error === "GateClosed",
  );
  assert.equal(calls.length, 3);
  await adapter.snapshot();
  await adapter.listConnectionModels("connection", 1);
  assert.deepEqual(calls.at(-1).args.operationContext, context);
});
test("a pre-Stop snapshot response cannot restore an old renderer context", async () => {
  let release;
  const calls = [];
  const adapter = new TauriResourceAdapter(
    async (command, args) => {
      calls.push({ command, args });
      if (command === "snapshot")
        return new Promise((resolve) => {
          release = resolve;
        });
    },
    () => "request",
  );
  const read = adapter.snapshot();
  await adapter.control("Stop");
  release({
    operationContext: { sessionId: "old", epoch: "0" },
    targets: [],
    memberships: [],
  });
  await read;
  await assert.rejects(
    () => adapter.assessStamina("resident"),
    (error) => error === "GateClosed",
  );
  assert.equal(calls.length, 2);
});
test("G2 service reads and saves without implicit assessment, inference, or legacy budget calls", async () => {
  const calls = [];
  const adapter = new TauriResourceAdapter(
    async (command, args) => {
      calls.push({ command, args });
      return {
        catalog: { world },
        targets: [],
        memberships: [],
        operationContext: { sessionId: "native", epoch: "0" },
      };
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
  const registration = {
    commandId: "registration-command",
    value: {
      id: "resident",
      worldId: "world",
      name: "resident",
      markdown: "SOUL",
      revision: 0,
      modelProfileId: null,
    },
    assessWhenReady: true,
    assessMemoryTraits: true,
  };
  const review = await adapter.reviewResidentRegistration(registration);
  await adapter.registerResident(registration, {
    ...review,
    confirmation: "review",
  });
  await adapter.registerResident(registration, {
    ...review,
    confirmation: "review",
  });
  assert.deepEqual(
    calls.map((c) => c.command),
    [
      "snapshot",
      "apply_change",
      "save_world_tokens",
      "review_resident_registration",
      "register_resident",
      "register_resident",
    ],
  );
  assert.equal(calls[2].args.value.limit, "9007199254740993");
  assert.equal(calls[4].args.assessWhenReady, true);
  assert.equal(calls[4].args.assessMemoryTraits, true);
  assert.equal(calls[4].args.confirmation, "review");
  assert.equal(calls[4].args.commandId, "registration-command");
  assert.deepEqual(calls[4].args, calls[5].args);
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
          catalog: { world },
          operationContext: { sessionId: "native", epoch: "0" },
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
      worldScope: {
        worldId: "world",
        operationContext: { sessionId: "native", epoch: "0" },
      },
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

test("world vigor configuration is a single native command without a renderer calculation", async () => {
  const calls = [];
  const adapter = new TauriResourceAdapter(
    async (command, args) => {
      calls.push({ command, args });
    },
    () => "vigor-command",
  );
  await adapter.configureWorldVigor("world", 7, "Lively");
  assert.deepEqual(calls, [
    {
      command: "save_world_vigor",
      args: {
        commandId: "vigor-command",
        worldId: "world",
        revision: 7,
        value: "Lively",
      },
    },
  ]);
});

test("acknowledging a budget alert sends only its native receipt key without stopping or rearming", async () => {
  const calls = [];
  const adapter = new TauriResourceAdapter(async (command, args) => {
    calls.push({ command, args });
  });
  await adapter.dismissBudgetAlert("world", "period", 9);
  assert.deepEqual(calls, [
    {
      command: "dismiss_budget_alert",
      args: { worldId: "world", periodId: "period", alertRevision: 9 },
    },
  ]);
});
test("memory trait approval sends one dedicated request with the approved revisions", async () => {
  const calls = [];
  const context = { sessionId: "native-session", epoch: "1" };
  const consent = {
    assessmentRevision: "native-revision-of-confirmed-assessment",
    priorUnknownExecutionId: "old-unknown",
  };
  const adapter = new TauriResourceAdapter(async (command, args) => {
    calls.push({ command, args });
    if (command === "snapshot")
      return { operationContext: context, targets: [], memberships: [] };
  });
  await assert.rejects(() => adapter.assessMemoryTraits("resident", consent));
  assert.equal(calls.length, 0);
  await adapter.snapshot();
  await adapter.assessMemoryTraits("resident", consent);
  assert.deepEqual(calls.slice(1), [
    {
      command: "assess_memory_traits",
      args: { agentId: "resident", consent, operationContext: context },
    },
  ]);
});

test("selected evaluation sends only configured IDs and an explicit confirmation", async () => {
  const calls = [];
  const adapter = new TauriResourceAdapter(async (...args) => calls.push(args));
  const selection = {
    worldId: "world",
    placeId: "place",
    residentId: "agent",
    profileId: "profile",
    maxTurns: 2,
  };
  await adapter.previewSelectedEvaluation(selection);
  await adapter.selectedEvaluationStatus();
  await adapter.startSelectedEvaluation(selection, "preview-digest", true);
  await adapter.stopSelectedEvaluation();
  assert.deepEqual(calls, [
    ["preview_selected_evaluation", selection],
    ["selected_evaluation_status", {}],
    [
      "start_selected_evaluation",
      { selection, confirmation: "preview-digest", confirmedUnmetered: true },
    ],
    ["stop_selected_evaluation", {}],
  ]);
});

test("observation paging uses exact string cursors and cannot restore a pre-Stop operation context", async () => {
  const calls = [];
  let resolveHistory;
  const adapter = new TauriResourceAdapter(async (command, args) => {
    calls.push({ command, args });
    if (command === "observation_history")
      return new Promise((resolve) => (resolveHistory = resolve));
    if (command === "snapshot")
      return {
        operationContext: { sessionId: "session", epoch: "1" },
        targets: [],
        memberships: [],
      };
  });
  await adapter.snapshot();
  const page = adapter.observationHistory("world", "place", "9007199254740993");
  await adapter.control("Stop");
  const result = {
    events: [],
    hasOlder: false,
    operationContext: { sessionId: "session", epoch: "1" },
  };
  resolveHistory(result);
  assert.equal(await page, result);
  assert.deepEqual(calls[1], {
    command: "observation_history",
    args: {
      worldId: "world",
      placeId: "place",
      beforeSequence: "9007199254740993",
    },
  });
  await assert.rejects(
    () => adapter.assessStamina("resident"),
    (error) => error === "GateClosed",
  );
  assert.deepEqual(
    calls.map(({ command }) => command),
    ["snapshot", "observation_history", "simulation_control"],
  );
});

test("switching scope sends the confirmed place and prevents an older response from rearming the former world", async () => {
  const a = { sessionId: "native", epoch: "5" };
  const b = { sessionId: "native", epoch: "6" };
  const destination = {
    worldId: "world-b",
    worldRevision: 2,
    placeId: "place-b",
    placeRevision: 3,
  };
  const snapshot = (context, worldId) => ({
    catalog: { world: { id: worldId } },
    targets: [],
    memberships: [],
    operationContext: context,
  });
  let snapshotCount = 0;
  let releaseOld;
  const calls = [];
  const adapter = new TauriResourceAdapter(async (command, args) => {
    calls.push([command, args]);
    if (command !== "snapshot") return;
    snapshotCount++;
    if (snapshotCount === 1) return snapshot(a, "world-a");
    if (snapshotCount === 2)
      return new Promise((resolve) => {
        releaseOld = resolve;
      });
    return snapshot(b, "world-b");
  });
  await adapter.snapshot();
  const old = adapter.snapshot();
  await adapter.selectObservationScope(destination);
  releaseOld(snapshot(a, "world-a"));
  await old;
  await assert.rejects(
    () => adapter.introduceTheme("次の話題"),
    (error) => error === "GateClosed",
  );
  assert.deepEqual(calls[2], [
    "select_observation_scope",
    { destination, operationContext: a },
  ]);
  await adapter.snapshot();
  await adapter.introduceTheme("次の話題");
  assert.deepEqual(calls.at(-1)[1].worldScope, {
    worldId: "world-b",
    operationContext: b,
  });
});

test("evaluation history stays read-only until a specific confirmation is submitted", async () => {
  const calls = [];
  const adapter = new TauriResourceAdapter(async (...args) => calls.push(args));
  const reference = { kind: "comparison", id: "synthetic-comparison" };
  await adapter.evaluationHistory(0);
  await adapter.previewEvaluationResume(reference);
  assert.deepEqual(calls, [
    ["evaluation_history", { offset: 0 }],
    ["preview_evaluation_resume", { reference }],
  ]);
  await adapter.confirmEvaluationResume({
    reference,
    confirmationId: "synthetic-preview",
    kind: "resume",
    confirmedUnmetered: true,
  });
  assert.deepEqual(calls.at(-1), [
    "confirm_evaluation_resume",
    {
      reference,
      confirmationId: "synthetic-preview",
      kind: "resume",
      confirmedUnmetered: true,
    },
  ]);
});

test("world-set IPC carries only the selected scope and a Native confirmation token", async () => {
  const calls = [];
  const operationContext = { sessionId: "synthetic", epoch: "4" };
  const scope = {
    worldId: "current-world",
    worldRevision: 3,
    placeId: "current-place",
    placeRevision: 2,
  };
  const adapter = new TauriResourceAdapter(async (command, args) => {
    calls.push({ command, args });
    if (command === "snapshot") {
      return {
        operationContext,
        worldSetAvailable: true,
        targets: [],
        memberships: [],
      };
    }
  });
  await adapter.snapshot();
  await adapter.worldSets.previewImport(scope);
  await adapter.worldSets.cancel("preview-a");
  await adapter.worldSets.previewExport(scope);
  await adapter.worldSets.save("preview-b");
  await adapter.worldSets.accept("preview-c", false, "合成世界");
  assert.deepEqual(calls.slice(1), [
    { command: "preview_world_set_import", args: { scope, operationContext } },
    { command: "cancel_world_set_preview", args: { previewId: "preview-a" } },
    { command: "preview_world_set_export", args: { scope, operationContext } },
    { command: "export_world_set", args: { previewId: "preview-b" } },
    {
      command: "accept_world_set",
      args: { previewId: "preview-c", additionalCopy: false, name: "合成世界" },
    },
  ]);
});

test("observation backup IPC carries the reviewed scope and no plaintext body", async () => {
  const calls = [];
  const operationContext = { sessionId: "synthetic", epoch: "4" };
  const scope = {
    worldId: "current-world",
    worldRevision: 3,
    placeId: "current-place",
    placeRevision: 2,
  };
  const adapter = new TauriResourceAdapter(async (command, args) => {
    calls.push({ command, args });
    if (command === "snapshot") {
      return {
        operationContext,
        observationBackupAvailable: true,
        targets: [],
        memberships: [],
      };
    }
  });
  await adapter.snapshot();
  await adapter.observationBackups.previewImport(scope);
  await adapter.observationBackups.cancel("preview-a");
  await adapter.observationBackups.previewExport(scope);
  await adapter.observationBackups.save("preview-b");
  await adapter.observationBackups.accept("preview-c", "復元した世界");
  assert.deepEqual(calls.slice(1), [
    {
      command: "preview_observation_backup_import",
      args: { scope, operationContext },
    },
    {
      command: "cancel_observation_backup_preview",
      args: { previewId: "preview-a" },
    },
    {
      command: "preview_observation_backup_export",
      args: { scope, operationContext },
    },
    {
      command: "export_observation_backup",
      args: { previewId: "preview-b" },
    },
    {
      command: "accept_observation_backup",
      args: { previewId: "preview-c", name: "復元した世界" },
    },
  ]);
});

test("observation backup stays unavailable when the snapshot closes the entry", async () => {
  const adapter = new TauriResourceAdapter(async (command) => {
    if (command === "snapshot") {
      return {
        operationContext: { sessionId: "synthetic", epoch: "4" },
        worldSetAvailable: true,
        targets: [],
        memberships: [],
      };
    }
  });
  await adapter.snapshot();
  assert.equal(adapter.worldSets !== undefined, true);
  assert.equal(adapter.observationBackups, undefined);
});

test("observation backup keeps a cancelled import empty and returns native error codes unchanged", async () => {
  const calls = [];
  const operationContext = { sessionId: "synthetic", epoch: "4" };
  const adapter = new TauriResourceAdapter(async (command, args) => {
    calls.push({ command, args });
    if (command === "snapshot") {
      return {
        operationContext,
        observationBackupAvailable: true,
        targets: [],
        memberships: [],
      };
    }
    if (command === "preview_observation_backup_import") return null;
    if (command === "accept_observation_backup")
      throw "AccountingReviewRequired";
  });
  await adapter.snapshot();
  assert.equal(await adapter.observationBackups.previewImport(null), null);
  await assert.rejects(
    () => adapter.observationBackups.accept("preview-c", null),
    (error) => error === "AccountingReviewRequired",
  );
  assert.deepEqual(calls.slice(1), [
    {
      command: "preview_observation_backup_import",
      args: { scope: null, operationContext },
    },
    {
      command: "accept_observation_backup",
      args: { previewId: "preview-c", name: null },
    },
  ]);
});
