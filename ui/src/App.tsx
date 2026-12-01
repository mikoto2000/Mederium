import {
  modelContractMessages,
  modelContractIssueCodes,
} from "./modelContractMessages.js";
import { AvatarPicker } from "./AgentAvatar.js";
import {
  retainSetupFocus,
  SetupAnchor,
  SetupFocusProvider,
  SetupFocusUpdateContext,
} from "./SetupFocus.js";
import { ManagementHub } from "./ManagementHub.js";
import type { SetupTarget } from "./PlaySetupPanel.js";
import { ActionDialog, CommandFeedbackContext } from "./ActionDialog.js";
import { ModelRegistration } from "./ModelRegistration.js";
import { useContext, useEffect, useRef, useState } from "react";
import { SimulationPanel } from "./SimulationPanel.js";
import { BudgetPanel } from "./BudgetPanel.js";
import { RouteConsentPanel } from "./RouteConsentPanel.js";
import { ModelContractForm } from "./ModelContractPanel.js";
import { ConnectionTestPanel } from "./ConnectionTestPanel.js";
import { CredentialPanel } from "./CredentialPanel.js";
import { ReconciliationPanel } from "./ReconciliationPanel.js";
import { MemoryPanel } from "./MemoryPanel.js";
import type { FormEvent, ReactNode } from "react";
import type {
  SampleDraft,
  ApplicationService,
  PlaySetupIssue,
  Snapshot,
  World,
  Place,
  Agent,
  Connection,
  Profile,
} from "./application.js";

type Tab = "箱庭の管理" | "観察" | "世界と場" | "住人" | "接続先" | "予算";
const messages: Record<string, string> = {
  ...modelContractMessages,
  Conflict: "ほかの変更と競合しました。最新の設定を読み込み直してください。",
  DefinitionImmutable:
    "登録したWORLD.md・SOUL.mdは変更できません。別の基本設定は新しい世界のデータ・住人として登録してください。名前やモデルなどの設定は変更できます。",
  InvalidInput: "入力内容を確認してください。",
  GateClosed:
    "この操作を実行できる状態ではありません。会話を一時停止し、開始前の準備に表示される対象の設定を確認してください。",
  Storage: "保存できませんでした。保存先を確認してください。",
  BudgetInsufficient: "活動予算と全体上限、未確定の予約を確認してください。",
  AccountingReviewRequired: "利用記録の確認が終わるまで開始できません。",
  CredentialUnavailable:
    "OSの資格情報ストアを利用できません。ロック状態とアクセス権を確認してください。",
};
const text = (data: FormData, key: string) => String(data.get(key) ?? "");
const number = (data: FormData, key: string) => Number(text(data, key));
function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <label className="field">
      <span>{label}</span>
      {children}
    </label>
  );
}
function Editor({
  title,
  saveLabel = "保存する",
  busy,
  onSave,
  children,
}: {
  title: string;
  saveLabel?: string;
  busy: boolean;
  onSave: (data: FormData) => void;
  children: ReactNode;
}) {
  function submit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    onSave(new FormData(e.currentTarget));
  }
  return (
    <form className="card" onSubmit={submit}>
      <h2>{title}</h2>
      <fieldset disabled={busy}>
        {children}
        <button className="primary" type="submit">
          {saveLabel}
        </button>
      </fieldset>
    </form>
  );
}
type AppProps = { service: ApplicationService; initialSnapshot?: Snapshot };
export function App(props: AppProps) {
  return (
    <SetupFocusProvider>
      <AppContent {...props} />
    </SetupFocusProvider>
  );
}
function AppContent({
  service,
  initialSnapshot,
}: {
  service: ApplicationService;
  initialSnapshot?: Snapshot;
}) {
  const [snapshot, setSnapshot] = useState(initialSnapshot);
  const setSetupFocus = useContext(SetupFocusUpdateContext);
  const [tab, setTab] = useState<Tab>("観察");
  const [commandBusy, setBusy] = useState(false);
  const busy = commandBusy || !!snapshot?.connectionOperationActive;
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  const [feedbackVersion, setFeedbackVersion] = useState(0);
  useEffect(() => {
    if (!notice) return;
    const timer = setTimeout(() => setNotice(""), 4000);
    return () => clearTimeout(timer);
  }, [notice]);
  const requestSequence = useRef(0);
  const working = useRef(false);
  async function readSnapshot() {
    const request = ++requestSequence.current;
    const value = await service.snapshot();
    if (request === requestSequence.current) {
      setSnapshot(value);
      setSetupFocus((selected) =>
        retainSetupFocus(selected, value.playSetup ?? []),
      );
    }
  }
  async function refresh() {
    try {
      await readSnapshot();
    } catch {
      setError(
        "デスクトップ版から起動してください。設定を読み込めませんでした。",
      );
    }
  }
  useEffect(() => {
    if (!initialSnapshot) void refresh();
    const timer = setInterval(() => void refresh(), 1000);
    return () => {
      clearInterval(timer);
      requestSequence.current++;
    };
  }, [service]);
  async function run(action: () => Promise<void>): Promise<boolean> {
    if (working.current) return false;
    working.current = true;
    setBusy(true);
    setError("");
    setNotice("");
    setFeedbackVersion((value) => value + 1);
    try {
      await action();
      await readSnapshot();
      setNotice("操作を受け付けました。");
      return true;
    } catch (e) {
      setError(
        typeof e === "string" && messages[e]
          ? messages[e]
          : "操作に失敗しました。デスクトップ版の起動と保存先を確認してください。",
      );
      return false;
    } finally {
      working.current = false;
      setBusy(false);
    }
  }
  const effectiveCatalog = snapshot?.catalog;
  const catalog = snapshot?.editingCatalog ?? effectiveCatalog;
  const world = catalog?.world;
  function navigate(target: SetupTarget, issue?: PlaySetupIssue) {
    setSetupFocus(issue ?? null);
    setTab(
      (
        {
          world: "世界と場",
          residents: "住人",
          connections: "接続先",
          budget: "予算",
        } as const
      )[target],
    );
  }

  return (
    <CommandFeedbackContext.Provider
      value={{ version: feedbackVersion, error, notice, busy }}
    >
      <div className={tab === "観察" ? "layout observing" : "layout"}>
        <nav aria-label="メインナビゲーション">
          {(["観察", "箱庭の管理", "接続先", "予算"] as Tab[]).map((t) => (
            <button
              key={t}
              aria-current={tab === t ? "page" : undefined}
              onClick={() => setTab(t)}
            >
              {t}
            </button>
          ))}
        </nav>
        <main>
          {snapshot?.connectionOperationActive && (
            <p role="status">
              接続設定を処理しています。完了までお待ちください。
            </p>
          )}
          {error && (
            <div role="alert" className="error">
              {error}
              <button
                onClick={() => {
                  setError("");
                  void refresh();
                }}
              >
                読み込み直す
              </button>
            </div>
          )}
          {notice && <p role="status">{notice}</p>}
          {snapshot?.budgetCalendar?.review &&
            snapshot.simulation?.pauseReason !== "ClockReview" && (
              <div className="error" role="status">
                予算の時計確認が必要なため、進行を停止しています。
                <button onClick={() => setTab("予算")}>予算で確認する</button>
              </div>
            )}
          {snapshot?.pending?.some(
            (p) =>
              p.status !== "Applied" &&
              !(p.status === "Accepted" && p.target.startsWith("theme:")),
          ) && (
            <details className="pending card">
              <summary>直近の保留・確認が必要な操作</summary>
              <ul>
                {snapshot.pending
                  .filter(
                    (p) =>
                      p.status !== "Applied" &&
                      !(
                        p.status === "Accepted" && p.target.startsWith("theme:")
                      ),
                  )
                  .map((p) => (
                    <li key={p.id}>
                      {p.target.startsWith("theme:")
                        ? "テーマ"
                        : p.target.startsWith("membership:")
                          ? "参加・退出"
                          : p.target.startsWith("mock-budget:")
                            ? "活動予算"
                            : "設定変更"}{" "}
                      ·{" "}
                      {{
                        Accepted: "適用待ち",
                        Rejected: "拒否（入力を確認して再編集してください）",
                        DependencyFailed:
                          "先行変更の失敗（最新の値から再編集してください）",
                      }[p.status] ?? "確認が必要"}
                    </li>
                  ))}
              </ul>
            </details>
          )}

          {!snapshot ? (
            <p>設定を読み込んでいます…</p>
          ) : (
            <>
              {tab === "予算" && world && snapshot.budgets && (
                <BudgetPanel
                  overview={snapshot.budgets}
                  editingTimezone={snapshot.editingBudgetTimezone}
                  onTimezone={(value) =>
                    void run(() => service.saveBudgetTimezone(value))
                  }
                  calendar={snapshot.budgetCalendar}
                  onConfirmClock={(revision, utc) =>
                    void run(() => service.confirmBudgetClock(revision, utc))
                  }
                  worldId={world.id}
                  agents={catalog?.agents ?? []}
                  editingGlobal={snapshot.editingGlobalBudget}
                  editingActivities={snapshot.editingActivityBudgets}
                  editingConnectionTests={snapshot.editingConnectionTestBudgets}
                  onConnectionTest={(value) =>
                    void run(() => service.saveConnectionTestBudget(value))
                  }
                  busy={
                    busy ||
                    !!snapshot.pending?.some(
                      (p) =>
                        p.status === "Accepted" &&
                        (p.target.startsWith("global-budget:") ||
                          p.target.startsWith("budget-timezone:") ||
                          p.target.startsWith("activity-budget:") ||
                          p.target.startsWith("connection-test-budget:") ||
                          p.target.startsWith("activity-grant:")),
                    )
                  }
                  profiles={catalog?.profiles ?? []}
                  connections={catalog?.connections ?? []}
                  contracts={snapshot.modelContracts ?? []}
                  onMoneyPolicy={(v) =>
                    void run(() => service.saveMoneyPolicy(v))
                  }
                  onGlobal={(v) => void run(() => service.saveGlobalBudget(v))}
                  onActivity={(v) =>
                    void run(() => service.saveActivityBudget(v))
                  }
                  onGrant={(v) =>
                    void run(() => service.grantActivityBudget(v))
                  }
                />
              )}
              {(tab === "予算" || tab === "観察") && (
                <MemoryPanel
                  onNavigate={setTab}
                  agents={catalog?.agents ?? []}
                  records={snapshot.memoryNotices ?? []}
                  busy={busy}
                  canRecover={
                    !snapshot.runIntent &&
                    ["Stopped", "Paused"].includes(snapshot.lifecycle)
                  }
                  onReview={(id, choice) =>
                    service.reviewMemoryRecovery(id, choice)
                  }
                  onApprove={(id) =>
                    run(async () => {
                      await service.approveMemoryRecovery(id);
                    })
                  }
                />
              )}
              {tab === "予算" && (
                <SetupAnchor code="AccountingReviewRequired">
                  <ReconciliationPanel
                    onLookup={(id) => service.accountingExecution(id)}
                    records={snapshot.accountingExecutions ?? []}
                    busy={busy}
                    canConfigure={
                      !snapshot.runIntent &&
                      ["Stopped", "Paused"].includes(snapshot.lifecycle)
                    }
                    onSave={(value) =>
                      run(() => service.reconcileExecution(value))
                    }
                  />
                </SetupAnchor>
              )}
              {!world && tab === "観察" && (
                <section className="welcome card">
                  <div className="eyebrow">はじめての Mederium</div>
                  <h1>推したちの日常を、ここから。</h1>
                  <p>
                    世界・場・3人の人格をサンプルから用意できます。自分で世界と人格を登録することもできます。
                  </p>
                  <ActionDialog title="サンプルを確認して始める" busy={busy}>
                    <SampleRegistration
                      service={service}
                      busy={busy}
                      save={(value) =>
                        void run(async () => {
                          await service.loadSamples(value);
                          setTab("箱庭の管理");
                        })
                      }
                    />
                  </ActionDialog>
                  <SetupAnchor code="WorldMissing">
                    <ActionDialog title="自分で世界を作る" busy={busy}>
                      <WorldEditor
                        busy={busy}
                        save={(v) => void run(() => service.saveWorld(v))}
                      />
                    </ActionDialog>
                  </SetupAnchor>
                </section>
              )}
              {tab === "箱庭の管理" && (
                <ManagementHub
                  snapshot={snapshot}
                  busy={busy}
                  onNavigate={navigate}
                  editWorld={
                    <ActionDialog title="世界を設定" busy={busy}>
                      <WorldEditor
                        key={world?.revision ?? 0}
                        value={world ?? undefined}
                        busy={busy}
                        save={(v) => void run(() => service.saveWorld(v))}
                      />
                    </ActionDialog>
                  }
                  editPlace={
                    world && (
                      <SetupAnchor code="PlaceMissing">
                        <ActionDialog title="場所を設定" busy={busy}>
                          <PlaceEditor
                            key={catalog?.place?.revision ?? 0}
                            worldId={world.id}
                            value={catalog?.place ?? undefined}
                            busy={busy}
                            save={(v) => void run(() => service.savePlace(v))}
                          />
                        </ActionDialog>
                      </SetupAnchor>
                    )
                  }
                  newResident={
                    world && (
                      <ActionDialog title="新しい住人を迎える" busy={busy}>
                        <AgentEditor
                          key={catalog?.agents.length ?? 0}
                          worldId={world.id}
                          profiles={catalog?.profiles ?? []}
                          busy={busy}
                          save={(v) => void run(() => service.saveAgent(v))}
                        />
                      </ActionDialog>
                    )
                  }
                  editResident={(id) => {
                    const agent = catalog?.agents.find((v) => v.id === id);
                    return (
                      world &&
                      agent && (
                        <ActionDialog
                          title={`${agent.name}を設定`}
                          buttonLabel="住人を設定"
                          busy={busy}
                        >
                          <AgentEditor
                            key={agent.revision}
                            value={agent}
                            worldId={world.id}
                            profiles={catalog?.profiles ?? []}
                            busy={busy}
                            save={(v) => void run(() => service.saveAgent(v))}
                          />
                        </ActionDialog>
                      )
                    );
                  }}
                  onMember={(id, present) =>
                    void run(() => service.setMember(id, present))
                  }
                />
              )}
              {tab === "観察" && !!world && (
                <section className="observation">
                  <h1>
                    {effectiveCatalog?.place?.name ??
                      effectiveCatalog?.world?.name ??
                      "まだ、誰もいない場所。"}
                  </h1>
                  {snapshot.simulation ? (
                    <SimulationPanel
                      residents={catalog?.agents}
                      snapshot={snapshot.simulation}
                      setupIssues={snapshot.playSetup ?? []}
                      inferenceEnabled={snapshot.realInferenceEnabled}
                      onNavigate={navigate}
                      busy={busy}
                      onControl={(action) => run(() => service.control(action))}
                      onTheme={(text) =>
                        run(() => service.introduceTheme(text))
                      }
                    />
                  ) : (
                    <>
                      <p>
                        {snapshot.lifecycle === "Stopped"
                          ? "停止中"
                          : "一時停止中"}{" "}
                        · 自動再開なし
                      </p>
                      <div className="empty">
                        <span>◌</span>
                        <h2>日常の準備をしましょう。</h2>
                        <p>世界と人格、利用したい接続先を設定できます。</p>
                        <p>この段階では会話は生成されません。</p>
                      </div>
                      <aside className="residents">
                        {catalog?.agents.map((a) => (
                          <article key={a.id}>
                            <strong>{a.name}</strong>
                            <span>未参加</span>
                          </article>
                        ))}
                      </aside>
                    </>
                  )}
                </section>
              )}
              {tab === "世界と場" && (
                <div className="two-columns">
                  <SetupAnchor code="WorldMissing">
                    <ActionDialog title="世界を設定" busy={busy}>
                      <WorldEditor
                        key={world?.revision ?? 0}
                        value={world ?? undefined}
                        busy={busy}
                        save={(v) => void run(() => service.saveWorld(v))}
                      />
                    </ActionDialog>
                  </SetupAnchor>
                  {world && (
                    <SetupAnchor code="PlaceMissing">
                      <ActionDialog title="場所を設定" busy={busy}>
                        <PlaceEditor
                          key={catalog?.place?.revision ?? 0}
                          worldId={world.id}
                          value={catalog?.place ?? undefined}
                          busy={busy}
                          save={(v) => void run(() => service.savePlace(v))}
                        />
                      </ActionDialog>
                    </SetupAnchor>
                  )}
                </div>
              )}
              {tab === "住人" && (
                <section>
                  <h1>この世界の住人</h1>
                  {!world ? (
                    <p>最初に世界を作ってください。</p>
                  ) : (
                    <>
                      <SetupAnchor code="ResidentsMissing">
                        <div className="two-columns">
                          {catalog?.agents.map((a) => {
                            const present =
                              snapshot.memberships?.find(
                                (m) => m.agentId === a.id,
                              )?.present ?? false;
                            const planned =
                              snapshot.editingMemberships?.find(
                                (m) => m.agentId === a.id,
                              )?.present ?? present;
                            return (
                              <article
                                className="resident-editor"
                                key={a.id + ":" + a.revision}
                              >
                                {snapshot.simulation && (
                                  <div className="membership card">
                                    <strong>
                                      {present ? "参加中" : "未参加"}
                                      {planned !== present &&
                                        "（変更の適用待ち）"}
                                    </strong>
                                    <div>
                                      <button
                                        disabled={busy}
                                        onClick={() =>
                                          void run(() =>
                                            service.setMember(a.id, !planned),
                                          )
                                        }
                                      >
                                        {planned ? "場から退出" : "場へ招く"}
                                      </button>
                                    </div>
                                  </div>
                                )}
                                <h2>{a.name}</h2>
                                <p>
                                  モデル：
                                  {catalog.profiles.find(
                                    (p) => p.id === a.modelProfileId,
                                  )?.modelId ?? "未設定"}
                                </p>
                                <SetupAnchor code="ModelMissing" id={a.id}>
                                  <ActionDialog
                                    title={`${a.name}を設定`}
                                    busy={busy}
                                  >
                                    <AgentEditor
                                      value={a}
                                      worldId={world.id}
                                      profiles={catalog.profiles}
                                      busy={busy}
                                      save={(v) =>
                                        void run(() => service.saveAgent(v))
                                      }
                                    />
                                  </ActionDialog>
                                </SetupAnchor>
                              </article>
                            );
                          })}
                        </div>
                      </SetupAnchor>
                      <ActionDialog title="新しい住人を迎える" busy={busy}>
                        <AgentEditor
                          key={catalog?.agents.length ?? 0}
                          worldId={world.id}
                          profiles={catalog?.profiles ?? []}
                          busy={busy}
                          save={(v) => void run(() => service.saveAgent(v))}
                        />
                      </ActionDialog>
                    </>
                  )}
                </section>
              )}
              {tab === "接続先" && (
                <section>
                  <h1>接続先とモデル</h1>
                  <p>
                    ①接続先を登録 → ②送信先を確認（必要ならAPIキーを登録）→
                    ③モデルと料金を設定 → 箱庭の住人にモデルを選びます。
                  </p>
                  <div className="two-columns">
                    {catalog?.connections.map((connection) => (
                      <article className="card" key={connection.id}>
                        <h2>{connection.name}</h2>
                        <p>{connection.url}</p>
                        <p>
                          {connection.authMode === "bearer"
                            ? "APIキーを使用"
                            : "認証なし"}
                        </p>
                        <div className="dialog-actions">
                          <ActionDialog
                            title={`${connection.name}の設定`}
                            buttonLabel="接続設定を変更"
                            busy={busy}
                          >
                            <ConnectionEditor
                              key={connection.revision}
                              value={connection}
                              busy={busy}
                              save={(v) =>
                                void run(() => service.saveConnection(v))
                              }
                            />
                          </ActionDialog>
                          <SetupAnchor code="RouteMissing" id={connection.id}>
                            <RouteConsentPanel
                              connection={connection}
                              service={service}
                              busy={busy}
                              canConfigure={
                                !snapshot.runIntent &&
                                ["Stopped", "Paused"].includes(
                                  snapshot.lifecycle,
                                )
                              }
                            />
                          </SetupAnchor>
                          {connection.authMode === "bearer" && (
                            <SetupAnchor
                              code="CredentialMissing"
                              id={connection.id}
                            >
                              <CredentialPanel
                                connection={connection}
                                metadata={snapshot.credentialStates?.find(
                                  (v) => v.connectionId === connection.id,
                                )}
                                enabled={snapshot.credentialStorageEnabled}
                                canConfigure={
                                  !snapshot.runIntent &&
                                  ["Stopped", "Paused"].includes(
                                    snapshot.lifecycle,
                                  )
                                }
                                busy={busy}
                                onStore={(target, secret) =>
                                  run(async () => {
                                    await service.setCredential(target, secret);
                                  })
                                }
                                onDelete={(target) =>
                                  run(async () => {
                                    await service.deleteCredential(target);
                                  })
                                }
                              />
                            </SetupAnchor>
                          )}
                        </div>
                      </article>
                    ))}
                  </div>
                  <ActionDialog title="接続先を登録" busy={busy}>
                    <ConnectionEditor
                      key={catalog?.connections.length ?? 0}
                      busy={busy}
                      save={(v) => void run(() => service.saveConnection(v))}
                    />
                  </ActionDialog>
                  <h2>利用するモデル</h2>
                  {!catalog?.connections.length && (
                    <p>
                      最初に「接続先を登録」からAPIの接続先を用意してください。
                    </p>
                  )}
                  <div className="two-columns">
                    {catalog?.profiles.map((profile) => (
                      <article className="card" key={profile.id}>
                        <h3>{profile.modelId}</h3>
                        <p>
                          {
                            catalog.connections.find(
                              (v) => v.id === profile.connectionId,
                            )?.name
                          }
                        </p>
                        <div className="dialog-actions">
                          <SetupAnchor
                            code={[
                              "ConnectionMissing",
                              "ModelInputCapacityUnavailable",
                              "ModelVerificationRequired",
                              "ModelBillingMismatch",
                              "ModelFixedSnapshotRequired",
                            ]}
                            id={profile.id}
                          >
                            <ActionDialog
                              title={`${profile.modelId}の情報入力`}
                              buttonLabel="モデル情報を確認・変更"
                              busy={busy}
                            >
                              <ProfileEditor
                                key={profile.revision}
                                value={profile}
                                connections={catalog.connections}
                                busy={busy}
                                listModels={(id, revision) =>
                                  service.listConnectionModels(id, revision)
                                }
                                save={(v) =>
                                  void run(() => service.saveProfile(v))
                                }
                              />
                            </ActionDialog>
                          </SetupAnchor>
                          <SetupAnchor
                            code={[
                              "ModelConditionsMissing",
                              ...modelContractIssueCodes,
                            ]}
                            id={profile.id}
                          >
                            <ModelContractForm
                              key={`${profile.revision}:${snapshot.modelContracts?.find((v) => v.id === profile.id)?.revision ?? 0}`}
                              profile={profile}
                              connectionRevision={
                                catalog.connections.find(
                                  (v) => v.id === profile.connectionId,
                                )?.revision ?? 0
                              }
                              setting={snapshot.modelContracts?.find(
                                (v) => v.id === profile.id,
                              )}
                              busy={busy}
                              canConfigure={
                                !snapshot.runIntent &&
                                ["Stopped", "Paused"].includes(
                                  snapshot.lifecycle,
                                )
                              }
                              save={(value) =>
                                void run(() => service.saveModelContract(value))
                              }
                            />
                          </SetupAnchor>
                          {world && (
                            <SetupAnchor
                              code={[
                                "ConnectionRecoveryRequired",
                                "ActivityMethodUnavailable",
                              ]}
                              id={profile.id}
                            >
                              <ConnectionTestPanel
                                service={service}
                                worldId={world.id}
                                profile={profile}
                                counting={
                                  snapshot.modelContracts?.find(
                                    (v) => v.id === profile.id,
                                  )?.spec.estimation.policy ===
                                  "OpenAIExactInputTokens"
                                }
                                busy={busy}
                                canConfigure={
                                  !snapshot.runIntent &&
                                  ["Stopped", "Paused"].includes(
                                    snapshot.lifecycle,
                                  )
                                }
                                canExecute={
                                  snapshot.modelContracts?.find(
                                    (v) => v.id === profile.id,
                                  )?.spec.estimation.policy ===
                                  "OpenAIExactInputTokens"
                                    ? !!snapshot.countedInferenceEnabled
                                    : !!snapshot.realInferenceEnabled
                                }
                                operationActive={
                                  !!snapshot.connectionOperationActive
                                }
                              />
                            </SetupAnchor>
                          )}
                        </div>
                      </article>
                    ))}
                  </div>
                  {!!catalog?.connections.length && (
                    <ActionDialog
                      title="モデルの情報入力"
                      buttonLabel="モデルを登録"
                      busy={busy}
                    >
                      <ProfileEditor
                        key={catalog.profiles.length}
                        connections={catalog.connections}
                        busy={busy}
                        listModels={(id, revision) =>
                          service.listConnectionModels(id, revision)
                        }
                        save={(v) => void run(() => service.saveProfile(v))}
                      />
                    </ActionDialog>
                  )}
                </section>
              )}
            </>
          )}
        </main>
        <footer>
          Mederium {snapshot?.appVersion ? `v${snapshot.appVersion}` : ""}
        </footer>
      </div>
    </CommandFeedbackContext.Provider>
  );
}
export function WorldEditor({
  value,
  busy,
  save,
}: {
  value?: World;
  busy: boolean;
  save: (v: World) => void;
}) {
  const registered = (value?.revision ?? 0) > 0;
  return (
    <Editor
      title="世界の設定"
      saveLabel={registered ? "設定を保存する" : "登録を確定する"}
      busy={busy}
      onSave={(d) =>
        save({
          id: value?.id ?? "",
          revision: value?.revision ?? 0,
          name: text(d, "name"),
          markdown: registered ? value!.markdown : text(d, "markdown"),
          intervalSeconds: number(d, "interval"),
          memoryTurns: value?.memoryTurns ?? 100,
          compressionPercent: value?.compressionPercent ?? 20,
        })
      }
    >
      <Field label="世界の名前">
        <input
          name="name"
          defaultValue={value?.name}
          required
          maxLength={100}
        />
      </Field>
      {registered ? (
        <section className="config-group">
          <h3>WORLD.md（閲覧のみ）</h3>
          <p className="hint">
            登録した世界の基本設定です。別の設定で始める場合は、新しい世界のデータとして登録してください。
          </p>
          <pre className="registered-definition" tabIndex={0}>
            {value!.markdown}
          </pre>
        </section>
      ) : (
        <Field label="世界の背景（WORLD.md）">
          <textarea name="markdown" rows={10} defaultValue={value?.markdown} />
          <span className="hint">
            内容をご確認ください。登録後は変更できません。
          </span>
        </Field>
      )}
      <section className="config-group">
        <h3>会話の進み方</h3>
        <Field label="会話の間隔（1〜86,400秒）">
          <input
            name="interval"
            type="number"
            min="1"
            max="86400"
            required
            defaultValue={value?.intervalSeconds ?? 180}
          />
        </Field>
      </section>
    </Editor>
  );
}
export function PlaceEditor({
  value,
  worldId,
  busy,
  save,
}: {
  value?: Place;
  worldId: string;
  busy: boolean;
  save: (v: Place) => void;
}) {
  return (
    <Editor
      title="場所の設定"
      busy={busy}
      onSave={(d) =>
        save({
          id: value?.id ?? "",
          worldId,
          revision: value?.revision ?? 0,
          name: text(d, "name"),
          markdown: text(d, "markdown"),
        })
      }
    >
      <Field label="場の名前">
        <input
          name="name"
          required
          maxLength={100}
          defaultValue={value?.name}
        />
      </Field>
      <Field label="場所の説明">
        <textarea name="markdown" rows={10} defaultValue={value?.markdown} />
      </Field>
    </Editor>
  );
}
export function AgentEditor({
  value,
  worldId,
  profiles,
  busy,
  save,
}: {
  value?: Agent;
  worldId: string;
  profiles: Profile[];
  busy: boolean;
  save: (v: Agent) => void;
}) {
  const registered = (value?.revision ?? 0) > 0;
  const [icon, setIcon] = useState(value?.iconDataUrl ?? null);
  const [iconLoading, setIconLoading] = useState(false);
  return (
    <Editor
      title={value?.name ?? "新しい住人"}
      saveLabel={registered ? "設定を保存する" : "登録を確定する"}
      busy={busy || iconLoading}
      onSave={(d) =>
        save({
          id: value?.id ?? "",
          worldId,
          revision: value?.revision ?? 0,
          name: text(d, "name"),
          markdown: registered ? value!.markdown : text(d, "markdown"),
          modelProfileId: text(d, "profile") || null,
          iconDataUrl: icon,
        })
      }
    >
      <AvatarPicker
        name={value?.name ?? "新しい住人"}
        value={icon}
        onChange={setIcon}
        onBusy={setIconLoading}
      />
      <Field label="名前">
        <input
          name="name"
          required
          maxLength={100}
          defaultValue={value?.name}
        />
      </Field>
      {registered ? (
        <section className="config-group">
          <h3>SOUL.md（閲覧のみ）</h3>
          <p className="hint">
            登録した住人の基本設定です。別の人格は新しい住人として登録してください。
          </p>
          <pre className="registered-definition" tabIndex={0}>
            {value!.markdown}
          </pre>
        </section>
      ) : (
        <Field label="人格・性格（SOUL.md）">
          <textarea name="markdown" rows={8} defaultValue={value?.markdown} />
          <span className="hint">
            内容をご確認ください。登録後は変更できません。
          </span>
        </Field>
      )}
      <Field label="利用モデル">
        <select name="profile" defaultValue={value?.modelProfileId ?? ""}>
          <option value="">未設定</option>
          {profiles.map((p) => (
            <option key={p.id} value={p.id}>
              {p.modelId}
            </option>
          ))}
        </select>
      </Field>
    </Editor>
  );
}
export function ConnectionEditor({
  value,
  busy,
  save,
}: {
  value?: Connection;
  busy: boolean;
  save: (v: Connection) => void;
}) {
  return (
    <Editor
      title={value?.name ?? "新しい接続先"}
      busy={busy}
      onSave={(d) =>
        save({
          id: value?.id ?? "",
          revision: value?.revision ?? 0,
          name: text(d, "name"),
          url: text(d, "url"),
          authMode: text(d, "auth"),
        })
      }
    >
      <Field label="接続先の名前">
        <input
          name="name"
          required
          maxLength={100}
          defaultValue={value?.name}
        />
      </Field>
      <Field label="API ベース URL">
        <input
          name="url"
          type="url"
          required
          placeholder="https://example.com/v1"
          defaultValue={value?.url}
        />
      </Field>
      <Field label="認証方式">
        <select name="auth" defaultValue={value?.authMode ?? "none"}>
          <option value="none">認証なし</option>
          <option value="bearer">API キー（OSキーストア）</option>
        </select>
      </Field>
      <p className="hint">
        HTTP 接続の登録は送信許可ではありません。API キーは URL
        に含めないでください。
      </p>
    </Editor>
  );
}
function ProfileEditor({
  value,
  connections,
  busy,
  save,
  listModels,
}: {
  value?: Profile;
  connections: Connection[];
  busy: boolean;
  save: (value: Profile) => void;
  listModels: (
    id: string,
    revision: number,
  ) => Promise<import("./application.js").DiscoveredModel[]>;
}) {
  return (
    <ModelRegistration
      value={value}
      connections={connections}
      busy={busy}
      save={save}
      listModels={listModels}
    />
  );
}

function SampleRegistration({
  service,
  busy,
  save,
}: {
  service: ApplicationService;
  busy: boolean;
  save: (value: SampleDraft) => void;
}) {
  const [draft, setDraft] = useState<SampleDraft>();
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    let active = true;
    service.sampleDefinitions().then(
      (value) => {
        if (active) setDraft(value);
      },
      () => {
        if (active) setFailed(true);
      },
    );
    return () => {
      active = false;
    };
  }, [service]);
  if (failed)
    return (
      <p role="alert">
        サンプルを読み込めませんでした。画面を開き直してください。
      </p>
    );
  return draft ? (
    <SampleEditor draft={draft} busy={busy} save={save} />
  ) : (
    <p role="status">サンプルを読み込んでいます。</p>
  );
}
export function SampleEditor({
  draft,
  busy,
  save,
}: {
  draft: SampleDraft;
  busy: boolean;
  save: (value: SampleDraft) => void;
}) {
  const definitions = [draft.world, draft.place, ...draft.agents];
  return (
    <Editor
      title="サンプルの登録内容"
      busy={busy}
      saveLabel="内容を確認して登録を確定する"
      onSave={(data) => {
        const values = definitions.map((_, index) => ({
          name: text(data, `sample-name-${index}`),
          markdown: text(data, `sample-body-${index}`),
        }));
        save({
          world: values[0],
          place: values[1],
          agents: [values[2], values[3], values[4]],
        });
      }}
    >
      <p>
        内容は登録前に修正できます。WORLD.md・SOUL.mdは登録後は変更できません。
      </p>
      {definitions.map((value, index) => (
        <section key={index}>
          <h3>
            {index === 0
              ? "世界 / WORLD.md"
              : index === 1
                ? "場 / PLACE.md"
                : `住人${index - 1} / SOUL.md`}
          </h3>
          <Field label="表示名">
            <input
              name={`sample-name-${index}`}
              defaultValue={value.name}
              required
              maxLength={100}
            />
          </Field>
          <Field label="本文">
            <textarea
              name={`sample-body-${index}`}
              defaultValue={value.markdown}
              rows={8}
              maxLength={65536}
            />
          </Field>
        </section>
      ))}
    </Editor>
  );
}
