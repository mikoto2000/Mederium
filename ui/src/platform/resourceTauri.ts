import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { TauriCompanionAdapter } from "./companionTauri.js";
import type {
  ResourceApplicationService,
  ObservationWindowMode,
  ResidentFiles,
  WorldSetPreview,
  WorldSetMemoryReview,
  WorldSetReceipt,
  WorldSets,
  ResidentFileKind,
  ResidentFileTarget,
  ResidentFileRegistration,
  ResidentImportPreview,
  Snapshot,
  ObservationPage,
  ObservationDestination,
  GardenTarget,
  GardenDetail,
  GardenDeletionGuard,
  GardenVersions,
  GardenEdit,
  LocalTransferKind,
  LocalTransferSource,
  TargetVersion,
  ResourceChange,
  SceneSubmission,
  World,
  Place,
  Agent,
  ResidentRegistration,
  ResidentRegistrationReview,
  ResidentRegistrationReceipt,
  ResidentDeletionTarget,
  Connection,
  Profile,
  SampleDraft,
  WorldConfiguration,
  TokenModelSetting,
  CredentialTarget,
  CredentialReceipt,
  RouteReview,
  PlaintextConsent,
  DiscoveredModel,
  ProbeReview,
  ModelFormatRequest,
  ModelFormatReview,
  ModelFormatResult,
  StaminaRetryReview,
  MemoryReview,
  ClockReview,
  UsageReview,
  Vigor,
  UsageQuery,
  WorldUsageChart,
  WorldUsageChartQuery,
  UsageReport,
  UsageHistoryFilter,
  UsageHistoryQuery,
  UsageHistoryReport,
  PeriodUsageAccount,
  PeriodUsageScope,
  UsageAdjustmentPeriods,
  UsageAdjustmentDetail,
  UsageAdjustmentDraft,
  UsageAdjustmentPreview,
  UsageAdjustmentHistory,
  UsageReviewPage,
} from "../resourceApplication.js";
type Call = <T>(
  command: string,
  args?: Record<string, unknown> | Uint8Array,
) => Promise<T>;
class TauriResidentFiles implements ResidentFiles {
  constructor(
    private readonly call: Call,
    readonly memoryAvailable: boolean,
  ) {}

  exportResident(
    target: ResidentFileTarget,
    residentId: string,
    residentRevision: number,
    kind: ResidentFileKind,
  ) {
    return this.call<boolean>("export_resident_file", {
      target,
      residentId,
      residentRevision,
      kind,
    });
  }
  previewImport(
    target: ResidentFileTarget | Pick<ResidentFileTarget, "operationContext">,
  ) {
    return this.call<ResidentImportPreview | null>("preview_resident_file", {
      target,
    });
  }
  async cancelImport(previewId: string) {
    await this.call<void>("cancel_resident_file_preview", { previewId });
  }
  acceptImport(previewId: string, additionalCopy: boolean) {
    return this.call<ResidentFileRegistration>("accept_resident_file", {
      previewId,
      additionalCopy,
    });
  }
}

/** One explicit RPC per service operation. No local rules, inference or retry. */
export class TauriResourceAdapter implements ResourceApplicationService {
  onObservationOpened(open: () => void) {
    let disposed = false;
    const subscription = listen<void>("observation-stop-opened", () => {
      if (!disposed) open();
    });
    void subscription.catch(() => {});
    return () => {
      disposed = true;
      void subscription.then((unlisten) => unlisten()).catch(() => {});
    };
  }
  setObservationWindowMode(mode: ObservationWindowMode) {
    return this.call<void>("set_observation_window_mode", { mode });
  }
  repairKnownUsage(executionId: string, usageRevision: number) {
    return this.call<void>("repair_known_usage", {
      executionId,
      usageRevision,
    });
  }
  worldUsageChart({ worldId, periodId }: WorldUsageChartQuery) {
    // Management remounts on a world switch. Serialize even across remounts.
    const read = this.chartRead.then(() =>
      this.call<WorldUsageChart>("world_usage_chart", { worldId, periodId }),
    );
    this.chartRead = read.then(
      () => {},
      () => {},
    );
    return read;
  }
  async queryUsageHistory(query: UsageHistoryQuery, signal?: AbortSignal) {
    signal?.throwIfAborted();
    const searchId = crypto.randomUUID();
    const cancel = () => {
      void this.call<null>("query_usage_history", {
        cancelSearchId: searchId,
      }).catch(() => {});
    };
    signal?.addEventListener("abort", cancel, { once: true });
    try {
      return await this.call<UsageHistoryReport>("query_usage_history", {
        ...query,
        searchId,
      });
    } finally {
      signal?.removeEventListener("abort", cancel);
    }
  }
  exportUsageHistory(filter: UsageHistoryFilter) {
    return this.call<boolean>("export_usage_history", { ...filter });
  }
  queryUsage(query: UsageQuery) {
    return this.call<UsageReport>("query_usage", { ...query });
  }
  exportUsage(query: UsageQuery) {
    return this.call<boolean>("export_usage", { ...query });
  }
  adjustmentPeriods(worldId: string, account: PeriodUsageAccount) {
    return this.call<UsageAdjustmentPeriods>("adjustment_periods", {
      worldId,
      account,
    });
  }
  adjustmentDetail(scope: PeriodUsageScope, page: number) {
    return this.call<UsageAdjustmentDetail>("adjustment_detail", {
      scope,
      page,
    });
  }
  previewPeriodAdjustment(draft: UsageAdjustmentDraft) {
    return this.call<UsageAdjustmentPreview>("preview_period_adjustment", {
      ...draft,
    });
  }
  confirmPeriodAdjustment(
    draft: UsageAdjustmentDraft,
    confirmation: string,
    operationId: string,
  ) {
    return this.call<UsageAdjustmentHistory>("confirm_period_adjustment", {
      draft,
      confirmation,
      operationId,
    });
  }
  exportPeriodAdjustments(scope: PeriodUsageScope) {
    return this.call<boolean>("export_period_adjustments", { ...scope });
  }
  queryUsageReview(worldId: string, page: number) {
    return this.call<UsageReviewPage>("query_usage_review", { worldId, page });
  }
  residentFiles?: ResidentFiles;

  worldSets?: WorldSets;
  private readonly worldSetAdapter: WorldSets = {
    previewExport: (scope) =>
      this.call<WorldSetPreview>("preview_world_set_export", {
        scope,
        operationContext: this.context(),
      }),
    save: (previewId, residentKeys) =>
      this.call<boolean>("export_world_set", {
        previewId,
        residentKeys,
      }),
    reviewExport: (previewId, residentKeys, memoryKeys) =>
      this.call<WorldSetMemoryReview>("review_world_set_export", {
        previewId,
        residentKeys,
        memoryKeys,
      }),
    saveReviewed: (previewId) =>
      this.call<boolean>("export_reviewed_world_set", { previewId }),
    previewImport: (scope, sampleId) =>
      this.call<WorldSetPreview | null>("preview_world_set_import", {
        scope,
        operationContext: this.context(),
        ...(sampleId !== undefined && { sampleId }),
      }),
    cancel: (previewId) =>
      this.call<void>("cancel_world_set_preview", { previewId }),
    accept: (previewId, additionalCopy, name) =>
      this.call<WorldSetReceipt>("accept_world_set", {
        previewId,
        additionalCopy,
        name,
      }),
  };

  private chartRead = Promise.resolve();
  private targets = new Map<string, TargetVersion>();
  private members = new Map<string, number>();
  private operationContext: Snapshot["operationContext"] | null = null;
  private contextVersion = 0;
  private currentWorldId: string | null = null;
  readonly companion: TauriCompanionAdapter;

  constructor(
    private call: Call = invoke,
    private commandId: () => string = () => crypto.randomUUID(),
  ) {
    this.companion = new TauriCompanionAdapter(call);
  }
  async snapshot() {
    const issued = this.contextVersion;
    const value = await this.call<Snapshot>("snapshot");
    if (issued === this.contextVersion) {
      this.operationContext = value.operationContext ?? null;
      this.worldSets = value.worldSetAvailable
        ? this.worldSetAdapter
        : undefined;
      const support = value.residentFileSupport;
      if (support === "definition" || support === "memory") {
        const memoryAvailable = support === "memory";
        if (this.residentFiles?.memoryAvailable !== memoryAvailable) {
          this.residentFiles = new TauriResidentFiles(
            this.call,
            memoryAvailable,
          );
        }
      } else {
        this.residentFiles = undefined;
      }
      this.currentWorldId = value.catalog?.world?.id ?? null;
      this.targets = new Map(value.targets.map((t) => [t.target, t]));
      this.members = new Map(
        value.memberships.map((m) => [m.agentId, m.revision]),
      );
    }
    return value;
  }
  restoreTrayConfirmation() {
    return this.call<void>("restore_tray_confirmation");
  }
  observationHistory(worldId: string, placeId: string, beforeSequence: string) {
    return this.call<ObservationPage>("observation_history", {
      worldId,
      placeId,
      beforeSequence,
    });
  }
  private context() {
    if (
      !this.operationContext ||
      typeof this.operationContext.sessionId !== "string" ||
      typeof this.operationContext.epoch !== "string"
    )
      throw "GateClosed";
    return { ...this.operationContext };
  }
  private versions(target: string, revision: number) {
    const version = this.targets.get(target);
    return {
      expectedAccepted: version?.acceptedRevision ?? revision,
      expectedApplied: version?.appliedRevision ?? revision,
    };
  }
  private worldScope() {
    return {
      worldId: this.currentWorldId,
      operationContext: this.context(),
    };
  }
  private async change(
    value: ResourceChange,
    target: string,
    revision: number,
  ) {
    return this.call<void>("apply_change", {
      commandId: this.commandId(),
      value,
      ...this.versions(target, revision),
      ...(value.kind === "Connection" || value.kind === "Profile"
        ? {}
        : { worldScope: this.worldScope() }),
    });
  }
  sampleDefinitions() {
    return this.call<SampleDraft>("sample_definitions");
  }
  async loadSamples(value: SampleDraft) {
    return this.call<void>("load_samples", {
      value,
      operationContext: this.context(),
    });
  }
  saveManagedResident(
    operationId: string,
    definition: import("../resourceApplication.js").ResidentDefinitionChange,
    operationContext: Snapshot["operationContext"],
  ) {
    return this.call<void>("save_managed_resident", {
      operationId,
      definition,
      operationContext,
    });
  }
  changeResidentMembership(
    operationId: string,
    id: string,
    revision: number,
    change: import("../resourceApplication.js").MembershipChange,
    operationContext: Snapshot["operationContext"],
  ) {
    return this.call<void>("change_resident_membership", {
      operationId,
      id,
      revision,
      change,
      operationContext,
    });
  }
  transferLocalResident(
    operationId: string,
    source: LocalTransferSource,
    destination: ObservationDestination,
    kind: LocalTransferKind,
    operationContext: Snapshot["operationContext"],
  ) {
    return this.call<{ residentId: string; sourceRetired: boolean }>(
      "transfer_local_resident",
      {
        operationId,
        source,
        destination,
        kind,
        operationContext,
      },
    );
  }
  createObservationWorld(world: World, place: Place) {
    return this.call<void>("create_observation_world", {
      world,
      place,
      operationContext: this.context(),
    });
  }
  createObservationPlace(
    worldId: string,
    worldRevision: number,
    place: Place,
    operationContext: Snapshot["operationContext"],
  ) {
    return this.call<void>("create_observation_place", {
      worldId,
      worldRevision,
      place,
      operationContext,
    });
  }
  async selectObservationScope(destination: ObservationDestination) {
    const operationContext = this.context();
    this.contextVersion++;
    await this.call<void>("select_observation_scope", {
      destination,
      operationContext,
    });
    this.operationContext = null;
    this.currentWorldId = null;
  }
  gardenDetail(target: GardenTarget) {
    return this.call<GardenDetail | null>("garden_detail", { target });
  }
  editGardenDefinition(
    target: GardenTarget,
    versions: GardenVersions,
    edit: GardenEdit,
    operationContext: Snapshot["operationContext"],
  ) {
    return this.call<void>("edit_garden_definition", {
      commandId: this.commandId(),
      target,
      versions,
      edit,
      operationContext,
    });
  }
  correctGardenWorld(
    worldId: string,
    versions: GardenVersions,
    markdown: string,
    operationContext: Snapshot["operationContext"],
  ) {
    return this.call<void>("correct_garden_world", {
      worldId,
      versions,
      markdown,
      operationContext,
    });
  }
  saveGardenVigor(
    worldId: string,
    revision: number,
    value: Vigor,
    operationContext: Snapshot["operationContext"],
  ) {
    return this.call<void>("save_garden_vigor", {
      commandId: this.commandId(),
      worldId,
      revision,
      value,
      operationContext,
    });
  }
  saveWorld(value: World) {
    return this.change(
      { kind: "World", value },
      `world:${value.id}`,
      value.revision,
    );
  }
  correctDefinition(
    kind: "World" | "Soul",
    id: string,
    revision: number,
    markdown: string,
    operationContext: Snapshot["operationContext"],
  ) {
    return this.call<void>("correct_definition", {
      kind,
      id,
      revision,
      markdown,
      operationContext,
    });
  }
  savePlace(value: Place) {
    return this.change(
      { kind: "Place", value },
      `place:${value.id}`,
      value.revision,
    );
  }
  saveAgent(value: Agent) {
    return this.change(
      { kind: "Agent", value },
      `agent:${value.id}`,
      value.revision,
    );
  }
  saveGenerationTimeout(
    connectionId: string,
    revision: number,
    expectedSeconds: number,
    seconds: number,
  ) {
    return this.call<void>("save_generation_timeout", {
      connectionId,
      revision,
      expectedSeconds,
      seconds,
    });
  }
  saveConnection(value: Connection) {
    return this.change(
      { kind: "Connection", value },
      `connection:${value.id}`,
      value.revision,
    );
  }
  async deleteResident(
    operationId: string,
    target: ResidentDeletionTarget,
    operationContext: Snapshot["operationContext"],
  ) {
    this.contextVersion++;
    try {
      await this.call<void>("delete_resident", {
        operationId,
        target,
        operationContext,
      });
    } finally {
      this.operationContext = null;
      this.contextVersion++;
    }
  }
  async deleteGardenTarget(
    target: GardenDeletionGuard,
    operationContext: Snapshot["operationContext"],
  ) {
    this.contextVersion++;
    try {
      await this.call<void>("delete_garden_target", {
        target,
        operationContext,
      });
    } finally {
      this.operationContext = null;
      this.currentWorldId = null;
    }
  }
  saveDefaultResidentModel(profileId: string | null, revision: number) {
    return this.call<void>("save_default_resident_model", {
      profileId,
      revision,
      operationContext: this.context(),
    });
  }
  deleteProfile(id: string, revision: number) {
    return this.call<void>("delete_profile", {
      id,
      revision,
      operationContext: this.context(),
    });
  }
  saveProfile(value: Profile) {
    return this.change(
      { kind: "Profile", value },
      `profile:${value.id}`,
      value.revision,
    );
  }
  async reviewResidentRegistration(value: ResidentRegistration) {
    const operationContext = this.context();
    const review = await this.call<
      Omit<ResidentRegistrationReview, "operationContext">
    >("review_resident_registration", { ...value, operationContext });
    return { ...review, operationContext };
  }
  registerResident(
    value: ResidentRegistration,
    review: ResidentRegistrationReview | null,
  ) {
    return this.call<ResidentRegistrationReceipt>("register_resident", {
      ...value,
      confirmation: review?.confirmation ?? null,
      operationContext: review?.operationContext ?? this.context(),
    });
  }
  setMember(agentId: string, present: boolean) {
    const target = `membership:${agentId}`;
    const preview = this.targets.get(target)?.preview;
    const revision =
      preview?.kind === "Member"
        ? preview.value.revision
        : (this.members.get(agentId) ?? 0);
    return this.change(
      { kind: "Member", value: { agentId, present, revision } },
      target,
      revision,
    );
  }
  async introduceTheme(text: string) {
    return this.call<void>("apply_change", {
      commandId: this.commandId(),
      value: { kind: "Theme", value: { text } },
      expectedAccepted: 0,
      expectedApplied: 0,
      worldScope: this.worldScope(),
    });
  }
  async introduceScene({
    commandId,
    worldId,
    placeId,
    operationContext,
    text,
  }: SceneSubmission) {
    return this.call<void>("apply_change", {
      commandId,
      value: { kind: "Scene", value: { worldId, placeId, text } },
      expectedAccepted: 0,
      expectedApplied: 0,
      worldScope: { worldId, operationContext },
    });
  }
  async control(action: "Start" | "Pause" | "Stop") {
    if (action === "Start")
      return this.call<void>("simulation_control", {
        action,
        operationContext: this.context(),
      });
    if (action === "Stop") {
      this.contextVersion++;
      this.operationContext = null;
    }
    return this.call<void>("simulation_control", { action });
  }
  care(worldId: string) {
    return this.call<{ commandId: string; eligible: number; excluded: number }>(
      "care",
      { commandId: this.commandId(), worldId },
    );
  }
  dismissBudgetAlert(worldId: string, periodId: string, alertRevision: number) {
    return this.call<void>("dismiss_budget_alert", {
      worldId,
      periodId,
      alertRevision,
    });
  }
  configureWorldVigor(worldId: string, revision: number, value: Vigor) {
    return this.call("save_world_vigor", {
      commandId: this.commandId(),
      worldId,
      revision,
      value,
    });
  }
  configureWorld(worldId: string, revision: number, value: WorldConfiguration) {
    return this.call("save_world_tokens", {
      commandId: this.commandId(),
      worldId,
      revision,
      value,
    });
  }
  renewWorldPeriod(worldId: string, revision: number) {
    return this.call("renew_world_period", {
      commandId: this.commandId(),
      worldId,
      revision,
    });
  }
  saveTokenModel(value: TokenModelSetting, formatCandidateId?: string) {
    return this.call<{ revision: number }>("save_token_model", {
      commandId: this.commandId(),
      value,
      formatCandidateId,
    });
  }
  enableNativeMode(revision: number) {
    return this.call<void>("enable_native", {
      commandId: this.commandId(),
      revision,
    });
  }
  private async credential(
    command: "set_credential" | "delete_credential",
    target: CredentialTarget,
    secret?: string,
  ) {
    const bytes = new TextEncoder().encode(
      JSON.stringify({
        ...target,
        commandId: this.commandId(),
        ...(secret === undefined ? {} : { secret }),
      }),
    );
    try {
      return await this.call<CredentialReceipt>(command, bytes);
    } finally {
      bytes.fill(0);
    }
  }
  setCredential(target: CredentialTarget, secret: string) {
    return this.credential("set_credential", target, secret);
  }
  deleteCredential(target: CredentialTarget) {
    return this.credential("delete_credential", target);
  }
  reviewRoute(
    connectionId: string,
    connectionRevision: number,
    networkInterface: number | null,
  ) {
    return this.call<RouteReview>("review_connection_route", {
      connectionId,
      connectionRevision,
      networkInterface,
    });
  }
  approveRoute(reviewId: string, consent: PlaintextConsent) {
    return this.call("approve_connection_route", {
      commandId: this.commandId(),
      reviewId,
      consent,
    });
  }
  async listConnectionModels(connectionId: string, connectionRevision: number) {
    const operationContext = this.context();
    return this.call<DiscoveredModel[]>("list_connection_models", {
      requestId: this.commandId(),
      connectionId,
      connectionRevision,
      operationContext,
    });
  }
  async assessStamina(agentId: string) {
    return this.call<void>("assess_stamina", {
      agentId,
      operationContext: this.context(),
    });
  }
  async assessMemoryTraits(
    agentId: string,
    consent: import("../resourceApplication.js").MemoryTraitConsent,
  ) {
    return this.call<void>("assess_memory_traits", {
      agentId,
      consent,
      operationContext: this.context(),
    });
  }
  reviewStaminaRetry(agentId: string, oldExecutionId: string) {
    return this.call<StaminaRetryReview>("review_stamina_retry", {
      agentId,
      oldExecutionId,
    });
  }
  approveStaminaRetry(reviewId: string) {
    return this.call("approve_stamina_retry", {
      commandId: this.commandId(),
      reviewId,
    });
  }
  executeStaminaRetry(reviewId: string) {
    return this.call<void>("execute_stamina_retry", { reviewId });
  }
  reviewModelFormat(request: ModelFormatRequest) {
    return this.call<ModelFormatReview>("review_model_format", {
      ...request,
      operationContext: this.context(),
    });
  }
  cancelModelFormatReview(reviewId: string) {
    return this.call<void>("cancel_model_format_review", { reviewId });
  }
  executeModelFormat(reviewId: string) {
    return this.call<ModelFormatResult>("execute_model_format", {
      commandId: this.commandId(),
      operationContext: this.context(),
      reviewId,
    });
  }
  reviewProbe(profileId: string, maxTokens: string) {
    return this.call<ProbeReview>("review_connection_probe", {
      profileId,
      maxTokens,
    });
  }
  approveProbe(reviewId: string) {
    return this.call("approve_connection_probe", {
      commandId: this.commandId(),
      reviewId,
    });
  }
  executeProbe(reviewId: string) {
    return this.call<void>("execute_connection_probe", { reviewId });
  }
  reviewMemoryRecovery(jobId: string, action: "Continue" | "Reevaluate") {
    return this.call<MemoryReview>("review_memory_recovery", {
      jobId,
      choice: { action },
    });
  }
  approveMemoryRecovery(reviewId: string) {
    return this.call("approve_memory_recovery", {
      commandId: this.commandId(),
      reviewId,
    });
  }
  executeMemoryRecovery(reviewId: string) {
    return this.call<void>("execute_memory_recovery", { reviewId });
  }
  reviewClock() {
    return this.call<ClockReview>("review_clock");
  }
  approveClock(reviewId: string) {
    return this.call("approve_clock", {
      commandId: this.commandId(),
      reviewId,
    });
  }
  reviewUsage(executionId: string, value: { input: string; output: string }) {
    return this.call<UsageReview>("review_usage", { executionId, value });
  }
  approveUsage(reviewId: string) {
    return this.call("approve_usage", {
      commandId: this.commandId(),
      reviewId,
    });
  }
}
