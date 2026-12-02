import { useState } from "react";
import type {
  ClockReview,
  FiniteReview,
  ResourceApplicationService,
  Snapshot,
  UsageReview,
  OverrunReview,
} from "./resourceApplication.js";
import type { ResourceCommand } from "./ResourceManagement.js";
import { ActionDialog } from "./ActionDialog.js";
import { ResourceRecipient } from "./ResourceEditors.js";
type Limit = Pick<
  FiniteReview,
  "maxTokens" | "maxMetadataRequests" | "maxGenerations"
> & {
  retainedHolds?: string;
  connectionName?: string;
  modelName?: string;
  extraHolds?: { label: string; amount: string }[];
};
type Quote = Limit & { reviewId: string };
type Props = {
  snapshot: Snapshot;
  service: ResourceApplicationService;
  busy: boolean;
  command: ResourceCommand;
};
export function ResourceRecoveryLimit({
  quote,
  busy,
  execute,
}: {
  quote: Limit;
  busy: boolean;
  execute: () => void;
}) {
  return (
    <div>
      {quote.connectionName && (
        <p>
          送信先: {quote.connectionName} / モデル: {quote.modelName}
        </p>
      )}
      <dl>
        <dt>今回のトークン上限</dt>
        <dd>{quote.maxTokens}</dd>
        <dt>計数等の通信の上限</dt>
        <dd>{quote.maxMetadataRequests}回</dd>
        <dt>生成の上限</dt>
        <dd>{quote.maxGenerations}回</dd>
        {quote.retainedHolds !== undefined && (
          <>
            <dt>元の保留</dt>
            <dd>{quote.retainedHolds}</dd>
          </>
        )}
        {quote.extraHolds?.map((hold) => (
          <div key={hold.label}>
            <dt>{hold.label}</dt>
            <dd>{hold.amount}</dd>
          </div>
        ))}
      </dl>
      <p>
        元の保留は解除しません。外部送信にはAPI利用料金が発生します。有効期限を過ぎたり設定が変わると、この確認は無効になります。
      </p>
      <button disabled={busy} onClick={execute}>
        表示した上限で承認して実行
      </button>
    </div>
  );
}
function FiniteDialog({
  title,
  busy,
  enabled,
  command,
  needsLimit = true,
  prepare,
  approve,
  execute,
  children,
}: {
  title: string;
  busy: boolean;
  enabled: boolean;
  command: ResourceCommand;
  needsLimit?: boolean;
  prepare: (maxTokens: string) => Promise<Quote>;
  approve: (reviewId: string) => Promise<unknown>;
  execute: (reviewId: string) => Promise<unknown>;
  children?: React.ReactNode;
}) {
  const [quote, setQuote] = useState<Quote | null>(null);
  return (
    <ActionDialog
      title={title}
      busy={busy}
      disabled={!enabled}
      closeOnSuccess={false}
      onClosed={() => setQuote(null)}
    >
      {children}
      <p>
        会話を停止してから確認してください。この確認だけでは推論を送りません。
      </p>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          const form = new FormData(event.currentTarget);
          const maxTokens = String(form.get("maxTokens") ?? "");
          void command(async () => {
            setQuote(null);
            setQuote(await prepare(maxTokens));
          }, "今回の復旧内容を確認しました。上限と送信先を確認してください。");
        }}
      >
        {needsLimit && (
          <label>
            今回だけ許可するトークン上限
            <input
              name="maxTokens"
              inputMode="numeric"
              pattern="[1-9][0-9]*"
              required
              disabled={busy}
            />
          </label>
        )}
        <button disabled={busy}>今回の内容と上限を確認</button>
      </form>
      {quote && (
        <ResourceRecoveryLimit
          quote={quote}
          busy={busy || !enabled}
          execute={() =>
            void command(async () => {
              setQuote(null);
              await approve(quote.reviewId);
              await execute(quote.reviewId);
            }, "復旧処理の結果を確認しました。会話は明示的に開始してください。")
          }
        />
      )}
    </ActionDialog>
  );
}
function UsageConfirmation({
  executionId,
  service,
  busy,
  command,
}: {
  executionId: string;
  service: ResourceApplicationService;
  busy: boolean;
  command: ResourceCommand;
}) {
  const [review, setReview] = useState<UsageReview | null>(null);
  return (
    <ActionDialog
      title="利用実績を確認"
      busy={busy}
      closeOnSuccess={false}
      onClosed={() => setReview(null)}
    >
      <p>
        プロバイダーの明細で確認した入力と出力を記入してください。不明な値を0として登録しません。この確認は新しい推論を送りません。
      </p>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          const form = new FormData(event.currentTarget);
          void command(async () => {
            setReview(null);
            setReview(
              await service.reviewUsage(executionId, {
                input: String(form.get("input") ?? ""),
                output: String(form.get("output") ?? ""),
              }),
            );
          }, "利用実績の確認内容を表示しました。");
        }}
      >
        <label>
          確認済み入力トークン
          <input
            name="input"
            inputMode="numeric"
            pattern="[0-9]+"
            required
            disabled={busy}
          />
        </label>
        <label>
          確認済み出力トークン
          <input
            name="output"
            inputMode="numeric"
            pattern="[0-9]+"
            required
            disabled={busy}
          />
        </label>
        <button disabled={busy}>実績の確認内容を作成</button>
      </form>
      {review && (
        <>
          <dl>
            <dt>入力</dt>
            <dd>{review.input}</dd>
            <dt>出力</dt>
            <dd>{review.output}</dd>
            <dt>合計</dt>
            <dd>{review.total}</dd>
          </dl>
          <p>
            プロバイダー明細として記録します。元の事実と履歴は残します。安全条件に問題がある場合、確認後も新しい送信を待機します。
          </p>
          <button
            disabled={busy}
            onClick={() =>
              void command(async () => {
                setReview(null);
                await service.approveUsage(review.reviewId);
              }, "利用実績と精算の結果を確認しました。")
            }
          >
            この実績を承認
          </button>
        </>
      )}
    </ActionDialog>
  );
}
function ClockConfirmation({
  service,
  busy,
  command,
}: Pick<Props, "service" | "busy" | "command">) {
  const [review, setReview] = useState<ClockReview | null>(null);
  return (
    <ActionDialog
      title="期間と時計を確認"
      busy={busy}
      closeOnSuccess={false}
      onClosed={() => setReview(null)}
    >
      <p>アプリが確認した時刻と、更新される期間・残る保留を確認します。</p>
      <button
        disabled={busy}
        onClick={() =>
          void command(async () => {
            setReview(null);
            setReview(await service.reviewClock());
          }, "期間の確認内容を表示しました。")
        }
      >
        現在の期間の確認内容を作成
      </button>
      {review && (
        <>
          <p>確認した時刻: {new Date(review.candidateUtcMs).toISOString()}</p>
          {review.grants.map((grant) => (
            <dl key={grant.worldId}>
              <dt>期間開始</dt>
              <dd>{new Date(grant.startsMs).toISOString()}</dd>
              <dt>期間上限</dt>
              <dd>{grant.capacity ?? "上限なし"}</dd>
              <dt>残る保留</dt>
              <dd>{grant.retainedHolds}</dd>
            </dl>
          ))}
          <p>元の保留を維持します。承認だけでは会話を再開しません。</p>
          <button
            disabled={busy}
            onClick={() =>
              void command(async () => {
                setReview(null);
                await service.approveClock(review.reviewId);
              }, "期間と時計の確認を保存しました。")
            }
          >
            表示した期間を承認
          </button>
        </>
      )}
    </ActionDialog>
  );
}
const statuses: Record<string, string> = {
  Known: "確定",
  Unknown: "未確定",
  Reserved: "予約中",
  PendingSettlement: "精算の確認待ち",
  Unsent: "未送信を確認済み",
};
export function ResourceOverrunDetails({
  review,
  busy,
  approve,
}: {
  review: OverrunReview;
  busy: boolean;
  approve: () => void;
}) {
  return (
    <div>
      <p>
        接続先: {review.connectionName} / モデル: {review.modelName} (
        {review.modelId})
      </p>
      <dl>
        <dt>確認された最大の利用量</dt>
        <dd>{review.actual} トークン</dd>
        <dt>見直したモデルの入出力上限</dt>
        <dd>{review.correctedReservation} トークン</dd>
      </dl>
      <p>
        元の利用実績と保留は残します。この承認は実績の削除や世界上限の変更を行いません。
      </p>
      {review.connectionTestRequired && (
        <p>
          承認後も接続の保護は続きます。接続確認は別の操作で行い、API利用料金が発生します。
        </p>
      )}
      <p>
        確認は5分以内でも設定や安全条件が変わると無効になります。ほかに確認が必要な利用があると再開できません。
      </p>
      <button disabled={busy} onClick={approve}>
        確認した内容を承認
      </button>
    </div>
  );
}
function OverrunConfirmation({
  executionId,
  snapshot,
  service,
  busy,
  command,
}: Props & { executionId: string }) {
  const [review, setReview] = useState<OverrunReview | null>(null);
  const [approved, setApproved] = useState(false);
  return (
    <ActionDialog
      title="利用量の超過を確認"
      busy={busy}
      disabled={
        !snapshot.realInferenceEnabled ||
        snapshot.runIntent ||
        !["Stopped", "Paused"].includes(snapshot.lifecycle)
      }
      closeOnSuccess={approved}
      onClosed={() => {
        setReview(null);
        setApproved(false);
      }}
    >
      <p>
        この確認・承認では外部送信しません。会話を停止し、モデル設定で同じモデルの上限を見直して確認を保存してから操作してください。
      </p>
      <p>
        未確定の利用や未完了の精算がある場合は、先に実績を確認してください。
      </p>
      <button
        disabled={busy}
        onClick={() =>
          void command(async () => {
            setReview(null);
            setApproved(false);
            setReview(await service.reviewOverrun(executionId));
          }, "超過の確認内容を表示しました。")
        }
      >
        確認内容を作成
      </button>
      {review && (
        <ResourceOverrunDetails
          review={review}
          busy={busy}
          approve={() => {
            const id = review.reviewId;
            void command(async () => {
              setReview(null);
              await service.approveOverrun(id);
              setApproved(true);
            }, "超過の確認を承認しました。再開は別の操作です。");
          }}
        />
      )}
    </ActionDialog>
  );
}
export function ResourceRecovery({ snapshot, service, busy, command }: Props) {
  return (
    <section aria-label="利用実績と復旧">
      <h3>利用実績と復旧</h3>
      <p>
        未確定の利用と元の保留は、再試行や期間更新だけでは消えません。復旧で同じ実行を自動再送しません。
      </p>
      {snapshot.settings.clockReview && (
        <ClockConfirmation service={service} busy={busy} command={command} />
      )}
      {snapshot.accountingExecutions.length > 0 && (
        <table>
          <caption>確認が必要な利用と直近の実績</caption>
          <thead>
            <tr>
              <th>接続・モデル</th>
              <th>状態</th>
              <th>入力</th>
              <th>出力</th>
              <th>合計</th>
              <th>保留</th>
              <th>確認</th>
            </tr>
          </thead>
          <tbody>
            {snapshot.accountingExecutions.map((execution) => (
              <tr key={execution.executionId}>
                <td>
                  {execution.connectionName}
                  <br />
                  {execution.modelName} ({execution.modelId})
                </td>
                <td>{statuses[execution.status] ?? "確認待ち"}</td>
                <td>{execution.input ?? "—"}</td>
                <td>{execution.output ?? "—"}</td>
                <td>{execution.total ?? "—"}</td>
                <td>{execution.held}</td>
                <td>
                  {execution.status === "Unknown" && (
                    <UsageConfirmation
                      executionId={execution.executionId}
                      service={service}
                      busy={busy}
                      command={command}
                    />
                  )}
                  {execution.status === "PendingSettlement" && (
                    <div>
                      <p>
                        保存済みの実績を使い、未完了の精算を行います。外部送信はありません。会話を止めて操作してください。
                      </p>
                      <button
                        disabled={
                          busy ||
                          snapshot.runIntent ||
                          !["Stopped", "Paused"].includes(snapshot.lifecycle)
                        }
                        onClick={() =>
                          void command(
                            () =>
                              service.repairKnownUsage(
                                execution.executionId,
                                execution.usageRevision,
                              ),
                            "保存済みの実績を精算しました。",
                          )
                        }
                      >
                        保存済み実績で精算
                      </button>
                    </div>
                  )}
                  {execution.overrunReviewRequired && (
                    <OverrunConfirmation
                      executionId={execution.executionId}
                      snapshot={snapshot}
                      service={service}
                      busy={busy}
                      command={command}
                    />
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {snapshot.residents
        .filter(
          (resident) =>
            resident.assessmentExecutionId !== null &&
            resident.assessmentState === "Pending",
        )
        .map((resident) => {
          const agent = snapshot.catalog.agents.find(
            (a) => a.id === resident.id,
          );
          const old = resident.assessmentExecutionId!;
          return (
            <FiniteDialog
              key={resident.id}
              title={`${agent?.name ?? "住人"}の持続力評価を復旧`}
              busy={busy}
              enabled={snapshot.realInferenceEnabled}
              command={command}
              prepare={(maxTokens) =>
                service.reviewStaminaRetry(resident.id, old, maxTokens)
              }
              approve={(id) => service.approveStaminaRetry(id)}
              execute={(id) => service.executeStaminaRetry(id)}
            >
              <ResourceRecipient
                profileId={agent?.modelProfileId ?? null}
                profiles={snapshot.catalog.profiles}
                connections={snapshot.catalog.connections}
              />
              <p>
                新しい実行IDと予約で、一度だけ再評価します。成功済みの評価や元気を作り直す操作ではありません。
              </p>
            </FiniteDialog>
          );
        })}
      {snapshot.catalog.profiles.map((profile) => (
        <FiniteDialog
          key={profile.id}
          title={`${profile.modelId}の接続確認`}
          busy={busy}
          enabled={snapshot.realInferenceEnabled}
          command={command}
          prepare={async (maxTokens) => {
            const review = await service.reviewProbe(profile.id, maxTokens);
            return {
              ...review.budget,
              connectionName: review.connectionName,
              modelName: review.modelName,
              extraHolds: [
                {
                  label: "接続確認の元の保留",
                  amount: review.retainedProbeTokens,
                },
                { label: "世界の元の保留", amount: review.retainedWorldTokens },
              ],
            };
          }}
          approve={(id) => service.approveProbe(id)}
          execute={(id) => service.executeProbe(id)}
        >
          <p>
            接続確認の外部推論にもAPI利用料金が発生します。元の世界の保留を解除する操作ではありません。
          </p>
        </FiniteDialog>
      ))}
      {snapshot.memoryNotices.map((notice) => (
        <article key={notice.jobId}>
          <p>
            {snapshot.catalog.agents.find((a) => a.id === notice.agentId)
              ?.name ?? "住人"}
            の記憶整理を確認してください。確定済みの記憶は保持しています。
          </p>
          {(["Continue", "Reevaluate"] as const).map((action) => (
            <FiniteDialog
              key={action}
              title={
                action === "Continue"
                  ? "記憶整理を上限内で続ける"
                  : "現在の設定で整理方針を確認"
              }
              busy={busy}
              enabled={snapshot.realInferenceEnabled}
              command={command}
              needsLimit={false}
              prepare={() => service.reviewMemoryRecovery(notice.jobId, action)}
              approve={(id) => service.approveMemoryRecovery(id)}
              execute={(id) => service.executeMemoryRecovery(id)}
            >
              <p>
                元の記憶と保留を残して、アプリが今回の処理と上限を確認します。
              </p>
            </FiniteDialog>
          ))}
        </article>
      ))}
    </section>
  );
}
