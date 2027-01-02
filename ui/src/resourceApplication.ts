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
export type UsageKind =
  "Observation" | "Companion" | "Evaluation" | "Metadata" | "Other";
export type UsageHistoryFilter = {
  worldId: string;
  fromMs: string;
  toMs: string;
  connectionId: string | null;
  modelId: string | null;
  kind: UsageKind | null;
};
export type UsageHistoryCursor = {
  filter: UsageHistoryFilter;
  position: { acceptedMs: string; category: string; id: string };
};
export type UsageHistoryQuery = {
  filter: UsageHistoryFilter;
  after: UsageHistoryCursor | null;
};
export type UsageHistoryTotals = {
  known: string | null;
  reported: string;
  statement: string;
  estimated: string;
  unrecorded: string;
  requests: string;
  metadata: string;
  missing: string;
  partial: string;
  unresolved: string;
  transmissionUnknown: string;
};
export type UsageHistoryAttribution = {
  kind: UsageKind;
  purpose: string;
  connectionId: string | null;
  connectionName: string | null;
  profileId: string | null;
  modelId: string | null;
  modelName: string | null;
};
export type UsageHistoryRow = UsageHistoryAttribution & {
  acceptedMs: string;
  placeId: string | null;
  placeName: string | null;
  placeScope: "Unknown" | "Place" | "World";
  transmission: string;
  usageState: string;
  totalSource: string | null;
  settlement: string;
  input: string | null;
  output: string | null;
  total: string | null;
  inputSource: string | null;
  outputSource: string | null;
  cachedInput: string | null;
  reasoningOutput: string | null;
};
export type UsageHistoryPoint = {
  acceptedMs: string;
  known: string;
  confirmed: string;
};
export type UsageHistoryReport = {
  rows: UsageHistoryRow[];
  groups: (UsageHistoryAttribution & { totals: UsageHistoryTotals })[];
  totals: UsageHistoryTotals;
  points: UsageHistoryPoint[];
  rowCount: string;
  next: UsageHistoryCursor | null;
  companionAvailable: boolean;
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
export type PeriodUsageAccount = "World" | "Companion";
export type PeriodUsageScope = {
  worldId: string;
  account: PeriodUsageAccount;
  periodId: string;
};
export type UsageAdjustmentPeriod = {
  id: string;
  startsMs: string;
  endsMs: string | null;
  current: boolean;
};
export type UsageAdjustmentPeriods = {
  worldName: string | null;
  retired: boolean;
  periods: UsageAdjustmentPeriod[];
};
type UsageAdjustmentStatus =
  "None" | "Applied" | "NeedsReview" | "Resolved" | "Cancelled";
export type UsageAdjustmentHistory = {
  operationId: string;
  previousId: string | null;
  confirmedMs: string;
  delta: string | null;
  reason: string;
  settled: string;
  referenceAtConfirmation: string;
  coveredCount: number;
  coverageConfirmed: boolean;
};
export type UsageAdjustmentDetail = {
  settled: string;
  remaining?: string | null;
  unknown: number;
  knownUnsettled: number;
  reference: string;
  status: UsageAdjustmentStatus;
  latestDelta: string | null;
  canCancel: boolean;
  history: UsageAdjustmentHistory[];
  hasMore: boolean;
};
export type UsageAdjustmentDraft = {
  scope: PeriodUsageScope;
  change:
    | { kind: "Set"; delta: string; reason: string; coverageConfirmed: boolean }
    | { kind: "Cancel" };
};
export type UsageAdjustmentPreview = {
  confirmation: string;
  settled: string;
  before: string;
  after: string;
  coveredCount: number;
  status: UsageAdjustmentStatus;
};
export type UsageReviewPage = {
  executions: AccountingExecution[];
  hasMore: boolean;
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
export type ResidentDefinitionChange = Omit<Agent, "worldId">;
export type ManagedResident = {
  definition: Omit<ResidentDefinitionChange, "markdown"> & {
    markdown: string | null;
    worldId: string | null;
  };
  worldId: string | null;
  placeId: string | null;
  present: boolean;
  membershipRevision: number | null;
  assessmentState: string;
};
export type ResidentDeletionTarget = Pick<
  ManagedResident,
  "worldId" | "placeId" | "present" | "membershipRevision"
> &
  Pick<ResidentDefinitionChange, "id" | "revision">;
export type MembershipChange =
  | { kind: "Unassign" }
  | { kind: "World"; worldId: string; worldRevision: number }
  | { kind: "Place"; destination: ObservationDestination }
  | { kind: "Unplace" };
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
  assessmentBlockReason?: "InterruptedInPreviousWorld";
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
  defaultResidentModelProfileId: string | null;
  defaultResidentModelRevision: number;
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
export type ObservationParticipant = {
  id: string;
  name: string;
  iconDataUrl?: string | null;
};
export type ObservationPlace = {
  id: string;
  name: string;
  revision: number;
  participants: ObservationParticipant[];
};
export type ObservationWorld = {
  id: string;
  name: string;
  revision: number;
  selectedPlaceId: string | null;
  places: ObservationPlace[];
};
export type GardenTarget = { worldId: string; placeId?: string };
export type GardenVersions = {
  acceptedRevision: number;
  appliedRevision: number;
};
type GardenDeletionDefinition = {
  id: string;
  name: string;
  versions: GardenVersions;
};
export type GardenDeletionGuard = {
  world: GardenDeletionDefinition;
  place: GardenDeletionDefinition | null;
  places: [id: string, revision: number][];
  residents: [
    id: string,
    revision: number,
    placeId: string | null,
    present: boolean,
  ][];
};
export type GardenEdit =
  | { kind: "World"; name: string; intervalSeconds: number }
  | { kind: "Place"; name: string; markdown: string };
export type GardenResident = {
  id: string;
  name: string;
  placeId: string | null;
  present: boolean;
  iconDataUrl?: string | null;
};
export type GardenDetail = {
  world: World;
  place: Place | null;
  versions: GardenVersions;
  deletion: GardenDeletionGuard;
  pending: boolean;
  placeCount: number;
  vigor: { worldId: string; value: Vigor; revision: number };
  residents: GardenResident[];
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
export type ObservationWindowMode = "Normal" | "Compact";
export type Snapshot = {
  managedResidents?: ManagedResident[];
  observationWindowMode?: ObservationWindowMode;
  observationOpenRequest?: string;
  observationOpenTarget?: ObservationStopTarget | null;
  trayConfirmationSuppressed?: boolean;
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
  worldId: string | null;
  placeId: string | null;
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
  worldName: string | null;
  placeName: string | null;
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
    target: ResidentFileTarget | Pick<ResidentFileTarget, "operationContext">,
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
  includesPrivateMemory?: boolean;
  places: {
    name: string;
    initial: boolean;
    residents: {
      name: string;
      selectionKey?: string;
      staminaAssessed?: boolean;
      memoryAssessed?: boolean;
      initialMemory?: boolean;
    }[];
  }[];
  sameName: boolean;
  existing: WorldSetReceipt | null;
};
export type WorldSetMemoryReview = {
  id: string;
  worldName: string;
  plainZip: boolean;
  includesPrivateMemory: boolean;
  residents: {
    selectionKey: string;
    name: string;
    place: string;
    included: boolean;
  }[];
};
export interface WorldSets {
  previewExport(scope: WorldSetScope): Promise<WorldSetPreview>;
  save(previewId: string, residentKeys: string[]): Promise<boolean>;
  reviewExport(
    previewId: string,
    residentKeys: string[],
    memoryKeys: string[],
  ): Promise<WorldSetMemoryReview>;
  saveReviewed(previewId: string): Promise<boolean>;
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
  residentFiles?: ResidentFiles;
  worldSets?: WorldSets;
  onObservationOpened?(open: () => void): () => void;
  setObservationWindowMode?(mode: ObservationWindowMode): Promise<void>;
  worldUsageChart(query: WorldUsageChartQuery): Promise<WorldUsageChart>;
  queryUsageHistory(
    query: UsageHistoryQuery,
    signal?: AbortSignal,
  ): Promise<UsageHistoryReport>;
  exportUsageHistory(filter: UsageHistoryFilter): Promise<boolean>;
  queryUsage(query: UsageQuery): Promise<UsageReport>;
  exportUsage(query: UsageQuery): Promise<boolean>;
  adjustmentPeriods(
    worldId: string,
    account: PeriodUsageAccount,
  ): Promise<UsageAdjustmentPeriods>;
  adjustmentDetail(
    scope: PeriodUsageScope,
    page: number,
  ): Promise<UsageAdjustmentDetail>;
  previewPeriodAdjustment(
    draft: UsageAdjustmentDraft,
  ): Promise<UsageAdjustmentPreview>;
  confirmPeriodAdjustment(
    draft: UsageAdjustmentDraft,
    confirmation: string,
    operationId: string,
  ): Promise<UsageAdjustmentHistory>;
  exportPeriodAdjustments(scope: PeriodUsageScope): Promise<boolean>;
  queryUsageReview(worldId: string, page: number): Promise<UsageReviewPage>;
  repairKnownUsage(executionId: string, usageRevision: number): Promise<void>;
  snapshot(): Promise<Snapshot>;
  restoreTrayConfirmation(): Promise<void>;
  observationHistory(
    worldId: string,
    placeId: string,
    beforeSequence: string,
  ): Promise<ObservationPage>;
  sampleDefinitions(): Promise<SampleDraft>;
  loadSamples(value: SampleDraft): Promise<void>;
  saveManagedResident(
    operationId: string,
    definition: ResidentDefinitionChange,
    operationContext: Snapshot["operationContext"],
  ): Promise<void>;
  changeResidentMembership(
    operationId: string,
    id: string,
    revision: number,
    change: MembershipChange,
    operationContext: Snapshot["operationContext"],
  ): Promise<void>;
  deleteResident(
    operationId: string,
    target: ResidentDeletionTarget,
    operationContext: Snapshot["operationContext"],
  ): Promise<void>;
  transferLocalResident(
    operationId: string,
    source: LocalTransferSource,
    destination: ObservationDestination,
    kind: LocalTransferKind,
    operationContext: Snapshot["operationContext"],
  ): Promise<{ residentId: string; sourceRetired: boolean }>;
  createObservationWorld(world: World, place: Place): Promise<void>;
  createObservationPlace(
    worldId: string,
    worldRevision: number,
    place: Place,
    operationContext: Snapshot["operationContext"],
  ): Promise<void>;
  selectObservationScope(destination: ObservationDestination): Promise<void>;
  gardenDetail(target: GardenTarget): Promise<GardenDetail | null>;
  editGardenDefinition(
    target: GardenTarget,
    versions: GardenVersions,
    edit: GardenEdit,
    operationContext: Snapshot["operationContext"],
  ): Promise<void>;
  correctGardenWorld(
    worldId: string,
    versions: GardenVersions,
    markdown: string,
    operationContext: Snapshot["operationContext"],
  ): Promise<void>;
  saveGardenVigor(
    worldId: string,
    revision: number,
    value: Vigor,
    operationContext: Snapshot["operationContext"],
  ): Promise<void>;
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
  saveDefaultResidentModel(
    profileId: string | null,
    revision: number,
  ): Promise<void>;
  deleteGardenTarget(
    target: GardenDeletionGuard,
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
