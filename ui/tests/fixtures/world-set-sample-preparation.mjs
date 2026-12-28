// Prepared app-wide model; every world and resident setting still comes from UI actions.
export function createSamplePreparation(
  snapshot,
  tokenDefaults,
  withResidentDefault = false,
) {
  const connection = {
    id: "sample-test-connection",
    revision: 1,
    name: "サンプル試験接続",
    url: "https://sample-test.invalid/v1",
    authMode: "none",
  };
  const profile = {
    id: "sample-test-profile",
    revision: 1,
    connectionId: connection.id,
    modelId: "サンプル試験モデル",
  };
  snapshot.catalog.connections.push(connection);
  snapshot.catalog.profiles.push(profile);
  snapshot.modelPreparation = [{ profileId: profile.id, status: "Ready" }];
  snapshot.settings.nativeMode = true;
  if (withResidentDefault) {
    const alternate = {
      ...profile,
      id: "sample-override-profile",
      modelId: "サンプル個別モデル",
    };
    snapshot.catalog.profiles.push(alternate);
    snapshot.modelPreparation.push({
      profileId: alternate.id,
      status: "Ready",
    });
    snapshot.catalog.agents[0].modelProfileId = alternate.id;
    snapshot.settings.defaultResidentModelProfileId = profile.id;
    snapshot.settings.defaultResidentModelRevision = 1;
  }

  function selected() {
    snapshot.operationContext.epoch = String(
      Number(snapshot.operationContext.epoch) + 1,
    );
    snapshot.residents = snapshot.catalog.agents.map(({ id }) => ({
      id,
      assessmentState: "Pending",
      canAssess: true,
      memoryAssessmentState: "Provisional",
      gauge: { ratio: null, label: "準備待ち" },
    }));
    snapshot.setupResidents = snapshot.residents.map(({ id }) => ({
      agentId: id,
      status: "ResidentModelMissing",
    }));
    snapshot.startPreparation = ["BudgetMissing", "ParticipantMissing"];
    snapshot.observationPreparation = "Incomplete";
  }

  function handle(command, args) {
    const { world, place, agents } = snapshot.catalog;
    const tokens = snapshot.settings.worldTokens;
    const need = (condition) => {
      if (!condition) throw "GateClosed";
    };
    const agentId =
      args.agentId ?? args.value?.value?.agentId ?? args.value?.value?.id;
    const agent = agents.find(({ id }) => id === agentId);
    const resident = snapshot.residents.find(({ id }) => id === agentId);
    const setup = snapshot.setupResidents.find(
      (item) => item.agentId === agentId,
    );
    const member = snapshot.memberships.find(
      (item) => item.agentId === agentId,
    );
    const budgetSet = world && tokens?.worldId === world.id;
    switch (command) {
      case "register_resident": {
        need(withResidentDefault && world && args.value.worldId === world.id);
        const value = args.value;
        need(
          snapshot.catalog.profiles.some(
            ({ id }) => id === value.modelProfileId,
          ),
        );
        agents.push({ ...value, revision: 1 });
        return {
          agentId: value.id,
          replayed: false,
          stamina: "NotSelected",
          memoryTraits: "NotSelected",
        };
      }
      case "apply_change": {
        need(agent && world && agent.worldId === world.id);
        const { kind, value } = args.value;
        if (kind === "Agent") {
          need(
            setup?.status === "ResidentModelMissing" &&
              value.modelProfileId === profile.id &&
              value.worldId === world.id &&
              value.revision === agent.revision,
          );
          Object.assign(agent, value, { revision: agent.revision + 1 });
          setup.status = "ResidentAssessmentMissing";
          return;
        }
        need(
          kind === "Member" &&
            value.present &&
            budgetSet &&
            member &&
            !member.present &&
            resident.memoryAssessmentState === "Assessed",
        );
        member.present = true;
        member.revision += 1;
        snapshot.startPreparation = [];
        snapshot.observationPreparation = "Ready";
        return;
      }
      case "save_world_tokens":
        need(
          world &&
            !tokens &&
            args.worldId === world.id &&
            args.revision === 0 &&
            args.value.mode === "Capped" &&
            Number(args.value.limit) > 0,
        );
        snapshot.settings.worldTokens = {
          ...tokenDefaults,
          ...args.value,
          worldId: world.id,
          available: args.value.limit,
          signedRemaining: args.value.limit,
          consumed: "0",
        };
        snapshot.startPreparation = ["ParticipantMissing"];
        return;
      case "world_usage_chart":
        need(
          budgetSet &&
            args.worldId === world.id &&
            args.periodId === tokens.periodId,
        );
        return { ...tokens, pending: false, series: null };
      case "assess_stamina":
        need(
          budgetSet &&
            agent?.modelProfileId === profile.id &&
            setup?.status === "ResidentAssessmentMissing" &&
            resident?.canAssess,
        );
        resident.assessmentState = "Assessed";
        resident.canAssess = false;
        resident.memoryAssessmentState = "Pending";
        resident.memoryAssessmentRevision = "sample-test-memory-revision";
        setup.status = "ResidentMemoryAssessmentMissing";
        return;
      case "assess_memory_traits":
        need(
          budgetSet &&
            agent?.modelProfileId === profile.id &&
            setup?.status === "ResidentMemoryAssessmentMissing" &&
            args.consent.assessmentRevision ===
              resident?.memoryAssessmentRevision,
        );
        resident.memoryAssessmentState = "Assessed";
        resident.memoryTraits = {
          origin: "Assessed",
          shortCapacity: 14000,
          longCapacity: 5000,
          shortLevel: 4,
          longLevel: 2,
        };
        snapshot.setupResidents = snapshot.setupResidents.filter(
          (item) => item.agentId !== agentId,
        );
        return;
      case "simulation_control": {
        const participants = snapshot.memberships.filter(
          ({ present }) => present,
        );
        need(
          args.action === "Start" &&
            budgetSet &&
            args.operationContext?.epoch === snapshot.operationContext.epoch &&
            args.operationContext?.sessionId ===
              snapshot.operationContext.sessionId &&
            snapshot.lifecycle === "Stopped" &&
            !snapshot.runIntent &&
            snapshot.observationPreparation === "Ready" &&
            participants.length > 0 &&
            participants.every(
              ({ agentId }) =>
                agents.some(
                  ({ id, modelProfileId }) =>
                    id === agentId && modelProfileId === profile.id,
                ) &&
                snapshot.residents.some(
                  ({ id, assessmentState, memoryAssessmentState }) =>
                    id === agentId &&
                    assessmentState === "Assessed" &&
                    memoryAssessmentState === "Assessed",
                ),
            ),
        );
        window.samplePreparationStart = {
          worldId: world.id,
          placeId: place.id,
          agentIds: participants.map(({ agentId }) => agentId),
        };
        snapshot.lifecycle = "Running";
        snapshot.runIntent = true;
        snapshot.observationPreparation = "Active";
        return;
      }
      default:
        throw new Error("Unexpected sample setup command: " + command);
    }
  }

  return { selected, handle };
}
