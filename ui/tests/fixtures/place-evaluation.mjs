export function createPlaceEvaluation(snapshot) {
  const { catalog } = snapshot;
  const { world, place } = catalog;
  const otherPlace = { ...place, id: "other-place", name: "別の場" };
  const emptyPlace = { ...place, id: "empty-place", name: "空の場" };
  const connection = {
    id: "evaluation-connection",
    name: "架空の評価接続",
    url: "https://fixture.invalid/v1",
    authMode: "none",
    revision: 1,
  };
  const profile = {
    id: "evaluation-profile",
    connectionId: connection.id,
    modelId: "評価モデル",
    revision: 1,
  };
  const traits = {
    origin: "Assessed",
    shortCapacity: 14000,
    longCapacity: 5000,
    shortLevel: null,
    longLevel: null,
  };
  const records = [
    ["done", "同名", "Assessed", "Assessed", { memoryTraits: traits }],
    ["stamina", "同名", "Assessed", "Pending"],
    ["memory", "記憶のみ済み", "Pending", "Assessed", { memoryTraits: traits }],
    [
      "neither",
      "両方これから",
      "Pending",
      "Pending",
      {},
      { modelProfileId: null },
    ],
    [
      "unknown",
      "状態が不明",
      "Pending",
      undefined,
      { assessmentState: "Unknown" },
      { modelProfileId: "missing-profile" },
    ],
    [
      "pending",
      "設定を変更中",
      "Assessed",
      "Assessed",
      { memoryTraits: traits },
    ],
    [
      "failure",
      "前回は失敗",
      "Assessed",
      "Failed",
      { memoryTraits: { ...traits, origin: "Provisional" } },
    ],
    [
      "review",
      "前の結果を保持",
      "Assessed",
      "Assessed",
      { memoryTraits: traits, memoryUnknownExecutionId: "older-unknown" },
    ],
    [
      "settlement",
      "精算を確認する住人",
      "Assessed",
      "SettlementRequired",
      { memoryAssessmentExecutionId: "pending-settlement" },
    ],
    [
      "unapplied",
      "精算済みの住人",
      "Assessed",
      "SettledUnapplied",
      { memoryTraits: traits },
    ],
    [
      "interrupted",
      "前の世界で中断",
      "Pending",
      "Provisional",
      { assessmentBlockReason: "InterruptedInPreviousWorld", canAssess: false },
    ],
    ["running", "実行中の住人", "Evaluating", "Pending"],
    [
      "stamina-recovery",
      "持続力の復旧が必要",
      "Pending",
      "ReviewRequired",
      {
        assessmentExecutionId: "stamina-unknown",
        memoryUnknownExecutionId: "memory-unknown",
        canAssess: false,
      },
    ],
    ["away", "別の場の住人", "Assessed", "Assessed"],
    ["unplaced", "未配置の住人", "Pending", "Pending"],
    ["unaffiliated", "未所属の住人", "Pending", "Pending"],
    ["other-world", "他世界の同じ場IDの住人", "Assessed", "Assessed"],
  ].map(
    ([id, name, assessmentState, memoryAssessmentState, extra, definition]) => {
      const worldId =
        id === "other-world"
          ? "other-world"
          : id === "unaffiliated"
            ? null
            : world.id;
      const placeId =
        id === "away"
          ? otherPlace.id
          : id === "unplaced" || id === "unaffiliated"
            ? null
            : place.id;
      const present = ["done", "away", "other-world"].includes(id);
      return {
        entry: {
          definition: {
            id,
            name,
            worldId,
            revision: 1,
            markdown: "FIXTURE_PRIVATE_SOUL",
            modelProfileId: profile.id,
            ...definition,
          },
          worldId,
          placeId,
          present,
          membershipRevision: 1,
          assessmentState,
        },
        resident: {
          id,
          placeId,
          assessmentState,
          memoryAssessmentState,
          memoryAssessmentRevision: `revision-${id}`,
          canAssess: assessmentState === "Pending",
          assessmentExecutionId: null,
          activity: null,
          gauge: { ratio: null, label: "準備待ち" },
          extraResponse: "FIXTURE_PRIVATE_RESPONSE",
          extraThought: "FIXTURE_PRIVATE_REASONING",
          extraMemory: "FIXTURE_PRIVATE_MEMORY",
          extraKey: "FIXTURE_PRIVATE_CREDENTIAL",
          ...extra,
        },
      };
    },
  );
  const entries = records.map(({ entry }) => entry);
  catalog.agents = entries
    .filter((item) => item.worldId === world.id)
    .map((item) => item.definition);
  catalog.connections = [connection];
  catalog.profiles = [profile];
  snapshot.editingCatalog = {
    ...catalog,
    agents: catalog.agents.map((item) =>
      item.id === "pending" ? { ...item, revision: 2 } : item,
    ),
  };
  snapshot.managedResidents = entries;
  snapshot.residents = records
    .filter(({ entry }) => entry.worldId === world.id)
    .map(({ resident }) => resident);
  snapshot.memberships = [{ agentId: "done", present: true, revision: 1 }];
  snapshot.editingMemberships = snapshot.memberships;
  snapshot.observationWorlds = [
    {
      ...world,
      selectedPlaceId: place.id,
      places: [
        { ...place, participants: [{ id: "done", name: "同名" }] },
        { ...otherPlace, participants: [{ id: "away", name: "別の場の住人" }] },
        { ...emptyPlace, participants: [] },
      ],
    },
  ];
  snapshot.modelPreparation = [{ profileId: profile.id, status: "Ready" }];
  snapshot.lifecycle = "Stopped";
  snapshot.startPreparation = [];
  snapshot.observationPreparation = "Incomplete";
  snapshot.settings.nativeMode = true;
  snapshot.settings.defaultResidentModelProfileId = profile.id;
  snapshot.timeline = [];
  snapshot.accountingExecutions = [
    ["older-unknown", "Unknown"],
    ["pending-settlement", "PendingSettlement"],
    ["stamina-unknown", "Unknown"],
    ["memory-unknown", "Unknown"],
  ].map(([executionId, status]) => ({
    executionId,
    status,
    worldId: world.id,
    worldName: world.name,
    connectionName: connection.name,
    modelId: profile.modelId,
    modelName: profile.modelId,
    scope: "ProviderUsage",
    input: null,
    output: null,
    total: null,
    usageRevision: 1,
  }));

  let completeStamina;
  const fixture = {
    snapshot,
    failRead: false,
    usageReviewReads: [],
    holdStamina: false,
    failAfterAssessment: false,
    async invoke(command, args) {
      if (command === "review_connection_route") {
        if (
          args.connectionId !== connection.id ||
          args.connectionRevision !== connection.revision
        )
          throw "Conflict";
        return {
          reviewId: "evaluation-route-review",
          connectionId: connection.id,
          connectionRevision: connection.revision,
          approvalRevision: 0,
          url: connection.url,
          addresses: ["192.0.2.1"],
          network: "fixture",
          interface: null,
          plaintext: connection.url.startsWith("http:"),
          authMode: connection.authMode,
          expiresInMs: 120_000,
        };
      }
      if (command === "select_observation_scope") {
        const { worldId, placeId } = args.destination;
        const target = snapshot.observationWorlds
          .find(({ id }) => id === worldId)
          ?.places.find(({ id }) => id === placeId);
        if (!target) throw "Conflict";
        snapshot.catalog.place = target;
        snapshot.editingCatalog.place = target;
        snapshot.memberships = target.participants.map(({ id }) => ({
          agentId: id,
          present: true,
          revision: 1,
        }));
        snapshot.editingMemberships = snapshot.memberships;
        snapshot.operationContext.epoch = "1";
        return;
      }
      if (command === "assess_stamina" && args.agentId === "memory") {
        const target = snapshot.residents.find(({ id }) => id === args.agentId);
        if (fixture.holdStamina) {
          snapshot.busy = true;
          target.assessmentState = "Evaluating";
          await new Promise((resolve) => {
            completeStamina = resolve;
          });
          return;
        }
        target.assessmentState = "Assessed";
        target.canAssess = false;
        fixture.failRead = fixture.failAfterAssessment;
        return;
      }
      if (command === "assess_memory_traits" && args.agentId === "stamina") {
        const target = snapshot.residents.find(({ id }) => id === args.agentId);
        if (target.memoryAssessmentRevision !== args.consent.assessmentRevision)
          throw "Conflict";
        target.memoryAssessmentState = "Assessed";
        target.memoryTraits = traits;
        return;
      }
      if (command === "simulation_control" && args.action === "Stop") {
        snapshot.busy = false;
        const target = snapshot.residents.find(({ id }) => id === "memory");
        target.assessmentState = "Pending";
        target.assessmentExecutionId = "stamina-unknown";
        target.canAssess = false;
        completeStamina?.();
        return;
      }
      throw new Error("Unexpected evaluation fixture command");
    },
  };
  return fixture;
}
