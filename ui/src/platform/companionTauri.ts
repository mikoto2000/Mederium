import type {
  CompanionApproval,
  CompanionBudget,
  CompanionCorrection,
  CompanionEntry,
  CompanionSourceContext,
  CompanionHistory,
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
    return this.request<CompanionReview>("review", {
      target,
      request,
      modelProfileId,
    });
  }
  approve(reviewId: string) {
    return this.request<CompanionEntry>("approve", { reviewId });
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
    return this.request<CompanionEntry>("send", {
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
