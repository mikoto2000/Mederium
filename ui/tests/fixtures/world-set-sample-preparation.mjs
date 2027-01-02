// Only this fixture handles assessment and start commands. No provider is invoked.
export function createSamplePreparation(
  snapshot,
  tokenDefaults,
  withResidentDefault,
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

  function refresh() {
    snapshot.residents = snapshot.catalog.agents.map((agent) => ({
      assessmentState: "Pending",
      canAssess: !!agent.modelProfileId,
      memoryAssessmentState: "Provisional",
      gauge: { ratio: null, label: "準備待ち" },
      ...snapshot.residents.find(({ id }) => id === agent.id),
      id: agent.id,
      placeId:
        snapshot.managedResidents?.find(
          ({ definition }) => definition.id === agent.id,
        )?.placeId ?? null,
    }));
    snapshot.setupResidents = snapshot.residents.flatMap((resident) => {
      const agent = snapshot.catalog.agents.find(
        ({ id }) => id === resident.id,
      );
      const status = !agent.modelProfileId
        ? "ResidentModelMissing"
        : resident.assessmentState !== "Assessed"
          ? "ResidentAssessmentMissing"
          : resident.memoryAssessmentState !== "Assessed"
            ? "ResidentMemoryAssessmentMissing"
            : null;
      return status ? [{ agentId: resident.id, status }] : [];
    });
    const ready = snapshot.memberships.some(({ present }) => present);
    snapshot.startPreparation = ready ? [] : ["ParticipantMissing"];
    snapshot.observationPreparation = ready ? "Ready" : "Incomplete";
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
    const setup = snapshot.setupResidents?.find(
      (item) => item.agentId === agentId,
    );
    const member = snapshot.memberships.find(
      (item) => item.agentId === agentId,
    );
    const managed = snapshot.managedResidents?.find(
      ({ definition }) => definition.id === agentId,
    );
    const stopped = snapshot.lifecycle === "Stopped" && !snapshot.runIntent;
    const context = args.operationContext ?? args.worldScope?.operationContext;
    const current =
      context?.epoch === snapshot.operationContext.epoch &&
      context?.sessionId === snapshot.operationContext.sessionId;
    switch (command) {
      case "save_managed_resident": {
        const { definition } = args;
        need(
          withResidentDefault &&
            stopped &&
            current &&
            definition.revision === 0,
        );
        need(
          !definition.modelProfileId ||
            snapshot.catalog.profiles.some(
              ({ id }) => id === definition.modelProfileId,
            ),
        );
        snapshot.managedResidents ??= [];
        snapshot.managedResidents.push({
          definition: { ...definition, revision: 1 },
          worldId: null,
          placeId: null,
          present: false,
          membershipRevision: 1,
          assessmentState: "Pending",
        });
        return;
      }
      case "apply_change": {
        need(stopped && agent && world && agent.worldId === world.id);
        const { kind, value } = args.value;
        if (kind === "Agent") {
          need(
            setup?.status === "ResidentModelMissing" &&
              value.modelProfileId === profile.id &&
              value.worldId === world.id &&
              value.revision === agent.revision,
          );
          Object.assign(agent, value, { revision: agent.revision + 1 });
          if (managed) Object.assign(managed.definition, agent);
          resident.canAssess = true;
          refresh();
          return;
        }
        need(
          kind === "Member" &&
            value.present &&
            member &&
            !member.present &&
            managed?.placeId === place.id &&
            resident.memoryAssessmentState === "Assessed",
        );
        member.present = true;
        member.revision += 1;
        managed.present = true;
        managed.membershipRevision = member.revision;
        refresh();
        return;
      }
      case "world_usage_chart":
        need(
          tokens &&
            args.worldId === world.id &&
            args.periodId === tokens.periodId,
        );
        return { ...tokens, pending: false, series: null };
      case "assess_stamina":
        need(
          stopped &&
            current &&
            agent?.modelProfileId === profile.id &&
            setup?.status === "ResidentAssessmentMissing" &&
            resident?.canAssess,
        );
        snapshot.settings.worldTokens ??= {
          ...tokenDefaults,
          worldId: world.id,
          mode: "Uncapped",
          limit: null,
          available: null,
          signedRemaining: null,
          overspent: null,
          consumptionBasisPoints: null,
          consumed: "0",
          alertEnabled: false,
        };
        resident.assessmentState = "Assessed";
        resident.canAssess = false;
        resident.memoryAssessmentState = "Pending";
        resident.memoryAssessmentRevision = "sample-test-memory-revision";
        managed.assessmentState = "Assessed";
        refresh();
        return;
      case "assess_memory_traits":
        need(
          stopped &&
            current &&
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
        refresh();
        return;
      case "simulation_control": {
        const participants = snapshot.memberships.filter(
          ({ present }) => present,
        );
        need(
          args.action === "Start" &&
            current &&
            stopped &&
            snapshot.observationPreparation === "Ready" &&
            participants.length > 0 &&
            participants.every(
              ({ agentId }) =>
                agents.some(
                  ({ id, modelProfileId }) =>
                    id === agentId && modelProfileId === profile.id,
                ) &&
                snapshot.residents.some(
                  ({ id, placeId, assessmentState, memoryAssessmentState }) =>
                    id === agentId &&
                    placeId === place.id &&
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

  return { refresh, handle };
}
