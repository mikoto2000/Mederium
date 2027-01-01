import type {
  CompanionApproval,
  CompanionBudget,
  CompanionCorrection,
  CompanionEntry,
  CompanionSourceContext,
  CompanionHistory,
  CompanionHoldReason,
  CompanionActionFailure,
  CompanionProfile,
  CompanionRequest,
  CompanionResults,
  CompanionReview,
  CompanionSearch,
  CompanionService,
  CompanionSource,
  CompanionTarget,
  CompanionUsage,
  CompanionUsagePage,
  CompanionWorld,
  DiaryCandidate,
} from "../companionApplication.js";

const holdReasons: ReadonlySet<unknown> = new Set<CompanionHoldReason>([
  "Transport",
  "ProviderRejected",
  "RecoveredUnknown",
  "CredentialUnavailable",
  "SecurityRejected",
]);

type CompanionGenerationAction = "review" | "send" | "approve";

function normalizedFailure(
  error: unknown,
  action: CompanionGenerationAction,
  requestedProfile: unknown,
): string | CompanionActionFailure {
  if (typeof error === "string") return error;
  if (!error || typeof error !== "object" || !("code" in error))
    return "Unknown";
  const code = typeof error.code === "string" ? error.code : "Unknown";
  if (
    !("guidance" in error) ||
    !error.guidance ||
    typeof error.guidance !== "object"
  )
    return code;
  const guidance = error.guidance as Record<string, unknown>;
  const {
    kind,
    profileId,
    profileRevision,
    connectionId,
    connectionRevision,
    reason,
  } = guidance;
  if (
    code === "Conflict" &&
    (kind === "conditionsChanged" || (kind === "busy" && action !== "approve"))
  )
    return { code, guidance: { kind } };
  if (code === "GateClosed" && kind === "reviewExpired" && action !== "review")
    return { code, guidance: { kind } };
  if (
    code === "GateClosed" &&
    kind === "connectionHold" &&
    action !== "approve" &&
    typeof profileId === "string" &&
    profileId === requestedProfile &&
    typeof connectionId === "string" &&
    /^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/i.test(connectionId) &&
    typeof profileRevision === "number" &&
    Number.isSafeInteger(profileRevision) &&
    profileRevision >= 0 &&
    typeof connectionRevision === "number" &&
    Number.isSafeInteger(connectionRevision) &&
    connectionRevision >= 0
  ) {
    return {
      code,
      guidance: {
        kind,
        profileId,
        profileRevision,
        connectionId,
        connectionRevision,
        reason: holdReasons.has(reason)
          ? (reason as CompanionHoldReason)
          : null,
      },
    };
  }
  return code;
}

export class TauriCompanionAdapter implements CompanionService {
  constructor(
    private readonly invoke: <T>(
      command: string,
      args: Record<string, unknown>,
    ) => Promise<T>,
  ) {}

  private request<T>(action: string, args: Record<string, unknown> = {}) {
    return this.invoke<T>("observation_companion", { action, ...args });
  }

  private async generation<T>(
    action: CompanionGenerationAction,
    args: Record<string, unknown>,
  ): Promise<T> {
    try {
      return await this.request<T>(action, args);
    } catch (error) {
      throw normalizedFailure(error, action, args.modelProfileId);
    }
  }

  tree() {
    return this.request<CompanionWorld[]>("tree");
  }
  profile() {
    return this.request<CompanionProfile>("profile");
  }
  saveProfile(profile: CompanionProfile) {
    return this.request<CompanionProfile>("saveProfile", { profile });
  }
  diaryCandidate(target: CompanionTarget) {
    return this.request<DiaryCandidate>("diaryCandidate", { target });
  }
  history(target: CompanionTarget, diary: boolean, before: string | null) {
    return this.request<CompanionHistory[]>("history", {
      target,
      diary,
      before,
    });
  }
  search(target: CompanionTarget, search: CompanionSearch) {
    return this.request<CompanionResults>("search", { target, search });
  }
  source(target: CompanionTarget, source: CompanionSource) {
    return this.request<CompanionSourceContext | null>("source", {
      target,
      source,
    });
  }
  budget(worldId: string) {
    return this.request<CompanionBudget | null>("budget", { worldId });
  }
  usage(worldId: string) {
    return this.request<CompanionUsage[]>("usage", { worldId });
  }
  usagePage(worldId: string, periodId: string | null, beforeId: string | null) {
    return this.request<CompanionUsagePage>("usagePage", {
      worldId,
      periodId,
      beforeId,
    });
  }
  newPeriod(worldId: string, expectedPeriod: string | null, capacity: number) {
    return this.request<CompanionBudget>("newPeriod", {
      worldId,
      expectedPeriod,
      capacity,
    });
  }
  review(
    target: CompanionTarget,
    request: CompanionRequest,
    modelProfileId: string,
  ) {
    return this.generation<CompanionReview>("review", {
      target,
      request,
      modelProfileId,
    });
  }
  approve(reviewId: string) {
    return this.generation<CompanionEntry>("approve", { reviewId });
  }
  correctUsage(review: CompanionCorrection) {
    return this.request<void>("correctUsage", { review });
  }
  repairUsage(worldId: string, operationId: string) {
    return this.request<void>("repairUsage", { worldId, operationId });
  }
  acknowledgeOverrun(worldId: string, operationId: string) {
    return this.request<void>("acknowledgeOverrun", { worldId, operationId });
  }
  cancel(reviewId: string) {
    return this.request<void>("cancel", { reviewId });
  }
  send(
    target: CompanionTarget,
    request: CompanionRequest,
    modelProfileId: string,
  ) {
    return this.generation<CompanionEntry>("send", {
      target,
      request,
      modelProfileId,
    });
  }
  approval() {
    return this.request<CompanionApproval | null>("approval");
  }
  approveCompanion(expectedProfileRevision: number, modelProfileId: string) {
    return this.request<CompanionApproval>("approveCompanion", {
      expectedProfileRevision,
      modelProfileId,
    });
  }
  revokeApproval() {
    return this.request<void>("revokeApproval");
  }
}
