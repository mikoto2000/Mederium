/** Generation-2 public protocol. Native owns every rule and quantity. */
export type WorldUsageChartQuery = { worldId: string; periodId: string };
export type WorldUsagePoint = { atMs: number; consumed: string };
export type WorldUsageSeries = {
  intervalMs: number | null;
  points: WorldUsagePoint[];
};
export type WorldUsageChart = WorldUsageChartQuery & {
  revision: number;
  limit: string | null;
  consumed: string;
  pending: boolean;
  series: WorldUsageSeries | null;
};
export type UsageQuery = {
  worldId: string;
  fromMs: string;
  toMs: string;
  connectionId: string | null;
  modelId: string | null;
  page: number;
  pageSize: number;
};
export type UsageRow = {
  requestId: string;
  generationTimeoutMs?: number;
  generationElapsedMs?: number;
  generationTransportFailure?: string;
  decisionFailure?: { code: string; field: string | null };
  decisionTurnId?: string;
  worldId: string;
  periodId: string | null;
  acceptedMs: string;
  category: string;
  purpose: string | null;
  scope: string;
  connectionId: string;
  connectionName: string;
  modelId: string | null;
  modelName: string | null;
  transmission: string;
  usageStatus: string;
  input: string | null;
  output: string | null;
  total: string | null;
  countTowardsWorldBudget: boolean | null;
  budgetCharged: string | null;
  inputSource: string | null;
  outputSource: string | null;
  cachedInput: string | null;
  reasoningOutput: string | null;
  settlement: string;
};
export type UsageGroup = {
  category: string;
  purpose: string | null;
  cachedInput: string | null;
  reasoningOutput: string | null;
  scope: string;
  connectionId: string;
  connectionName: string;
  modelId: string | null;
  modelName: string | null;
  requests: string;
  metadataRequests: string;
  transmissionUnknown: string;
  usageUnknown: string;
  measured: string;
  estimated: string;
  partial: string;
  input: string;
  output: string;
  total: string;
  budgetCharged: string;
  budgetExcluded: string;
};
export type UsageReport = {
  rows: UsageRow[];
  groups: UsageGroup[];
  rowCount: string;
  knownTotal: string;
  budgetCharged: string;
  budgetExcluded: string;
};
export type World = {
  id: string;
  name: string;
  markdown: string;
  revision: number;
  intervalSeconds: number;
};
export type Place = {
  id: string;
  worldId: string;
  name: string;
  markdown: string;
  revision: number;
};
export type Agent = {
  id: string;
  worldId: string;
  name: string;
  markdown: string;
  revision: number;
  modelProfileId: string | null;
  iconDataUrl?: string | null;
};
export type Connection = {
  id: string;
  name: string;
  url: string;
  authMode: string;
  revision: number;
};
export type Profile = {
  id: string;
  connectionId: string;
  modelId: string;
  contextLimit: number;
  maxOutput: number;
  countTowardsWorldBudget?: boolean;
  verification: string;
  source: string;
  confirmedAt: string;
  revision: number;
};
export type Catalog = {
  world: World | null;
  place: Place | null;
  agents: Agent[];
  connections: Connection[];
  profiles: Profile[];
};
export type SampleDraft = {
  world: { name: string; markdown: string };
  place: { name: string; markdown: string };
  agents: [
    { name: string; markdown: string },
    { name: string; markdown: string },
    { name: string; markdown: string },
  ];
};
export type Membership = {
  agentId: string;
  present: boolean;
  revision: number;
};
export type ResourceChange =
  | { kind: "World"; value: World }
  | { kind: "Place"; value: Place }
  | { kind: "Agent"; value: Agent }
  | { kind: "Connection"; value: Connection }
  | { kind: "Profile"; value: Profile }
  | { kind: "Member"; value: Membership }
  | { kind: "Theme"; value: { text: string } }
  | { kind: "Scene"; value: SceneDescription };
type SceneDescription = { worldId: string; placeId: string; text: string };
export type SceneDraft = SceneDescription & {
  operationContext: Snapshot["operationContext"];
};
export type SceneSubmission = SceneDraft & { commandId: string };
export type TargetVersion = {
  target: string;
  acceptedRevision: number;
  appliedRevision: number;
  preview: ResourceChange | null;
};
export type Gauge = { ratio: number | null; label: string };
export type MemoryTraitConsent = {
  assessmentRevision: string;
  priorUnknownExecutionId?: string;
};
export type Resident = {
  id: string;
  gauge: Gauge;
  assessmentState: string;
  placeId?: string | null;
  activity: string | null;
  canAssess: boolean;
  assessmentExecutionId: string | null;
  memoryAssessmentExecutionId?: string;
  memoryAssessmentRevision?: string | null;
  memoryUnknownExecutionId?: string | null;
  memoryAssessmentState?:
    | "Pending"
    | "Provisional"
    | "Assessed"
    | "Failed"
    | "ReviewRequired"
    | "SettlementRequired"
    | "SettledUnapplied";
  memoryTraits?: {
    origin: string;
    shortCapacity: number;
    longCapacity: number;
    shortLevel: number | null;
    longLevel: number | null;
    shortBasis: string | null;
    longBasis: string | null;
  } | null;
};
export type WorldConfiguration = {
  mode: "Capped" | "Uncapped";
  limit: string | null;
  cycle: "Daily" | "Monthly" | "Manual";
  timezone: string;
  alertEnabled: boolean;
  alertThreshold: number;
};
export type WorldTokens = WorldConfiguration & {
  alertRevision: number;
  worldId: string;
  consumed: string;
  revision: number;
  periodId: string;
  startsMs: number;
  endsMs: number | null;
  effectiveCycle: string;
  effectiveTimezone: string;
  available: string | null;
  signedRemaining: string | null;
  consumptionBasisPoints: string | null;
  overspent: string | null;
  admissionBlocked: boolean;
};
export type ReasoningMode =
  | "default"
  | "nonReasoning"
  | "minimal"
  | "low"
  | "medium"
  | "high"
  | "xhigh"
  | "max";
export type PurposeReasoning = {
  support: "unknown" | "unsupported" | "responsesNone";
  decision: ReasoningMode;
  utterance: ReasoningMode;
  summary: ReasoningMode;
  confirmed?: {
    source:
      | "officialSpecification"
      | "userConfirmed"
      | "approvedObservation"
      | "modelFormatCheck";
    efforts: Exclude<ReasoningMode, "default">[];
  };
};
export type TokenModelSetting = {
  profileId: string;
  profileRevision: number;
  connectionRevision: number;
  revision: number;
  modelName: string;
  adapter: string;
  inputMethod: string;
  totalOutputConfirmed: boolean;
  reasoning?: PurposeReasoning;
  evidenceSource: string;
};
export type Vigor = "Calm" | "Moderate" | "Lively";
export type BudgetAlertNotice = {
  worldId: string;
  periodId: string;
  alertRevision: number;
  threshold: number;
  capacity: string;
  available: string;
};
export type Settings = {
  budgetAlerts: BudgetAlertNotice[];
  worldVigor: { worldId: string; value: Vigor; revision: number } | null;
  retiredUsageWorldIds?: string[];
  worldTokens: WorldTokens | null;
  tokenModels: TokenModelSetting[];
  nativeMode: boolean;
  modeRevision: number;
  clockReview: string | null;
  clockRevision: number;
};
export type CredentialTarget = {
  connectionId: string;
  connectionRevision: number;
  credentialRevision: number;
};
export type CredentialReceipt = {
  revision: number;
  replayed: boolean;
  cleanupPending: boolean;
};
export type RouteReview = {
  reviewId: string;
  connectionId: string;
  connectionRevision: number;
  approvalRevision: number;
  url: string;
  addresses: string[];
  network: string;
  interface: number | null;
  authMode: string;
  plaintext: boolean;
  expiresInMs: number;
};
export type PlaintextConsent = "Denied" | "BodyOnly" | "DedicatedKeyAndBody";
export type FiniteReview = {
  reviewId: string;
  executionId: string;
  maxTokens: string;
  maxMetadataRequests: number;
  maxGenerations: number;
  expiresAtMs: number;
};
export type ModelFormatRequest = {
  profileId: string;
  profileRevision: number;
  connectionRevision: number;
  tryNone: boolean;
};
export type ModelFormatReview = {
  reviewId: string;
  baseUrl: string;
  connectionName: string;
  modelId: string;
  instructions: string;
  input: string;
  outputLimit: number;
  perTrialTokens: string;
  maxTokens: string;
  maxGenerations: number;
  tryNone: boolean;
  expiresAtMs: number;
};
export type ModelFormatAttempt = {
  trial: "responses" | "chatCompletions" | "responsesNone";
  executionId: string;
  httpStatus: number | null;
  reason:
    | "accepted"
    | "formatUnsupported"
    | "authentication"
    | "endpointOrModelUnknown"
    | "rateLimited"
    | "providerUnavailable"
    | "providerRejected"
    | "invalidResponse"
    | "securityRejected"
    | "timeout"
    | "interrupted"
    | "conditionsChanged";
  accepted: boolean;
  accounting: "settled" | "unknown" | "overrun" | "unavailable";
  total: string | null;
  reportedInput: string | null;
  reportedOutput: string | null;
  reasoningTokens: string | null;
};
export type ModelFormatCandidate = {
  id: string;
  adapter: "OpenAIResponses" | "OpenAIChatCompletions";
  summaryNonReasoning: boolean;
};
export type ModelFormatResult = {
  attempts: ModelFormatAttempt[];
  candidate: ModelFormatCandidate | null;
  stoppedBeforeSecond: boolean;
};
export type ProbeReview = {
  budget: FiniteReview;
  connectionName: string;
  modelId: string;
  modelName: string;
  retainedProbeTokens: string;
};
export type StaminaRetryReview = Omit<
  FiniteReview,
  "maxTokens" | "maxMetadataRequests"
> & {
  oldExecutionId: string;
};
export type MemoryReview = {
  reviewId: string;
  jobId: string;
  agentId: string;
  maxGenerations: number;
  maxMetadataRequests: number;
  maxTokens: string;
  connectionName: string;
  modelId: string;
  modelName: string;
  expiresAtMs: number;
};
export type ClockReview = {
  reviewId: string;
  reason: string;
  candidateUtcMs: number;
  grants: {
    worldId: string;
    startsMs: number;
    endsMs: number | null;
    capacity: string | null;
  }[];
};
export type UsageReview = {
  reviewId: string;
  executionId: string;
  total: string;
  input: string;
  output: string;
  inputSource: string;
  outputSource: string;
  source: string;
};
export type AccountingExecution = {
  executionId: string;
  worldId: string | null;
  worldName: string | null;
  connectionName: string;
  modelId: string;
  modelName: string;
  scope: string;
  status: string;
  input: string | null;
  output: string | null;
  total: string | null;
  usageRevision: number;
};
export type DiscoveredModel = {
  id: string;
  contextLimit: number | null;
  maxOutput: number | null;
};
export type ModelPreparationStatus =
  | "ModelContract"
  | "EnableSending"
  | "ApproveRoute"
  | "RegisterCredential"
  | "CheckResponse"
  | "Ready";
type ResidentPreparation = {
  agentId?: string;
  name: string;
  reason: string;
  responseCheckProfileId?: string;
};
export type ObservationPlace = { id: string; name: string; revision: number };
export type ObservationWorld = {
  id: string;
  name: string;
  revision: number;
  selectedPlaceId: string | null;
  places: ObservationPlace[];
};
export type LocalTransferKind = "Relocate" | "Copy" | "Move";
export type LocalTransferSource = {
  residentId: string;
  residentRevision: number;
  scope: ObservationDestination;
};
export type ObservationStopTarget = {
  worldId: string;
  placeId: string;
  runGeneration: string;
};
export type ObservationDestination = {
  worldId: string;
  worldRevision: number;
  placeId: string;
  placeRevision: number;
};
export type Snapshot = {
  observationOpenRequest?: string;
  observationOpenTarget?: ObservationStopTarget | null;
  residentFileSupport?: "definition" | "memory";
  worldSetAvailable?: boolean;
  observationWorlds?: ObservationWorld[];
  observationGeneration?: string;
  observationSettlementExecutionId?: string | null;
  activeProbeReviewId?: string | null;
  modelPreparation?: { profileId: string; status: ModelPreparationStatus }[];
  connectionDiscovery?: {
    connectionId: string;
    connectionRevision: number;
    approvalRevision: number | null;
  }[];
  setupResidents?: { agentId: string; status: string }[];
  observationPreparation?: "Active" | "Incomplete" | "Ready" | "BudgetWaiting";
  officialResponsesConnectionIds: string[];
  operationContext: { sessionId: string; epoch: string };
  appVersion: string;
  localEvaluationAvailable?: boolean;
  browserStorageDisabled: boolean;
  realInferenceEnabled: boolean;
  startPreparation?: string[];
  residentPreparation?: ResidentPreparation[];
  credentialStorageEnabled: boolean;
  automaticRunEnabled: boolean;
  lifecycle: string;
  turnTiming:
    | { kind: "waiting"; remainingMs: number }
    | {
        kind: "retryWaiting";
        attempt: number;
        maximum: number;
        remainingMs: number;
      }
    | { kind: "processing" }
    | null;
  runIntent: boolean;
  busy: boolean;
  lastError: string | null;
  catalog: Catalog;
  editingCatalog: Catalog;
  residents: Resident[];
  memberships: Membership[];
  editingMemberships: Membership[];
  targets: TargetVersion[];
  timeline: PublishedEvent[];
  timelineHasOlder: boolean;
  themes: { id: string; text: string }[];
  themesOmitted: boolean;
  pending: {
    id: string;
    target: string;
    status: string;
    safeCode: string | null;
  }[];
  settings: Settings;
  legacyDataPresent: boolean;
  credentialStates: {
    connectionId: string;
    metadata: {
      revision: number;
      connectionRevision: number;
      state: string;
      cleanupPending: boolean;
    };
  }[];
  memoryNotices: {
    agentId: string;
    jobId: string;
    status: string;
    failure?: "MemorySourceRangeLimit" | null;
    recovery: "SettingsChanged" | "ReplanNeeded" | "Incomplete";
  }[];
  accountingExecutions: AccountingExecution[];
  generationTimeouts?: Record<string, number>;
  recoveryResponseCheckConnectionIds?: string[];
};
export type LocalEvaluationView = {
  fixture: string;
  resident: string;
  maxTurns: number;
  cost: number;
  destination: string | null;
  storageRoot: string;
  run: {
    trialId: string;
    state:
      | "running"
      | "stopping"
      | "completed"
      | "stopped"
      | "interrupted"
      | "storageFailed";
    directory: string;
    resultPath: string | null;
    turns: {
      number: number;
      outcome: "spoken" | "silent";
      speech: string | null;
      activity: string;
    }[];
  } | null;
};

export type SelectedEvaluationSelection = {
  worldId: string;
  placeId: string;
  residentId: string;
  profileId: string;
  maxTurns: number;
};

export type EvaluationRetryPolicy = {
  maxRetries: number;
  waitSeconds: number[];
  primaryLimit: number;
  requestLimit: number;
  purposes: Record<
    "Stamina" | "MemoryTraits" | "Decision" | "Utterance" | "Summary",
    { primaryLimit: number; requestLimit: number }
  >;
};

export type SelectedEvaluationPreview = {
  plan: {
    definitions: Record<
      "world" | "place" | "resident",
      Pick<World, "id" | "revision" | "name" | "markdown">
    >;
    model: {
      name: string;
      destination: string;
      adapter: string;
      generationTimeoutSeconds: number;
    };
    maxTurns: number;
    requestLimit: number;
    tokenLimit: number;
    turnIntervalSeconds: number;
    deadlineSeconds: number;
    retryPolicy: EvaluationRetryPolicy;
    costCeiling: { currency: string | null; amountMicros: number | null };
  };
  confirmation: string;
  problem: string | null;
  storageRoot: string;
  dataScope: string[];
};

export type SelectedEvaluationRun = {
  trialId: string;
  state:
    | "running"
    | "stopping"
    | "completed"
    | "stopped"
    | "budget"
    | "anomaly"
    | "interrupted"
    | "missing"
    | "storageFailed";
  stopReason?: string;
  maxTurns: number;
  turns: {
    number: number;
    outcome: "spoken" | "silent";
    speech: string | null;
    activity: string | null;
  }[];
  resultPath: string | null;
  directory: string;
};

export type EvaluationDefinition = { name: string; markdown: string };
export type ComparisonEvaluationSelection = {
  formatVersion: 1;
  conditions: [
    { world: EvaluationDefinition; place: EvaluationDefinition },
    { world: EvaluationDefinition; place: EvaluationDefinition },
  ];
  differences: ("world" | "place")[];
  residents: [
    { residentKey: string; soul: EvaluationDefinition },
    { residentKey: string; soul: EvaluationDefinition },
    { residentKey: string; soul: EvaluationDefinition },
  ];
  profileId: string;
  repetitions: number;
  maxTurns: number;
  turnIntervalSeconds: number;
};

type ComparisonLimits = {
  requests: number;
  tokens: number;
  deadlineSeconds: number;
};
export type ComparisonEvaluationPreview = Omit<
  SelectedEvaluationPreview,
  "plan"
> & {
  plan: {
    definitionId: string;
    definition: ComparisonEvaluationSelection;
    model: SelectedEvaluationPreview["plan"]["model"] & {
      revision: number;
      connectionRevision: number;
      contractRevision: number;
      contextLimit: number;
      maxOutput: number;
    };
    reasoning: Pick<PurposeReasoning, "decision" | "utterance" | "summary">;
    measurementMethod: "LocalApproximation" | null;
    retryPolicy: EvaluationRetryPolicy;
    order: { condition: "A" | "B"; repetition: number }[];
    costCeiling: 0 | null;
    perTrial: ComparisonLimits & {
      preparationRequests: number;
      turnRequests: number;
      memoryRequests: number;
    };
    total: ComparisonLimits & { trials: number };
  };
};
export type ComparisonEvaluationImport = {
  importId: string;
  plannedEndAt: string;
  plannedEndUtcMs: number;
  mismatches: {
    field: string;
    expected: string | null;
    actual: string | null;
  }[];
  preview: ComparisonEvaluationPreview;
};

export type ComparisonEvaluationRun = {
  comparisonId: string;
  state: SelectedEvaluationRun["state"] | "unconfirmed";
  stopReason?: string;
  directory: string;
  resultPath: string | null;
  trials: {
    trialId: string;
    condition: "A" | "B";
    repetition: number;
    state: SelectedEvaluationRun["state"] | "unstarted" | "unconfirmed";
    normalTurns: number;
    maxTurns: number;
  }[];
};

export interface ResidentRegistration {
  commandId: string;
  value: Agent;
  assessWhenReady: boolean;
  assessMemoryTraits: boolean;
}
export interface ResidentRegistrationReview {
  confirmation: string | null;
  recipient: { connection: string; url: string; model: string } | null;
  operationContext: Snapshot["operationContext"];
}
export type RegistrationEvaluation =
  "NotSelected" | "NotSent" | "CheckResult" | "ReviewAccounting";
export interface ResidentRegistrationReceipt {
  agentId: string;
  replayed: boolean;
  stamina: RegistrationEvaluation;
  memoryTraits: RegistrationEvaluation;
}

export type PublishedEvent = {
  sequence: number;
  sequenceKey: string;
  turnNumber: number;
  kind: string;
  text: string;
  speaker: string | null;
  speakerId: string | null;
};

export type ObservationPage = { events: PublishedEvent[]; hasOlder: boolean };
export type ObservationScope = { worldId: string; placeId: string };
export type ObservationHistoryDestination = ObservationScope & {
  sequenceKey: string;
};
export type ObservationSearchCriteria = {
  keyword: string | null;
  agentId: string | null;
  firstTurn: string | null;
  lastTurn: string | null;
};
export type ObservationSearchPage = ObservationPage & {
  residents: { id: string; name: string }[];
};
export type ResidentFileKind = "definition" | "copy";
export type ResidentFileTarget = {
  worldId: string;
  worldRevision: number;
  placeId: string;
  placeRevision: number;
  operationContext: Snapshot["operationContext"];
};
export type ResidentFileRegistration = {
  residentId: string;
  worldId: string;
  placeId: string;
  worldName: string | null;
  placeName: string | null;
  deleted: boolean;
};
export type ResidentImportPreview = {
  id: string;
  kind: ResidentFileKind;
  name: string;
  soul: string;
  iconDataUrl: string | null;
  worldName: string;
  placeName: string;
  sameName: boolean;
  existing: ResidentFileRegistration | null;
};
export interface ResidentFiles {
  readonly memoryAvailable: boolean;
  exportResident(
    target: ResidentFileTarget,
    residentId: string,
    residentRevision: number,
    kind: ResidentFileKind,
  ): Promise<boolean>;
  previewImport(
    target: ResidentFileTarget,
  ): Promise<ResidentImportPreview | null>;
  cancelImport(previewId: string): Promise<void>;
  acceptImport(
    previewId: string,
    additionalCopy: boolean,
  ): Promise<ResidentFileRegistration>;
}

export type WorldSetScope = Omit<ResidentFileTarget, "operationContext">;
export type WorldSetReceipt = {
  worldId: string;
  placeId: string;
  worldName: string | null;
  deleted: boolean;
};
export type WorldSetPreview = {
  id: string;
  version: number;
  name: string;
  places: {
    name: string;
    initial: boolean;
    residents: {
      name: string;
      staminaAssessed: boolean;
      memoryAssessed: boolean;
    }[];
  }[];
  sameName: boolean;
  existing: WorldSetReceipt | null;
};
export interface WorldSets {
  previewExport(scope: WorldSetScope): Promise<WorldSetPreview>;
  save(previewId: string): Promise<boolean>;
  previewImport(
    scope: WorldSetScope | null,
    sampleId?: string,
  ): Promise<WorldSetPreview | null>;
  cancel(previewId: string): Promise<void>;
  accept(
    previewId: string,
    additionalCopy: boolean,
    name: string | null,
  ): Promise<WorldSetReceipt>;
}

export interface ResourceApplicationService {
  companion?: import("./companionApplication.js").CompanionService;
  evaluationHistory(offset: number): Promise<{
    entries: import("./EvaluationResumeControls.js").EvaluationHistoryEntry[];
    previous: number | null;
    next: number | null;
  }>;
  previewEvaluationResume(
    reference: import("./EvaluationResumeControls.js").EvaluationReference,
  ): Promise<import("./EvaluationResumeControls.js").EvaluationResumePreview>;
  confirmEvaluationResume(
    action: import("./EvaluationResumeControls.js").EvaluationResumeAction,
  ): Promise<void>;
  residentFiles?: ResidentFiles;
  worldSets?: WorldSets;
  previewComparisonEvaluation(
    selection: ComparisonEvaluationSelection,
  ): Promise<ComparisonEvaluationPreview>;
  importComparisonEvaluationPlan(): Promise<ComparisonEvaluationImport | null>;
  recheckComparisonEvaluationPlan(
    importId: string,
    selection: ComparisonEvaluationSelection,
  ): Promise<ComparisonEvaluationImport>;
  startComparisonEvaluation(
    selection: ComparisonEvaluationSelection,
    confirmation: string,
    confirmedUnmetered: boolean,
  ): Promise<ComparisonEvaluationRun>;
  comparisonEvaluationStatus(): Promise<ComparisonEvaluationRun | null>;
  stopComparisonEvaluation(): Promise<ComparisonEvaluationRun | null>;
  previewSelectedEvaluation(
    selection: SelectedEvaluationSelection,
  ): Promise<SelectedEvaluationPreview>;
  startSelectedEvaluation(
    selection: SelectedEvaluationSelection,
    confirmation: string,
    confirmedUnmetered: boolean,
  ): Promise<SelectedEvaluationRun>;
  selectedEvaluationStatus(): Promise<SelectedEvaluationRun | null>;
  stopSelectedEvaluation(): Promise<SelectedEvaluationRun | null>;
  localEvaluationStatus(): Promise<LocalEvaluationView>;
  startLocalEvaluation(): Promise<LocalEvaluationView>;
  stopLocalEvaluation(): Promise<LocalEvaluationView>;
  onObservationOpened?(open: () => void): () => void;
  worldUsageChart(query: WorldUsageChartQuery): Promise<WorldUsageChart>;
  queryUsage(query: UsageQuery): Promise<UsageReport>;
  exportUsage(query: UsageQuery): Promise<boolean>;
  repairKnownUsage(executionId: string, usageRevision: number): Promise<void>;
  snapshot(): Promise<Snapshot>;
  observationHistory(
    worldId: string,
    placeId: string,
    beforeSequence: string,
  ): Promise<ObservationPage>;
  searchObservationHistory(
    scope: ObservationScope,
    criteria: ObservationSearchCriteria | null,
    beforeSequence?: string,
  ): Promise<ObservationSearchPage>;
  observationContext(
    destination: ObservationHistoryDestination,
  ): Promise<ObservationPage>;
  sampleDefinitions(): Promise<SampleDraft>;
  loadSamples(value: SampleDraft): Promise<void>;
  transferLocalResident(
    operationId: string,
    source: LocalTransferSource,
    destination: ObservationDestination,
    kind: LocalTransferKind,
    operationContext: Snapshot["operationContext"],
  ): Promise<{ residentId: string; sourceRetired: boolean }>;
  createObservationWorld(world: World, place: Place): Promise<void>;
  selectObservationScope(destination: ObservationDestination): Promise<void>;
  saveWorld(value: World): Promise<void>;
  correctDefinition(
    kind: "World" | "Soul",
    id: string,
    revision: number,
    markdown: string,
    operationContext: Snapshot["operationContext"],
  ): Promise<void>;
  savePlace(value: Place): Promise<void>;
  saveAgent(value: Agent): Promise<void>;
  saveConnection(value: Connection): Promise<void>;
  saveGenerationTimeout(
    connectionId: string,
    revision: number,
    expectedSeconds: number,
    seconds: number,
  ): Promise<void>;
  deleteProfile(id: string, revision: number): Promise<void>;
  deleteWorld(
    id: string,
    revision: number,
    name: string,
    operationContext: Snapshot["operationContext"],
  ): Promise<void>;
  saveProfile(value: Profile): Promise<void>;
  reviewResidentRegistration(
    value: ResidentRegistration,
  ): Promise<ResidentRegistrationReview>;
  registerResident(
    value: ResidentRegistration,
    review: ResidentRegistrationReview | null,
  ): Promise<ResidentRegistrationReceipt>;
  setMember(agentId: string, present: boolean): Promise<void>;
  introduceTheme(text: string): Promise<void>;
  introduceScene(scene: SceneSubmission): Promise<void>;
  control(action: "Start" | "Pause" | "Stop"): Promise<void>;
  care(
    worldId: string,
  ): Promise<{ commandId: string; eligible: number; excluded: number }>;
  configureWorld(
    worldId: string,
    revision: number,
    value: WorldConfiguration,
  ): Promise<unknown>;
  dismissBudgetAlert(
    worldId: string,
    periodId: string,
    alertRevision: number,
  ): Promise<void>;
  configureWorldVigor(
    worldId: string,
    revision: number,
    value: Vigor,
  ): Promise<unknown>;
  renewWorldPeriod(worldId: string, revision: number): Promise<unknown>;
  saveTokenModel(
    value: TokenModelSetting,
    formatCandidateId?: string,
  ): Promise<{ revision: number }>;
  enableNativeMode(revision: number): Promise<void>;
  setCredential(
    target: CredentialTarget,
    secret: string,
  ): Promise<CredentialReceipt>;
  deleteCredential(target: CredentialTarget): Promise<CredentialReceipt>;
  reviewRoute(
    connectionId: string,
    connectionRevision: number,
    networkInterface: number | null,
  ): Promise<RouteReview>;
  approveRoute(reviewId: string, consent: PlaintextConsent): Promise<unknown>;
  listConnectionModels(
    connectionId: string,
    connectionRevision: number,
  ): Promise<DiscoveredModel[]>;
  assessStamina(agentId: string): Promise<void>;
  assessMemoryTraits(
    agentId: string,
    consent: MemoryTraitConsent,
  ): Promise<void>;
  reviewStaminaRetry(
    agentId: string,
    oldExecutionId: string,
  ): Promise<StaminaRetryReview>;
  approveStaminaRetry(reviewId: string): Promise<unknown>;
  executeStaminaRetry(reviewId: string): Promise<void>;
  reviewModelFormat(request: ModelFormatRequest): Promise<ModelFormatReview>;
  cancelModelFormatReview(reviewId: string): Promise<void>;
  executeModelFormat(reviewId: string): Promise<ModelFormatResult>;
  reviewProbe(profileId: string, maxTokens: string): Promise<ProbeReview>;
  approveProbe(reviewId: string): Promise<unknown>;
  executeProbe(reviewId: string): Promise<void>;
  reviewMemoryRecovery(
    jobId: string,
    action: "Continue" | "Reevaluate",
  ): Promise<MemoryReview>;
  approveMemoryRecovery(reviewId: string): Promise<unknown>;
  executeMemoryRecovery(reviewId: string): Promise<void>;
  reviewClock(): Promise<ClockReview>;
  approveClock(reviewId: string): Promise<unknown>;
  reviewUsage(
    executionId: string,
    value: { input: string; output: string },
  ): Promise<UsageReview>;
  approveUsage(reviewId: string): Promise<unknown>;
}
