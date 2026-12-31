import test from "node:test";
import assert from "node:assert/strict";
import { TauriResourceAdapter } from "../../.test-build/platform/resourceTauri.js";

test("observation display switching only requests the fixed native window modes", async () => {
  const calls = [];
  const adapter = new TauriResourceAdapter(async (command, args) => {
    calls.push([command, args]);
    if (args.mode === "Compact") throw new Error("resize failed");
  });
  await assert.rejects(
    adapter.setObservationWindowMode("Compact"),
    /resize failed/,
  );
  await adapter.setObservationWindowMode("Normal");
  assert.deepEqual(calls, [
    ["set_observation_window_mode", { mode: "Compact" }],
    ["set_observation_window_mode", { mode: "Normal" }],
  ]);
});

test("restoring the tray confirmation sends only the fixed app setting command", async () => {
  const calls = [];
  const adapter = new TauriResourceAdapter(async (...args) => calls.push(args));
  await adapter.restoreTrayConfirmation();
  assert.deepEqual(calls, [["restore_tray_confirmation"]]);
});

test("polling preserves the resident file adapter while its capability is unchanged", async () => {
  let residentFileSupport = "memory";
  const adapter = new TauriResourceAdapter(async () => ({
    residentFileSupport,
    targets: [],
    memberships: [],
  }));
  await adapter.snapshot();
  const original = adapter.residentFiles;
  await adapter.snapshot();
  assert.equal(adapter.residentFiles, original);
  residentFileSupport = "definition";
  await adapter.snapshot();
  assert.equal(adapter.residentFiles.memoryAvailable, false);
  residentFileSupport = undefined;
  await adapter.snapshot();
  assert.equal(adapter.residentFiles, undefined);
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

test("bookmarks use scoped public records and write only the selected body to the clipboard", async () => {
  const calls = [];
  const adapter = new TauriResourceAdapter(async (...args) => calls.push(args));
  const scope = { worldId: "world", placeId: "place" };
  const target = { ...scope, sequenceKey: "9007199254740993" };
  const body = "公開本文\n次の行";
  const clipboardWrites = [];
  const previous = Object.getOwnPropertyDescriptor(
    globalThis.navigator,
    "clipboard",
  );
  Object.defineProperty(globalThis.navigator, "clipboard", {
    configurable: true,
    value: { writeText: async (text) => clipboardWrites.push(text) },
  });
  try {
    await adapter.observationBookmarks(scope, null);
    await adapter.observationBookmarks(scope, target.sequenceKey);
    await adapter.observationTurnRecords(scope, 7);
    await adapter.setObservationBookmark(target, true);
    await adapter.setObservationBookmark(target, false);
    assert.deepEqual(clipboardWrites, []);
    await adapter.copyObservationText(body);
    assert.deepEqual(clipboardWrites, [body]);
    assert.deepEqual(calls, [
      ["observation_bookmarks", { ...scope, beforeSequence: null }],
      [
        "observation_bookmarks",
        { ...scope, beforeSequence: target.sequenceKey },
      ],
      ["observation_turn_records", { ...scope, turnNumber: 7 }],
      ["set_observation_bookmark", { ...target, saved: true }],
      ["set_observation_bookmark", { ...target, saved: false }],
    ]);
  } finally {
    if (previous)
      Object.defineProperty(globalThis.navigator, "clipboard", previous);
    else delete globalThis.navigator.clipboard;
  }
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

test("scene retry keeps the submitted identity and the scope confirmed in the envelope", async () => {
  const calls = [];
  const adapter = new TauriResourceAdapter(async (command, args) => {
    calls.push([command, args]);
    if (calls.length === 1) throw "Storage";
  });
  const operationContext = { sessionId: "native-a", epoch: "8" };
  const scene = {
    commandId: "scene-a",
    worldId: "world-a",
    placeId: "place-a",
    operationContext,
    text: "庭に霧が流れこんだ。",
  };
  await assert.rejects(
    () => adapter.introduceScene(scene),
    (error) => error === "Storage",
  );
  await adapter.introduceScene(scene);
  const expected = [
    "apply_change",
    {
      commandId: "scene-a",
      value: {
        kind: "Scene",
        value: { worldId: "world-a", placeId: "place-a", text: scene.text },
      },
      expectedAccepted: 0,
      expectedApplied: 0,
      worldScope: { worldId: "world-a", operationContext },
    },
  ];
  assert.deepEqual(calls, [expected, expected]);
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
  await adapter.worldSets.previewImport(null, "rain-window");
  await adapter.worldSets.cancel("preview-a");
  await adapter.worldSets.previewExport(scope);
  await adapter.worldSets.save("preview-selection", ["resident-key"]);
  await adapter.worldSets.save("preview-empty", []);
  await adapter.worldSets.reviewExport(
    "preview-with-memory",
    ["resident-key", "definition-only"],
    ["resident-key"],
  );
  await adapter.worldSets.saveReviewed("memory-confirmation");
  await adapter.worldSets.accept("preview-c", false, "合成世界");
  assert.deepEqual(calls.slice(1), [
    { command: "preview_world_set_import", args: { scope, operationContext } },
    {
      command: "preview_world_set_import",
      args: { scope: null, operationContext, sampleId: "rain-window" },
    },
    { command: "cancel_world_set_preview", args: { previewId: "preview-a" } },
    { command: "preview_world_set_export", args: { scope, operationContext } },
    {
      command: "export_world_set",
      args: { previewId: "preview-selection", residentKeys: ["resident-key"] },
    },
    {
      command: "export_world_set",
      args: { previewId: "preview-empty", residentKeys: [] },
    },
    {
      command: "review_world_set_export",
      args: {
        previewId: "preview-with-memory",
        residentKeys: ["resident-key", "definition-only"],
        memoryKeys: ["resident-key"],
      },
    },
    {
      command: "export_reviewed_world_set",
      args: { previewId: "memory-confirmation" },
    },
    {
      command: "accept_world_set",
      args: { previewId: "preview-c", additionalCopy: false, name: "合成世界" },
    },
  ]);
});

test("saving or clearing the registration default sends only scoped local settings commands", async () => {
  const operationContext = { sessionId: "native", epoch: "0" };
  const calls = [];
  const adapter = new TauriResourceAdapter(async (command, args) => {
    calls.push({ command, args });
    if (command === "snapshot")
      return { operationContext, targets: [], memberships: [] };
  });
  await adapter.snapshot();
  await adapter.saveDefaultResidentModel("profile", 3);
  await adapter.saveDefaultResidentModel(null, 4);
  assert.deepEqual(calls.slice(1), [
    {
      command: "save_default_resident_model",
      args: { profileId: "profile", revision: 3, operationContext },
    },
    {
      command: "save_default_resident_model",
      args: { profileId: null, revision: 4, operationContext },
    },
  ]);
});
