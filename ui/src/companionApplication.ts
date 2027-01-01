export type CompanionHoldReason =
  | "Transport"
  | "ProviderRejected"
  | "RecoveredUnknown"
  | "CredentialUnavailable"
  | "SecurityRejected";

export type CompanionConnectionHold = {
  kind: "connectionHold";
  profileId: string;
  profileRevision: number;
  connectionId: string;
  connectionRevision: number;
  reason: CompanionHoldReason | null;
};

export type CompanionActionFailure =
  | { code: "GateClosed"; guidance: CompanionConnectionHold }
  | { code: "GateClosed"; guidance: { kind: "reviewExpired" } }
  | { code: "Conflict"; guidance: { kind: "busy" | "conditionsChanged" } };

export type CompanionTarget = { worldId: string; placeId: string | null };
export type CompanionSource = {
  worldId: string;
  placeId: string;
  position: number;
  eventId: string;
};
export type CompanionEvent = {
  source: CompanionSource;
  kind: string;
  text: string;
  speaker: string | null;
};
type CompanionPlace = {
  id: string;
  name: string;
  unread: number;
  publicTurns: number;
};
export type CompanionWorld = CompanionPlace & { places: CompanionPlace[] };
export type CompanionProfile = {
  name: string;
  soul: string;
  memoryBytes: number;
  revision: number;
  modelProfileId: string | null;
};
export type CompanionClaim = {
  kind: "Observed" | "Planned" | "Inferred" | "Missing";
  text: string;
  sources: CompanionSource[];
};
export type CompanionEntry = {
  operationId: string;
  target: CompanionTarget;
  savedMs: number;
  speaker: string;
  question: string | null;
  claims: CompanionClaim[];
  coverage: { placeId: string; position: number }[];
  missingTurns: number;
  remainingTurns: number;
};
export type DiaryCandidate = Pick<
  CompanionEntry,
  "coverage" | "missingTurns" | "remainingTurns"
> & {
  confirmedPositions: {
    placeId: string;
    through: number;
    waitingForPublicTurn: boolean;
  }[];
};
export type CompanionHistory = { cursor: string; entry: CompanionEntry };
export type CompanionSearch = {
  keyword: string;
  from: number | null;
  through: number | null;
};
export type CompanionSourceContext = {
  event: CompanionEvent;
  nearby: CompanionEvent[];
};
export type CompanionDiaryMatch = Pick<
  CompanionEntry,
  "operationId" | "savedMs" | "speaker" | "claims" | "coverage"
> &
  Partial<Pick<CompanionEntry, "question" | "missingTurns" | "remainingTurns">>;
export type CompanionResults = {
  events: CompanionEvent[];
  diaries: CompanionDiaryMatch[];
  limited: boolean;
  missingTurns: number;
};
export type CompanionRequest =
  | {
      mode: "chat";
      question: string;
      search: CompanionSearch;
      source: CompanionSource | null;
    }
  | { mode: "diary"; from: number | null; through: number | null };
export type CompanionReview = {
  id: string;
  target: CompanionTarget;
  purpose: "Chat" | "Diary";
  connectionName: string;
  destination: string;
  model: string;
  maximumTokens: number;
  outputLimit: number;
  inputKinds: string[];
  events: CompanionSource[];
  missingTurns: number;
  remainingTurns: number;
  searchLimited: boolean;
  searchKeyword: string | null;
  searchMatches: number;
  expiresMs: number;
};
export type CompanionApproval = {
  id: string;
  approved: boolean;
  active: boolean;
  modelProfileId: string;
  connectionName: string;
  destination: string;
  model: string;
  costPossible: boolean;
  approvedMs: number;
};
export type CompanionBudget = {
  periodId: string;
  capacity: number;
  consumed: number;
  held: number;
  available: number;
  guarded: boolean;
};
export type CompanionUsage = {
  operationId: string;
  worldId: string;
  placeId: string | null;
  periodId: string;
  purpose: "Chat" | "Diary";
  connectionName: string;
  model: string;
  upper: number;
  known: string | null;
  usageRevision: number;
  accounted: number;
  communication: "Claimed" | "Response" | "Interrupted" | "NotDispatched";
  settlement: "Held" | "Settled";
  overrun: boolean;
  overrunCleared: boolean;
  coverage: CompanionEntry["coverage"];
  usedMs: number;
};
export type CompanionUsagePage = {
  rows: CompanionUsage[];
  nextBeforeId: string | null;
};
export type CompanionCorrection = {
  worldId: string;
  operationId: string;
  approvalId: string;
  previouslyKnown: string | null;
  previousRevision: number;
  confirmedTotal: number;
  providerEnded: boolean;
};
export interface CompanionService {
  diaryCandidate(target: CompanionTarget): Promise<DiaryCandidate>;
  tree(): Promise<CompanionWorld[]>;
  profile(): Promise<CompanionProfile>;
  saveProfile(profile: CompanionProfile): Promise<CompanionProfile>;
  history(
    target: CompanionTarget,
    diary: boolean,
    before: string | null,
  ): Promise<CompanionHistory[]>;
  search(
    target: CompanionTarget,
    search: CompanionSearch,
  ): Promise<CompanionResults>;
  source(
    target: CompanionTarget,
    source: CompanionSource,
  ): Promise<CompanionSourceContext | null>;
  budget(worldId: string): Promise<CompanionBudget | null>;
  usage(worldId: string): Promise<CompanionUsage[]>;
  usagePage(
    worldId: string,
    periodId: string | null,
    beforeId: string | null,
  ): Promise<CompanionUsagePage>;
  newPeriod(
    worldId: string,
    expectedPeriod: string | null,
    capacity: number,
  ): Promise<CompanionBudget>;
  review(
    target: CompanionTarget,
    request: CompanionRequest,
    modelProfileId: string,
  ): Promise<CompanionReview>;
  approve(reviewId: string): Promise<CompanionEntry>;
  cancel(reviewId: string): Promise<void>;
  send(
    target: CompanionTarget,
    request: CompanionRequest,
    modelProfileId: string,
  ): Promise<CompanionEntry>;
  approval(): Promise<CompanionApproval | null>;
  approveCompanion(
    expectedProfileRevision: number,
    modelProfileId: string,
  ): Promise<CompanionApproval>;
  revokeApproval(): Promise<void>;
  correctUsage(review: CompanionCorrection): Promise<void>;
  repairUsage(worldId: string, operationId: string): Promise<void>;
  acknowledgeOverrun(worldId: string, operationId: string): Promise<void>;
}
