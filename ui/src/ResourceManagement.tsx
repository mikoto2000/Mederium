import { useLayoutEffect, useRef, useState } from "react";
import type {
  Place,
  ResourceApplicationService,
  SampleDraft,
  Snapshot,
} from "./resourceApplication.js";
import { ActionDialog } from "./ActionDialog.js";
import { AgentAvatar } from "./AgentAvatar.js";
import { ResourceGauge } from "./ResourceObserver.js";
import { ResourceConnections } from "./ResourceConnections.js";
import { ResourceRecovery } from "./ResourceRecovery.js";
import { ResourceUsage } from "./ResourceUsage.js";
import {
  ResourceResidentEditor,
  ResourceSampleEditor,
  ResourceRecipient,
  ResourceTokenSettings,
  ResourceVigorSettings,
  ResourceWorldEditor,
  DefinitionCorrection,
} from "./ResourceEditors.js";
export type ResourceCommand = (
  work: () => Promise<unknown>,
  notice: string | (() => string),
) => Promise<boolean>;

function tokenPercent(basisPoints: string | null): string {
  if (basisPoints == null) return "上限なし";
  const n = BigInt(basisPoints);
  return `${n / 100n}.${(n % 100n).toString().padStart(2, "0")}%`;
}
function ResourcePlaceEditor({
  value,
  worldId,
  busy,
  save,
}: {
  value: Place | null;
  worldId: string;
  busy: boolean;
  save: (value: Place) => Promise<boolean>;
}) {
  const [id] = useState(() => value?.id ?? crypto.randomUUID());
  const submitting = useRef(false);
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        if (submitting.current) return;
        submitting.current = true;
        const form = new FormData(event.currentTarget);
        void save({
          id,
          worldId,
          name: String(form.get("name") ?? ""),
          markdown: String(form.get("markdown") ?? ""),
          revision: value?.revision ?? 0,
        }).finally(() => {
          submitting.current = false;
        });
      }}
    >
      <label>
        場の名前
        <input
          name="name"
          required
          maxLength={100}
          defaultValue={value?.name ?? ""}
          disabled={busy}
        />
      </label>
      <label>
        場の様子
        <textarea
          name="markdown"
          defaultValue={value?.markdown ?? ""}
          maxLength={65536}
          disabled={busy}
        />
      </label>
      <button disabled={busy}>場を保存</button>
    </form>
  );
}
export function ResourceManagement({
  snapshot,
  service,
  busy,
  command,
  openRecovery = false,
  onObserve,
}: {
  openRecovery?: boolean;
  onObserve?: () => void;
  snapshot: Snapshot;
  service: ResourceApplicationService;
  busy: boolean;
  command: ResourceCommand;
}) {
  const connectionSettings = useRef<HTMLDetailsElement>(null);
  const recovery = useRef<HTMLDetailsElement>(null);
  useLayoutEffect(() => {
    if (!openRecovery || !recovery.current) return;
    recovery.current.open = true;
    recovery.current.querySelector("summary")?.focus();
  }, [openRecovery]);
  const [samples, setSamples] = useState<SampleDraft | null>(null);
  const catalog = snapshot.editingCatalog;
  const world = catalog.world;
  const tokens = snapshot.settings.worldTokens;
  const vigor = snapshot.settings.worldVigor;
  const memberships = new Map(
    snapshot.editingMemberships.map((m) => [m.agentId, m.present]),
  );
  const residents = new Map(snapshot.residents.map((r) => [r.id, r]));
  const hasModel = snapshot.catalog.profiles.length > 0;
  const needsPreparation =
    !world ||
    !hasModel ||
    !tokens ||
    !snapshot.memberships.some((member) => member.present);
  return (
    <section className="management-hub" aria-label="箱庭の管理">
      <h2>箱庭の管理</h2>
      {needsPreparation && (
        <section className="settings-card" aria-label="観察の準備">
          <h3>観察の準備</h3>
          <ol>
            <li>
              {world ? (
                "世界を登録済み"
              ) : (
                <a href="#world-registration">
                  サンプルまたは自作で世界を登録する
                </a>
              )}
            </li>
            <li>
              <button
                type="button"
                onClick={() => {
                  const details = connectionSettings.current;
                  if (!details) return;
                  details.open = true;
                  details.querySelector("summary")?.focus();
                  details.scrollIntoView({ block: "nearest" });
                }}
              >
                {hasModel
                  ? "接続先とモデルの設定を確認する"
                  : "接続先とモデルを設定する"}
              </button>
            </li>
            <li>
              {tokens ? (
                "世界の予算を設定済み"
              ) : world ? (
                <a href="#world-budget">世界の予算を設定する</a>
              ) : (
                "世界を登録してから予算を設定する"
              )}
            </li>
            <li>
              {world && hasModel && tokens ? (
                <>
                  <a href="#world-residents">住人を準備して場に招く</a>
                  {onObserve && (
                    <button type="button" onClick={onObserve}>
                      観察画面へ
                    </button>
                  )}
                </>
              ) : (
                "準備が整ったら観察画面で開始する"
              )}
            </li>
          </ol>
        </section>
      )}
      {snapshot.legacyDataPresent && (
        <p className="notice">
          以前の保存データはそのまま残しています。この画面では新しい保存領域の箱庭を使います。
        </p>
      )}
      {!world && (
        <section className="settings-card" id="world-registration">
          <h3>ローカルから箱庭を始める</h3>
          <p>
            クラウドの設定やMarkdownの手書きは不要です。まずはサンプルを確認して、世界と住人を登録できます。登録だけでは外部送信しません。
          </p>
          <button
            disabled={busy}
            onClick={() =>
              void command(async () => {
                setSamples(await service.sampleDefinitions());
              }, "サンプル案を読み込みました。")
            }
          >
            サンプルを確認
          </button>
          {samples && (
            <ResourceSampleEditor
              value={samples}
              busy={busy}
              save={(value) =>
                command(
                  () => service.loadSamples(value),
                  "サンプルを登録しました。次は「接続先とモデルを設定する」から準備してください。",
                )
              }
            />
          )}
        </section>
      )}
      <section className="settings-card">
        <h3>世界と場</h3>
        <ActionDialog
          title={world ? "世界の設定" : "自分で世界を登録"}
          busy={busy}
        >
          <ResourceWorldEditor
            key={`${world?.id}:${world?.revision}`}
            value={world ?? undefined}
            busy={busy}
            save={(value) =>
              command(
                () => service.saveWorld(value),
                "世界の設定を受け付けました。",
              )
            }
          />
        </ActionDialog>
        {world && (
          <DefinitionCorrection
            definition={world}
            filename="WORLD.md"
            operationContext={snapshot.operationContext}
            stopped={
              snapshot.lifecycle === "Stopped" &&
              !snapshot.runIntent &&
              !snapshot.busy
            }
            busy={busy}
            save={(value, markdown, context) =>
              command(
                () =>
                  service.correctDefinition(
                    "World",
                    value.id,
                    value.revision,
                    markdown,
                    context,
                  ),
                "WORLD.mdを訂正しました。",
              )
            }
          />
        )}
        {world && (
          <ActionDialog title="場の設定" busy={busy}>
            <ResourcePlaceEditor
              key={`${catalog.place?.id}:${catalog.place?.revision}`}
              value={catalog.place}
              worldId={world.id}
              busy={busy}
              save={(value) =>
                command(
                  () => service.savePlace(value),
                  "場の設定を受け付けました。",
                )
              }
            />
          </ActionDialog>
        )}
        {world && vigor?.worldId === world.id && (
          <ActionDialog title="世界の活気" busy={busy}>
            <ResourceVigorSettings
              key={`${world.id}:${vigor.revision}`}
              value={vigor.value}
              busy={busy}
              save={(value) =>
                command(
                  () =>
                    service.configureWorldVigor(
                      world.id,
                      vigor.revision,
                      value,
                    ),
                  "世界の活気を保存しました。",
                )
              }
            />
          </ActionDialog>
        )}
      </section>
      {world && (
        <>
          <section className="settings-card">
            <h3 id="world-residents">住人たち</h3>
            <div className="resident-cards">
              {catalog.agents.map((agent) => {
                const resident = residents.get(agent.id);
                const present = memberships.get(agent.id) === true;
                return (
                  <article key={agent.id} className="resident-card">
                    <h4>
                      <AgentAvatar
                        name={agent.name}
                        iconDataUrl={agent.iconDataUrl}
                      />
                      {agent.name}
                    </h4>
                    {resident && (
                      <ResourceGauge name={agent.name} gauge={resident.gauge} />
                    )}
                    <p>{present ? "参加中" : "招待待ち"}</p>
                    {!agent.modelProfileId && <p>モデル未選択</p>}
                    {resident?.assessmentState === "Pending" &&
                      !resident.assessmentExecutionId && <p>持続力未評価</p>}
                    <button
                      disabled={busy}
                      onClick={() =>
                        void command(
                          () => service.setMember(agent.id, !present),
                          present
                            ? "退出を受け付けました。"
                            : "招待を受け付けました。",
                        )
                      }
                    >
                      {present ? "場から退出" : "場に招く"}
                    </button>
                    <ActionDialog
                      title={`${agent.name}の設定`}
                      buttonLabel="設定を見る"
                      busy={busy}
                    >
                      <ResourceResidentEditor
                        key={`${agent.id}:${agent.revision}`}
                        value={agent}
                        worldId={world.id}
                        profiles={snapshot.catalog.profiles}
                        connections={snapshot.catalog.connections}
                        busy={busy}
                        save={(value) =>
                          command(
                            () => service.saveAgent(value),
                            "住人の設定を受け付けました。",
                          )
                        }
                      />
                    </ActionDialog>
                    <DefinitionCorrection
                      definition={agent}
                      filename="SOUL.md"
                      operationContext={snapshot.operationContext}
                      stopped={
                        snapshot.lifecycle === "Stopped" &&
                        !snapshot.runIntent &&
                        !snapshot.busy
                      }
                      busy={busy}
                      save={(value, markdown, context) =>
                        command(
                          () =>
                            service.correctDefinition(
                              "Soul",
                              value.id,
                              value.revision,
                              markdown,
                              context,
                            ),
                          "SOUL.mdを訂正しました。",
                        )
                      }
                    />
                    {resident?.canAssess && (
                      <ActionDialog
                        title={`${agent.name}の持続力を評価`}
                        buttonLabel="準備を進める"
                        busy={busy}
                      >
                        <ResourceRecipient
                          profileId={
                            snapshot.catalog.agents.find(
                              (a) => a.id === agent.id,
                            )?.modelProfileId ?? null
                          }
                          profiles={snapshot.catalog.profiles}
                          connections={snapshot.catalog.connections}
                        />
                        <p>
                          SOULを設定済みの接続先へ送信し、世界トークンとAPI利用料金を消費します。成功した評価は一度だけ確定し、元気の量を決めます。
                        </p>
                        {!snapshot.realInferenceEnabled && (
                          <p>
                            この起動環境では外部送信を利用できないため、持続力を評価できません。
                          </p>
                        )}
                        <button
                          disabled={busy || !snapshot.realInferenceEnabled}
                          onClick={() =>
                            void command(
                              () => service.assessStamina(agent.id),
                              "持続力評価の結果を確認しました。",
                            )
                          }
                        >
                          1回だけ評価する
                        </button>
                      </ActionDialog>
                    )}
                    {resident?.assessmentExecutionId && (
                      <p className="notice">
                        前の評価は未確定です。会話を止めて、利用実績と承認付きの復旧を確認してください。
                      </p>
                    )}
                  </article>
                );
              })}
            </div>
            <ActionDialog title="新しい住人を登録" busy={busy}>
              <ResourceResidentEditor
                worldId={world.id}
                profiles={snapshot.catalog.profiles}
                connections={snapshot.catalog.connections}
                busy={busy}
                save={(value, assess) => {
                  let message = "";
                  return command(
                    async () => {
                      const registered = await service.registerResident(
                        value,
                        assess,
                      );
                      const reason = !value.modelProfileId
                        ? "使用するモデルを選んでください。"
                        : registered.preparationRequired ||
                            registered.assessmentState === "Pending"
                          ? "住人カードから持続力の評価と接続設定を確認してください。"
                          : "";
                      message = `${value.name}を登録しました。${reason}`;
                    },
                    () => message,
                  );
                }}
              />
            </ActionDialog>
            <p>
              お手入れは、参加中かどうかにかかわらず準備済みの住人へ届きます。外部送信は行いません。
            </p>
            <button
              type="button"
              disabled={busy}
              onClick={() =>
                void command(
                  () => service.care(world.id),
                  "お手入れを受け付けました。",
                )
              }
            >
              お手入れ
            </button>
          </section>
          <section className="settings-card">
            <h3 id="world-budget">世界のトークン</h3>
            {tokens ? (
              <>
                <dl>
                  <dt>利用可能量</dt>
                  <dd>{tokens.available ?? "上限なし"}</dd>
                  <dt>確定した利用の消費率</dt>
                  <dd>{tokenPercent(tokens.consumptionBasisPoints)}</dd>
                  <dt>確定した利用</dt>
                  <dd>{tokens.consumed}</dd>
                  {tokens.overspent != null && tokens.overspent !== "0" && (
                    <>
                      <dt>確定した超過</dt>
                      <dd>{tokens.overspent}</dd>
                    </>
                  )}
                </dl>
                {tokens.admissionBlocked && (
                  <p className="notice">
                    確定した利用の計上処理を確認するまで、新しい会話を待機します。
                  </p>
                )}
              </>
            ) : (
              <p>世界の上限を確認してから、外部送信を始められます。</p>
            )}
            <ActionDialog title="世界の上限設定" busy={busy}>
              <ResourceTokenSettings
                key={tokens?.revision ?? 0}
                value={tokens ?? undefined}
                busy={busy}
                save={(value) =>
                  command(
                    () =>
                      service.configureWorld(
                        world.id,
                        tokens?.revision ?? 0,
                        value,
                      ),
                    "世界の上限を保存しました。",
                  )
                }
              />
            </ActionDialog>
            {tokens?.cycle === "Manual" && (
              <ActionDialog title="新しい期間に更新" busy={busy}>
                <p>
                  過去期間の利用・保留と履歴を残し、新しい期間を始めます。会話は自動開始しません。
                </p>
                <button
                  disabled={busy}
                  onClick={() =>
                    void command(
                      () => service.renewWorldPeriod(world.id, tokens.revision),
                      "新しい期間へ更新しました。",
                    )
                  }
                >
                  期間を更新する
                </button>
              </ActionDialog>
            )}
          </section>
        </>
      )}
      <details ref={connectionSettings}>
        <summary>接続とモデルの設定</summary>
        <ResourceConnections
          snapshot={snapshot}
          service={service}
          busy={busy}
          command={command}
        />
      </details>
      {world && (
        <details>
          <summary>利用量を確認・CSV保存</summary>
          <ResourceUsage
            key={world.id}
            worldId={world.id}
            service={service}
            busy={busy}
          />
        </details>
      )}
      <details id="usage-recovery" ref={recovery}>
        <summary>利用実績と復旧</summary>
        <ResourceRecovery
          snapshot={snapshot}
          service={service}
          busy={busy}
          command={command}
        />
      </details>
      {snapshot.pending.some((p) => p.status === "Accepted") && (
        <p role="status">
          受け付けた変更は、安全な処理の区切りで反映されます。
        </p>
      )}
    </section>
  );
}
