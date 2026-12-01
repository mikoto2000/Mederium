import { invoke } from "@tauri-apps/api/core";
import type {
  ApplicationService,
  Snapshot,
  World,
  Place,
  Agent,
  Connection,
  Profile,
  ControlAction,
  SimulationSnapshot,
  Membership,
  GlobalBudget,
  ActivityBudget,
  BudgetGrant,
  BudgetTimezone,
  RouteReview,
  PlaintextConsent,
  ModelContractSetting,
  ConnectionTestReview,
  ConnectionTestReceipt,
  CredentialTarget,
  CredentialReceipt,
  ReconciliationInput,
  AccountingExecution,
  MemoryRecoveryChoice,
  MemoryRecoveryReview,
  MemoryRecoveryReceipt,
} from "../application.js";

type TargetVersion = {
  target: string;
  acceptedRevision: number;
  appliedRevision: number;
  preview: { kind: string; value: { revision?: number } } | null;
};
type NativeSnapshot = Snapshot &
  SimulationSnapshot & { targets: TargetVersion[]; memberships: Membership[] };

/** Only this adapter knows Tauri. No HTTP, filesystem or secret read bridge. */
export class TauriPlatformAdapter implements ApplicationService {
  listConnectionModels(connectionId: string, connectionRevision: number) {
    return this.call<import("../application.js").DiscoveredModel[]>(
      "list_connection_models",
      { connectionId, connectionRevision },
    );
  }
  reviewMemoryRecovery(jobId: string, choice: MemoryRecoveryChoice) {
    return this.call<MemoryRecoveryReview>("review_memory_recovery", {
      jobId,
      choice,
    });
  }
  approveMemoryRecovery(reviewId: string) {
    return this.call<MemoryRecoveryReceipt>("approve_memory_recovery", {
      commandId: crypto.randomUUID(),
      reviewId,
    });
  }
  accountingExecution(executionId: string) {
    return this.call<AccountingExecution | null>("accounting_execution", {
      executionId,
    });
  }
  reconcileExecution(value: ReconciliationInput) {
    return this.call<void>("reconcile_execution", {
      commandId: crypto.randomUUID(),
      value,
    });
  }
  reviewConnectionTest(
    worldId: string,
    profileId: string,
    approveCounting = false,
  ) {
    return this.call<ConnectionTestReview>("review_connection_test", {
      worldId,
      profileId,
      ...(approveCounting ? { countingCommandId: crypto.randomUUID() } : {}),
    });
  }
  approveConnectionTest(reviewId: string) {
    return this.call<ConnectionTestReceipt>("approve_connection_test", {
      commandId: crypto.randomUUID(),
      reviewId,
    });
  }
  cancelConnectionTest() {
    return this.call<void>("cancel_connection_test");
  }
  saveModelContract(value: ModelContractSetting) {
    return this.call<void>("save_model_contract", {
      commandId: crypto.randomUUID(),
      value,
    });
  }
  reviewConnectionRoute(
    connectionId: string,
    connectionRevision: number,
    selectedInterface: number | null,
  ) {
    return this.call<RouteReview>("review_connection_route", {
      connectionId,
      connectionRevision,
      interface: selectedInterface,
    });
  }
  approveConnectionRoute(reviewId: string, plaintext: PlaintextConsent) {
    return this.call<void>("approve_connection_route", {
      commandId: crypto.randomUUID(),
      reviewId,
      plaintext,
    });
  }
  private sequence = 0;
  private targets = new Map<string, TargetVersion>();
  private memberRevisions = new Map<string, number>();
  constructor(private readonly call: typeof invoke = invoke) {}
  async snapshot(): Promise<Snapshot> {
    const sequence = ++this.sequence;
    const raw = await this.call<NativeSnapshot>("snapshot");
    if (sequence === this.sequence) {
      this.targets = new Map(raw.targets.map((v) => [v.target, v]));
      this.memberRevisions = new Map(
        raw.memberships.map((v) => [v.agentId, v.revision]),
      );
    }
    return { ...raw, simulation: raw };
  }
  private versions(target: string, revision: number) {
    const value = this.targets.get(target);
    return {
      expectedAccepted: value?.acceptedRevision ?? revision,
      expectedApplied: value?.appliedRevision ?? revision,
    };
  }
  private save(command: string, target: string, value: { revision: number }) {
    return this.call<void>(command, {
      value,
      commandId: crypto.randomUUID(),
      ...this.versions(target, value.revision),
    });
  }
  sampleDefinitions() {
    return this.call<import("../application.js").SampleDraft>(
      "sample_definitions",
    );
  }
  loadSamples(value: import("../application.js").SampleDraft) {
    return this.call<void>("load_samples", { value });
  }
  saveWorld(value: World) {
    return this.save("save_world", `world:${value.id}`, value);
  }
  saveMoneyPolicy(value: import("../application.js").MoneyPolicyChoice) {
    return this.call<void>("save_money_policy", {
      commandId: crypto.randomUUID(),
      value,
    });
  }
  saveGlobalBudget(value: GlobalBudget) {
    return this.save("save_global_budget", `global-budget:${value.id}`, value);
  }
  saveBudgetTimezone(value: BudgetTimezone) {
    return this.save(
      "save_budget_timezone",
      `budget-timezone:${value.id}`,
      value,
    );
  }
  confirmBudgetClock(expectedRevision: number, approvedUtcMs: number) {
    return this.call<void>("confirm_budget_clock", {
      commandId: crypto.randomUUID(),
      expectedRevision,
      approvedUtcMs,
    });
  }
  saveActivityBudget(value: ActivityBudget) {
    return this.save(
      "save_activity_budget",
      `activity-budget:${value.id}`,
      value,
    );
  }
  saveConnectionTestBudget(value: ActivityBudget) {
    return this.save(
      "save_connection_test_budget",
      `connection-test-budget:${value.id}`,
      value,
    );
  }
  grantActivityBudget(value: BudgetGrant) {
    const target = `activity-grant:${value.id}`;
    const revision = this.targets.get(target)?.preview?.value.revision ?? 0;
    return this.save("grant_activity_budget", target, { ...value, revision });
  }
  savePlace(value: Place) {
    return this.save("save_place", `place:${value.id}`, value);
  }
  saveAgent(value: Agent) {
    return this.save("save_agent", `agent:${value.id}`, value);
  }
  saveConnection(value: Connection) {
    return this.save("save_connection", `connection:${value.id}`, value);
  }
  saveProfile(value: Profile) {
    return this.save("save_profile", `profile:${value.id}`, value);
  }
  control(action: ControlAction) {
    return this.call<void>("simulation_control", {
      commandId: crypto.randomUUID(),
      action,
    });
  }
  setMember(agentId: string, present: boolean) {
    const target = `membership:${agentId}`;
    const revision =
      this.targets.get(target)?.preview?.value.revision ??
      this.memberRevisions.get(agentId) ??
      0;
    return this.call<void>("set_member", {
      commandId: crypto.randomUUID(),
      agentId,
      present,
      revision,
      ...this.versions(target, revision),
    });
  }
  introduceTheme(text: string) {
    return this.call<void>("introduce_theme", {
      commandId: crypto.randomUUID(),
      text,
    });
  }
  private async writeCredential(
    command: "set_credential" | "delete_credential",
    target: CredentialTarget,
    secret?: string,
  ) {
    const bytes = new TextEncoder().encode(
      JSON.stringify({
        ...target,
        commandId: crypto.randomUUID(),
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
    return this.writeCredential("set_credential", target, secret);
  }
  deleteCredential(target: CredentialTarget) {
    return this.writeCredential("delete_credential", target);
  }
}
