export type DiscoveredModel = {
  id: string;
  contextLimit: number | null;
  maxOutput: number | null;
};
export type PlaySetupIssue = {
  targetId?: string | null;
  code: string;
  target: "world" | "residents" | "connections" | "budget";
  agentName: string | null;
};
export type World = {
  id: string;
  name: string;
  markdown: string;
  revision: number;
  intervalSeconds: number;
  memoryTurns: number;
  compressionPercent: number;
};
export type Place = {
  id: string;
  worldId: string;
  name: string;
  markdown: string;
  revision: number;
};
export type Agent = {
  iconDataUrl?: string | null;
  id: string;
  worldId: string;
  name: string;
  markdown: string;
  revision: number;
  modelProfileId: string | null;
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
  billingClass: string;
  verification: string;
  source: string;
  confirmedAt: string;
  revision: number;
};
export type ContractEvidence = {
  source: string;
  confirmedAtMs?: number;
  expiresAtMs?: number;
};
export type ConnectionTestReview = {
  reviewId: string;
  newExecutionId: string;
  previousExecutionId: string | null;
  connectionId: string;
  profileId: string;
  worldId: string;
  modelId: string;
  url: string;
  maxOutput: number;
  sample: string;
  holdRevision: number | null;
  expiresAtMs: number;
  additionalMoney: string | null;
  countedInputTokens?: string | null;
  reservations: { scope: string; unit: string; amount: string }[];
};
export type ConnectionTestReceipt = {
  methods?: ConnectionMethod | null;
  feeSource?: string | null;
  executionId: string;
  replayed: boolean;
  result: string;
  response: string | null;
  code: string | null;
};
export type ContractPricing =
  | { kind: "Unknown" }
  | { kind: "VerifiedNoCharge"; evidence: ContractEvidence }
  | {
      kind: "FixedRequest";
      moneyPerRequest: string;
      evidence: ContractEvidence;
    }
  | {
      kind: "Tokens";
      inputPerMillion: string;
      outputPerMillion: string;
      cache:
        | { kind: "NoDiscount" | "UnknownDiscount" }
        | { kind: "Discount"; moneyPerMillion: string };
      requestFee: string;
      rounding: string;
      allChargedComponentsKnown: boolean;
      evidence: ContractEvidence;
    };
export type ModelContractSetting = {
  review?: {
    capabilitiesRequired: boolean;
    pricingRequired: boolean;
    reasons: string[];
  } | null;
  id: string;
  profileRevision: number;
  connectionRevision: number;
  revision: number;
  spec: {
    adapter: string;
    outputParameter: string;
    capabilities: ContractEvidence;
    estimation: {
      policy: string;
      bytesPerToken: number;
      fixedOverheadTokens: number;
      safetyMarginTokens: number;
      evidence: ContractEvidence;
    };
    pricing: ContractPricing;
  };
};
export type Catalog = {
  world: World | null;
  place: Place | null;
  agents: Agent[];
  connections: Connection[];
  profiles: Profile[];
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
export type CredentialState = {
  connectionId: string;
  connectionRevision: number;
  revision: number;
  state: string;
  cleanupPending: boolean;
};
export type ActivityBudget = {
  id: string;
  accountId: string;
  unit: string;
  refill: string;
  capacity: string;
  timezone: string;
  newAccount: boolean;
  revision: number;
};
export type BudgetGrant = {
  id: string;
  unit: string;
  amount: string;
  revision: number;
};
export type GlobalBudget = {
  id: string;
  appDailyId: string;
  appMonthlyId: string;
  worldDailyId: string;
  worldMonthlyId: string;
  appDaily: string;
  appMonthly: string;
  worldDaily: string;
  worldMonthly: string;
  linked: boolean;
  applyCurrent: boolean;
  timezone: string;
  revision: number;
};
export type BudgetAccount = {
  id: string;
  scope: string;
  ownerKind: string;
  agentId: string | null;
  worldId: string | null;
  unit: string;
  refill: string;
  timezone: string;
  active: boolean;
  period: number;
  startsMs: number | null;
  endsMs: number | null;
  capacity: string;
  granted: string;
  consumed: string;
  held: string;
  carriedHolds: string;
  unknown: string;
  absorbedDebt: string;
  refundedDebt: string;
  unpaidDebt: string;
  available: string;
  energy?: number;
};
export type MoneyPolicyChoice = {
  profileRevision: number | null;
  connectionRevision: number | null;
  contractRevision: number | null;
  worldId: string;
  profileId: string | null;
  mode: "Protected" | "Uncapped";
  revision: number;
  confirmed: boolean;
};
export type ConnectionMethod = {
  profileId: string;
  requests: boolean;
  tokens: boolean;
  reason: string;
};
export type BudgetOverview = {
  moneyPolicy?: {
    mode: "Unconfigured" | "Protected" | "Uncapped";
    revision: number;
    approvedProfiles: string[];
  } | null;
  fees?: {
    knownNanoUsd: string;
    unknownRequests: number;
    estimatedRequests: number;
  };
  methods?: ConnectionMethod[];
  connectionTests?: ActivityBudget[];
  canConfigure?: boolean;
  timezone?: BudgetTimezone | null;
  timezoneTransitions?: {
    accountId: string;
    timezone: string;
    afterMs: number;
  }[];
  global: GlobalBudget | null;
  effectiveDaily: string | null;
  effectiveMonthly: string | null;
  activities: ActivityBudget[];
  accounts: BudgetAccount[];
};
export type BudgetTimezone = { id: string; timezone: string; revision: number };
export type BudgetCalendar = {
  review: string | null;
  highWaterMs: number | null;
  revision: number;
  observedUtcMs: number;
  canConfirm: boolean;
  cannotConfirm: string | null;
  grants: {
    accountId: string;
    scope: string;
    agentId: string | null;
    unit: string;
    granted: string;
    previousAvailable: string;
    retainedHolds: string;
    startsMs: number;
    endsMs: number;
  }[];
};
export type ControlAction = "start" | "resume" | "pause" | "stop" | "step";
export type SimulationSnapshot = {
  themeNotices?: { id: string; text: string }[];
  playBlocker?: string | null;
  pauseReason?:
    | "NativePreflightUnavailable"
    | "NativeInferenceFailed"
    | "NativeAllDecisionsFailed"
    | "NativeBudgetChanged"
    | "NetworkChanged"
    | "PowerInterrupted"
    | "ClockReview"
    | "AccountingFailure"
    | "MemoryReviewRequired"
    | null;
  inferenceMode?: { mode: "Mock" | "Native"; revision: number };
  lifecycle: string;
  runIntent: boolean;
  turnNumber: number;
  waitingMillis: number | null;
  continuousEnabled: boolean;
  allowedControls: ControlAction[];
  agents: {
    currentActivity?: string | null;
    iconDataUrl?: string | null;
    id: string;
    name: string;
    energy?: number;
    remainingRequests: number;
    grantedRequests?: number;
    consumedRequests?: number;
    heldRequests?: number;
    unknownRequests?: number;
    activity?: string;
    nativeActivity?: {
      unit: string;
      available: string;
      held: string;
      unknown: string;
    } | null;
  }[];
  timeline: {
    sequence: number;
    turnNumber: number;
    kind: string;
    text: string;
    speaker: string | null;
    speakerId?: string | null;
  }[];
};
export type MemoryNotice = {
  reason?: string;
  agentId: string;
  jobId: string | null;
  kind: string;
};
export type MemoryRecoveryChoice = { action: "Continue" | "Reevaluate" };
export type MemoryRecoveryReview = {
  reviewId: string;
  agentId: string;
  action: "Continue" | "Reevaluate";
  maxRequests: number;
  maxAuxiliaryRequests: number;
  worstMoneyNanoUsd: string | null;
  activityUnit: string;
  activityBound: string;
  oldHolds: { amount: string; state: string; unit: string }[];
  recipient: string | null;
  model: string | null;
};
export type MemoryRecoveryReceipt = { reviewId: string; replayed: boolean };
export type Snapshot = {
  appVersion?: string;
  playSetup?: PlaySetupIssue[];
  memoryNotices?: MemoryNotice[];
  accountingExecutions?: AccountingExecution[];
  credentialStates?: CredentialState[];
  editingConnectionTestBudgets?: ActivityBudget[];
  connectionOperationActive?: boolean;
  modelContracts?: ModelContractSetting[];
  editingBudgetTimezone?: BudgetTimezone | null;
  budgetCalendar?: BudgetCalendar;
  budgets?: BudgetOverview;
  editingGlobalBudget?: GlobalBudget | null;
  editingActivityBudgets?: ActivityBudget[];
  catalog: Catalog;
  editingCatalog?: Catalog;
  simulation?: SimulationSnapshot;
  memberships?: Membership[];
  editingMemberships?: Membership[];
  pending?: {
    id: string;
    target: string;
    status: string;
    safeCode: string | null;
  }[];
  lifecycle: string;
  runIntent: boolean;
  realInferenceEnabled: boolean;
  countedInferenceEnabled?: boolean;
  credentialStorageEnabled: boolean;
  automaticRunEnabled: boolean;
};
export type Membership = {
  agentId: string;
  present: boolean;
  revision: number;
};
export type AccountingExecution = {
  fee?: { source: string; amount: string | null };
  actorName?: string;
  purpose?: string;
  countedInputTokens?: string | null;
  reportedUsage?: {
    input: string;
    output: string;
    total: string;
    cachedInput: string | null;
    reasoningOutput: string | null;
  } | null;
  executionId: string;
  revision: number;
  resultStatus: string;
  usageStatus: string;
  accounts: {
    scope: string;
    unit: string;
    state: string;
    reserved: string;
    held: string;
    accounted: string;
  }[];
};
export type ReconciliationInput = {
  executionId: string;
  expectedRevision: number;
  source: "ProviderUsage" | "BillingRecord" | "ConfirmedNoRequest";
  requests: string | null;
  tokens: string | null;
  money: string | null;
};
export type PlaintextConsent = "Denied" | "BodyOnly" | "DedicatedKeyAndBody";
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

/** Screens depend on this contract; native IPC is injected at composition. */
export interface ApplicationService {
  listConnectionModels(
    connectionId: string,
    connectionRevision: number,
  ): Promise<DiscoveredModel[]>;
  reviewMemoryRecovery(
    jobId: string,
    choice: MemoryRecoveryChoice,
  ): Promise<MemoryRecoveryReview>;
  approveMemoryRecovery(reviewId: string): Promise<MemoryRecoveryReceipt>;
  accountingExecution(executionId: string): Promise<AccountingExecution | null>;
  reconcileExecution(value: ReconciliationInput): Promise<void>;
  reviewConnectionTest(
    worldId: string,
    profileId: string,
    approveCounting?: boolean,
  ): Promise<ConnectionTestReview>;
  approveConnectionTest(reviewId: string): Promise<ConnectionTestReceipt>;
  cancelConnectionTest(): Promise<void>;
  saveConnectionTestBudget(value: ActivityBudget): Promise<void>;
  saveModelContract(value: ModelContractSetting): Promise<void>;
  reviewConnectionRoute(
    connectionId: string,
    connectionRevision: number,
    selectedInterface: number | null,
  ): Promise<RouteReview>;
  approveConnectionRoute(
    reviewId: string,
    plaintext: PlaintextConsent,
  ): Promise<void>;
  saveBudgetTimezone(value: BudgetTimezone): Promise<void>;
  confirmBudgetClock(
    expectedRevision: number,
    approvedUtcMs: number,
  ): Promise<void>;
  saveGlobalBudget(value: GlobalBudget): Promise<void>;
  saveMoneyPolicy(value: MoneyPolicyChoice): Promise<void>;
  saveActivityBudget(value: ActivityBudget): Promise<void>;
  grantActivityBudget(value: BudgetGrant): Promise<void>;
  snapshot(): Promise<Snapshot>;
  sampleDefinitions(): Promise<SampleDraft>;
  loadSamples(value: SampleDraft): Promise<void>;
  saveWorld(value: World): Promise<void>;
  savePlace(value: Place): Promise<void>;
  saveAgent(value: Agent): Promise<void>;
  saveConnection(value: Connection): Promise<void>;
  saveProfile(value: Profile): Promise<void>;
  control(action: ControlAction): Promise<void>;
  setMember(agentId: string, present: boolean): Promise<void>;
  introduceTheme(text: string): Promise<void>;
  setCredential(
    target: CredentialTarget,
    secret: string,
  ): Promise<CredentialReceipt>;
  deleteCredential(target: CredentialTarget): Promise<CredentialReceipt>;
}

export interface SampleDefinition {
  name: string;
  markdown: string;
}
export interface SampleDraft {
  world: SampleDefinition;
  place: SampleDefinition;
  agents: [SampleDefinition, SampleDefinition, SampleDefinition];
}
