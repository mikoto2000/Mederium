import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type {
  AccountingExecution,
  ClockReview,
  Connection,
  FiniteReview,
  Profile,
  ResourceApplicationService,
  Snapshot,
  UsageReview,
  UsageReviewPage,
} from "./resourceApplication.js";
import type { ResourceCommand } from "./ResourceManagement.js";
import type {
  CompanionConnectionHold,
  CompanionHoldReason,
} from "./companionApplication.js";
import { useContext } from "react";
import {
  ActionDialog,
  CommandFeedbackContext,
  GuidedDialogContext,
} from "./ActionDialog.js";
import { ResourceRecipient } from "./ResourceEditors.js";
type Limit = Pick<FiniteReview, "maxGenerations"> &
  Partial<Pick<FiniteReview, "maxTokens" | "maxMetadataRequests">> & {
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
        <dl className="review-details">
          <dt>送信先</dt>
          <dd>{quote.connectionName}</dd>
          <dt>モデル</dt>
          <dd>{quote.modelName}</dd>
        </dl>
      )}
      <dl>
        {quote.maxTokens !== undefined && (
          <>
            <dt>今回のトークン上限</dt>
            <dd>{quote.maxTokens}</dd>
          </>
        )}
        {quote.maxMetadataRequests !== undefined && (
          <>
            <dt>計数等の通信の上限</dt>
            <dd>{quote.maxMetadataRequests}回</dd>
          </>
        )}
        <dt>生成の上限</dt>
        <dd>{quote.maxGenerations}回</dd>
        {quote.extraHolds?.map((hold) => (
          <div key={hold.label}>
            <dt>{hold.label}</dt>
            <dd>{hold.amount}</dd>
          </div>
        ))}
      </dl>
      <p>
        接続先でAPI利用料金が発生する場合があります。期限切れや設定変更で、この確認は無効になります。
      </p>
      <button disabled={busy} onClick={execute}>
        表示した上限で承認して実行
      </button>
    </div>
  );
}
function FiniteDialog({
  title,
  buttonLabel,
  completionNotice,
  onCompleted,
  onOpened,
  onClosed,
  invalidated,
  guideTarget,
  busy,
  enabled,
  viewBlocked = false,
  command,
  needsLimit = true,
  contextLimit,
  reviewFailureContext,
  activeReviewId,
  prepare,
  approve,
  execute,
  children,
}: {
  title: string;
  buttonLabel?: string;
  completionNotice?: string;
  onCompleted?: () => void;
  onOpened?: () => void;
  onClosed?: () => void;
  invalidated?: string;
  guideTarget?: string;
  busy: boolean;
  enabled: boolean;
  viewBlocked?: boolean;
  command: ResourceCommand;
  needsLimit?: boolean;
  contextLimit?: number;
  reviewFailureContext?: string;
  activeReviewId?: string | null;
  prepare: (maxTokens: string) => Promise<Quote>;
  approve: (reviewId: string) => Promise<unknown>;
  execute: (reviewId: string) => Promise<unknown>;
  children?: React.ReactNode;
}) {
  const [quote, setQuote] = useState<Quote | null>(null);
  const [completed, setCompleted] = useState(false);
  const { retrySnapshot } = useContext(CommandFeedbackContext);
  const invalidatedNotice = useRef<HTMLParagraphElement>(null);
  useLayoutEffect(() => {
    const notice = invalidatedNotice.current;
    if (notice?.closest("dialog")?.open) notice.focus();
  }, [invalidated]);
  const quoteCurrent =
    quote &&
    (activeReviewId === undefined || activeReviewId === quote.reviewId);
  function reset() {
    setQuote(null);
    setCompleted(false);
  }
  return (
    <ActionDialog
      title={title}
      buttonLabel={buttonLabel}
      guideTarget={guideTarget}
      busy={busy}
      disabled={!enabled || viewBlocked}
      closeOnSuccess={completed}
      onOpened={() => {
        reset();
        onOpened?.();
      }}
      onClosed={() => {
        if (completed && onCompleted) queueMicrotask(onCompleted);
        reset();
        onClosed?.();
      }}
    >
      {invalidated ? (
        <p role="status" tabIndex={-1} ref={invalidatedNotice}>
          {invalidated}
        </p>
      ) : (
        <>
          {children}
          <p>
            会話を停止してから、今回の内容と上限を確認してください。確認の段階では推論を送りません。
          </p>
        </>
      )}
      <form
        onSubmit={async (event) => {
          event.preventDefault();
          if (viewBlocked) return;
          const form = new FormData(event.currentTarget);
          const maxTokens = String(contextLimit ?? form.get("maxTokens") ?? "");
          await command(
            async () => {
              setQuote(null);
              setQuote(await prepare(maxTokens));
            },
            "送信先と今回の上限を確認してください。",
            reviewFailureContext,
            false,
          );
        }}
      >
        {contextLimit !== undefined && !invalidated && (
          <p>
            事前の入力計数は行いません。設定済みの文脈容量（{contextLimit}
            トークン）を今回の上限として確保し、応答後に実際の利用量を精算します。
          </p>
        )}
        {needsLimit && contextLimit === undefined && (
          <label>
            今回だけ許可するトークン上限
            <input
              name="maxTokens"
              inputMode="numeric"
              pattern="[1-9][0-9]*"
              required
              disabled={busy || !!invalidated}
            />
          </label>
        )}
        <button disabled={busy || viewBlocked}>今回の内容と上限を確認</button>
      </form>
      {quote && !quoteCurrent && !busy && !retrySnapshot && !invalidated && (
        <p role="status">
          確認内容は現在の状態で使えません。確認内容を作り直してください。
        </p>
      )}
      {quoteCurrent && !invalidated && (
        <ResourceRecoveryLimit
          quote={quote}
          busy={busy || !enabled || viewBlocked}
          execute={() =>
            void command(
              async () => {
                setQuote(null);
                await approve(quote.reviewId);
                await execute(quote.reviewId);
              },
              () => {
                if (completionNotice) setCompleted(true);
                return (
                  completionNotice ??
                  "復旧処理の結果を確認しました。会話は明示的に開始してください。"
                );
              },
            )
          }
        />
      )}
    </ActionDialog>
  );
}
export function ModelResponseCheck({
  profile,
  snapshot,
  service,
  busy,
  command,
  buttonLabel,
  guideTarget,
  blocked = false,
  onCompleted,
  companionTarget,
}: Props & {
  profile: Profile;
  buttonLabel?: string;
  guideTarget?: string;
  blocked?: boolean;
  onCompleted?: () => void;
  companionTarget?: {
    connection: Connection;
    invalidated?: string;
    onOpened: () => void;
    onClosed: () => void;
  };
}) {
  const connection =
    companionTarget?.connection ??
    snapshot.catalog.connections.find(
      (item) => item.id === profile.connectionId,
    );
  const needsConfiguredLimit = snapshot.settings.tokenModels?.some(
    (model) =>
      model.profileId === profile.id &&
      (model.inputMethod === "Unavailable" || !model.totalOutputConfirmed),
  );
  return (
    <FiniteDialog
      title={`モデルの応答を確認 — ${connection?.name ?? "接続先"} / ${profile.modelId}`}
      buttonLabel={buttonLabel}
      guideTarget={guideTarget}
      contextLimit={needsConfiguredLimit ? profile.contextLimit : undefined}
      busy={busy}
      enabled={snapshot.realInferenceEnabled}
      viewBlocked={blocked}
      command={command}
      activeReviewId={snapshot.activeProbeReviewId}
      completionNotice={
        onCompleted
          ? "モデルの応答を確認しました。観察仲間で入力と対象を確認してください。"
          : "モデルの応答を確認しました。観察の準備状況を確認してください。"
      }
      onCompleted={onCompleted}
      onOpened={companionTarget?.onOpened}
      onClosed={companionTarget?.onClosed}
      invalidated={companionTarget?.invalidated}
      prepare={async (maxTokens) => {
        const review = await service.reviewProbe(profile.id, maxTokens);
        return {
          ...review.budget,
          connectionName: review.connectionName,
          modelName: review.modelName,
          extraHolds: [
            {
              label: "以前の応答確認の保留",
              amount: review.retainedProbeTokens,
            },
          ],
        };
      }}
      approve={(id) => service.approveProbe(id)}
      execute={(id) => service.executeProbe(id)}
    >
      <dl className="review-details">
        {connection && (
          <>
            <dt>送信先</dt>
            <dd>{connection.url}</dd>
          </>
        )}
        <dt>送る内容</dt>
        <dd>承認後、確認用に固定の挨拶を1回送ります。</dd>
      </dl>
      <p>接続先で料金が発生する場合があります。</p>
    </FiniteDialog>
  );
}

const holdReasons: Record<CompanionHoldReason, string> = {
  Transport: "接続先との通信に問題がありました。",
  ProviderRejected: "接続先がリクエストを受け付けませんでした。",
  RecoveredUnknown: "前回の通信が完了したか確認できません。",
  CredentialUnavailable: "接続先の認証を確認できませんでした。",
  SecurityRejected: "接続先への送信に必要な安全条件を確認できませんでした。",
};

const holdTargetChanged =
  "対象の登録が変更されたか、削除されました。接続とモデルの設定を確認してください。";
const holdTargetPending = "保留に対応する登録版の反映を待っています。";

export function CompanionResponseCheck({
  hold,
  savedModelId,
  visible,
  snapshot,
  snapshotStale,
  busy,
  service,
  command,
  onCompleted,
}: Props & {
  hold: CompanionConnectionHold;
  savedModelId?: string;
  visible: boolean;
  snapshotStale: boolean;
  onCompleted: () => void;
}) {
  const [opened, setOpened] = useState<{
    profile: Profile;
    connection: Connection;
  } | null>(null);
  const [observedHold, setObservedHold] = useState<{
    hold: CompanionConnectionHold;
    status: "matched" | "invalidated";
  } | null>(null);
  const changedNotice = useRef<HTMLParagraphElement>(null);

  const findProfile = (catalog: Snapshot["catalog"]) =>
    catalog.profiles.find((item) => item.id === hold.profileId);
  const findConnection = (catalog: Snapshot["catalog"]) =>
    catalog.connections.find((item) => item.id === hold.connectionId);
  const profile = findProfile(snapshot.catalog);
  const connection = findConnection(snapshot.catalog);
  const editingProfile = findProfile(snapshot.editingCatalog);
  const editingConnection = findConnection(snapshot.editingCatalog);
  const matchesProfile = (item: Profile | undefined) =>
    item?.connectionId === hold.connectionId &&
    item.revision === hold.profileRevision;

  const matches =
    matchesProfile(profile) &&
    matchesProfile(editingProfile) &&
    connection?.revision === hold.connectionRevision &&
    editingConnection?.revision === hold.connectionRevision &&
    savedModelId === hold.profileId;
  const superseded =
    (savedModelId !== undefined && savedModelId !== hold.profileId) ||
    [profile, editingProfile].some(
      (item) => item !== undefined && item.revision > hold.profileRevision,
    ) ||
    [connection, editingConnection].some(
      (item) => item !== undefined && item.revision > hold.connectionRevision,
    );
  const observedStatus =
    observedHold?.hold === hold ? observedHold.status : undefined;
  const invalidated =
    observedStatus === "invalidated" ||
    (observedStatus === "matched" && !matches) ||
    superseded;
  const nextStatus = invalidated
    ? "invalidated"
    : matches
      ? "matched"
      : undefined;

  useLayoutEffect(() => {
    // An initial mismatch can be an older read. Only a known change invalidates
    // this hold, so matching catalog reads can surface it without a new review.
    if (nextStatus && nextStatus !== observedStatus)
      setObservedHold({ hold, status: nextStatus });
  }, [hold, nextStatus, observedStatus]);

  useLayoutEffect(() => {
    if (!visible) setOpened(null);
  }, [visible]);
  if (!visible) return null;

  const current =
    matches && !invalidated && profile && connection
      ? { profile, connection }
      : null;
  const dialogTarget = opened ?? current;
  const stopped =
    ["Stopped", "Paused"].includes(snapshot.lifecycle) && !snapshot.runIntent;
  const blocked = !snapshot.realInferenceEnabled
    ? "応答確認に必要な外部送信の設定を確認してください。"
    : !stopped
      ? "観察を停止してから、モデルの応答確認を開いてください。"
      : snapshotStale
        ? "最新の状態を読み込んでから、モデルの応答確認を開いてください。"
        : undefined;

  return (
    <>
      {current ? (
        <>
          <div role="alert" className="error">
            <p>この接続先は保留中です</p>
            <p>
              {hold.reason
                ? holdReasons[hold.reason]
                : "保留理由を確認できません。"}
            </p>
          </div>
          <dl className="review-details">
            <dt>接続先</dt>
            <dd>
              {current.connection.name}
              <small>{current.connection.url}</small>
            </dd>
            <dt>対象モデル</dt>
            <dd>{current.profile.modelId}</dd>
          </dl>
          {blocked && <p role="status">{blocked}</p>}
        </>
      ) : (
        <p role="status" ref={changedNotice} tabIndex={-1}>
          {invalidated ? holdTargetChanged : holdTargetPending}
        </p>
      )}
      {dialogTarget && (
        <ModelResponseCheck
          profile={dialogTarget.profile}
          snapshot={snapshot}
          busy={busy}
          service={service}
          command={command}
          buttonLabel="モデルの応答確認へ"
          blocked={invalidated || !!blocked}
          onCompleted={onCompleted}
          companionTarget={{
            connection: dialogTarget.connection,
            invalidated: invalidated ? holdTargetChanged : undefined,
            onOpened: () => setOpened(dialogTarget),
            onClosed: () => {
              setOpened(null);
              if (invalidated)
                queueMicrotask(() => changedNotice.current?.focus());
            },
          }}
        />
      )}
    </>
  );
}

function AccountingOwner({ execution }: { execution: AccountingExecution }) {
  if (execution.scope === "ConnectionTest") return <>接続確認（世界予算外）</>;
  if (!execution.worldId) return <>所有世界不明</>;
  return (
    <>
      {execution.worldName ?? "世界"}
      <small className="accounting-world-id">世界 ID {execution.worldId}</small>
    </>
  );
}

function UsageConfirmation({
  execution,
  service,
  busy,
  command,
}: {
  execution: AccountingExecution;
  service: ResourceApplicationService;
  busy: boolean;
  command: ResourceCommand;
}) {
  const [review, setReview] = useState<UsageReview | null>(null);
  const { executionId } = execution;
  return (
    <ActionDialog
      title="利用実績を確認"
      guideTarget={`usageRecovery:${executionId}`}
      busy={busy}
      closeOnSuccess={false}
      onClosed={() => setReview(null)}
    >
      <p>
        確認先の利用 <AccountingOwner execution={execution} />
      </p>
      <p>
        接続先の明細を見て、この実行の入力と出力を確認してください。不明な値は空欄のままにします。この確認で新しい推論は送りません。
      </p>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          const form = new FormData(event.currentTarget);
          void command(
            async () => {
              setReview(null);
              setReview(
                await service.reviewUsage(executionId, {
                  input: String(form.get("input") ?? ""),
                  output: String(form.get("output") ?? ""),
                }),
              );
            },
            "利用実績の確認内容を表示しました。",
            undefined,
            false,
          );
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
      guideTarget="clock"
      busy={busy}
      closeOnSuccess={false}
      onClosed={() => setReview(null)}
    >
      <p>アプリが確認した時刻と更新される期間を表示します。</p>
      <button
        disabled={busy}
        onClick={() =>
          void command(
            async () => {
              setReview(null);
              setReview(await service.reviewClock());
            },
            "期間の確認内容を表示しました。",
            undefined,
            false,
          )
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
            </dl>
          ))}
          <p>会話を再開するには開始操作が必要です。</p>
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
type MemoryNotice = Snapshot["memoryNotices"][number];
const memoryRecoveryOptions = {
  SettingsChanged: {
    action: "Reevaluate",
    reason: "前回から設定が変わったため、現在の設定で整理を計画し直します。",
  },
  ReplanNeeded: {
    action: "Reevaluate",
    reason:
      "前回の方針では整理を進められませんでした。モデル設定を確認し、整理を計画し直してください。",
  },
  Incomplete: {
    action: "Continue",
    reason:
      "前回と同じ設定で、使える途中結果を引き継ぎ、残りの整理を進めます。",
  },
} as const satisfies Record<
  MemoryNotice["recovery"],
  { action: "Continue" | "Reevaluate"; reason: string }
>;

function MemoryRecoveryDialog({
  notice,
  action,
  snapshot,
  service,
  busy,
  command,
}: Props & { notice: MemoryNotice; action: "Continue" | "Reevaluate" }) {
  const continuing = action === "Continue";
  return (
    <FiniteDialog
      title={
        continuing ? "前回の続きから記憶を整理" : "現在の設定で整理方針を確認"
      }
      busy={busy}
      enabled={snapshot.realInferenceEnabled}
      command={command}
      needsLimit={false}
      guideTarget={`memoryRecovery:${notice.jobId}`}
      reviewFailureContext="今回の上限を確認できませんでした。この確認操作では推論を送っていません。"
      prepare={() => service.reviewMemoryRecovery(notice.jobId, action)}
      approve={(id) => service.approveMemoryRecovery(id)}
      execute={(id) => service.executeMemoryRecovery(id)}
    >
      <p>
        {continuing
          ? "前回と同じ設定と整理方法で、使える途中結果を引き継ぎます。承認後、残りの整理を進めます。"
          : "現在のモデル設定と整理方法で、確定済みの記憶と対象の経験から計画し直します。前回の途中結果は今回の整理には使いません。"}
      </p>
      <p>
        確定済みの記憶と過去の利用履歴は保持します。表示されるトークン数と回数は、今回の処理全体で許可する最大値です。実際の利用量は処理に応じて決まります。
      </p>
    </FiniteDialog>
  );
}
const statuses: Record<string, string> = {
  Unknown: "未確定",
  PendingSettlement: "精算の確認待ち",
};
export const evaluationUsageGuide = "evaluationUsage";

export function ResourceRecovery({
  snapshot,
  service,
  busy,
  command,
  openUsage,
}: Props & { openUsage: () => void }) {
  const guided = useContext(GuidedDialogContext);
  const executions = snapshot.accountingExecutions.filter(
    ({ status, executionId }) =>
      status === "PendingSettlement" ||
      (status === "Unknown" &&
        guided?.target === `usageRecovery:${executionId}`),
  );
  const usageDetailUnconfirmed =
    guided?.target === evaluationUsageGuide ||
    (guided?.target.startsWith("usageRecovery:") &&
      !executions.some(
        ({ executionId }) => guided.target === `usageRecovery:${executionId}`,
      ));
  const assessments = snapshot.residents.filter(
    (resident) =>
      resident.assessmentExecutionId !== null &&
      resident.assessmentState === "Pending",
  );
  const recoveryConnections = snapshot.catalog.connections.filter(
    (connection) =>
      snapshot.recoveryResponseCheckConnectionIds?.includes(connection.id),
  );
  const empty =
    !snapshot.settings.clockReview &&
    executions.length === 0 &&
    assessments.length === 0 &&
    snapshot.memoryNotices.length === 0 &&
    recoveryConnections.length === 0;
  return (
    <section aria-label="復旧">
      <h3 tabIndex={-1}>復旧</h3>
      {usageDetailUnconfirmed ? (
        <p>
          対象の利用実績の明細を確認できません。「利用量」で明細を開き、対象の世界を選んでください。取得できない場合は「明細を更新」で読み込み直せます。
        </p>
      ) : (
        empty && <p>復旧が必要な処理はありません。</p>
      )}
      {snapshot.settings.clockReview && (
        <ClockConfirmation service={service} busy={busy} command={command} />
      )}
      {recoveryConnections.map((connection) => (
        <article key={connection.id}>
          <h4>{connection.name}</h4>
          <p>
            接続が保留中です。モデルの応答を確認してください。過去の利用実績は「利用量」で確認できます。
          </p>
          {snapshot.catalog.profiles
            .filter((profile) => profile.connectionId === connection.id)
            .map((profile) => (
              <ModelResponseCheck
                key={profile.id}
                profile={profile}
                snapshot={snapshot}
                busy={busy}
                service={service}
                command={command}
              />
            ))}
        </article>
      ))}
      {assessments.map((resident) => {
        const agent = snapshot.catalog.agents.find((a) => a.id === resident.id);
        const old = resident.assessmentExecutionId!;
        return (
          <FiniteDialog
            key={resident.id}
            guideTarget={`staminaRecovery:${resident.id}`}
            title={`${agent?.name ?? "住人"}の持続力評価を復旧`}
            busy={busy}
            enabled={snapshot.realInferenceEnabled}
            command={command}
            needsLimit={false}
            prepare={() => service.reviewStaminaRetry(resident.id, old)}
            approve={(id) => service.approveStaminaRetry(id)}
            execute={(id) => service.executeStaminaRetry(id)}
          >
            <ResourceRecipient
              profileId={agent?.modelProfileId ?? null}
              defaultProfileId={snapshot.settings.defaultResidentModelProfileId}
              profiles={snapshot.catalog.profiles}
              connections={snapshot.catalog.connections}
            />
            <p>
              接続が保留中の場合は先に対象モデルの応答を確認してください。前回の利用を保持し、承認後に別の実行として評価を1回行います。結果を受け取ってから今回の利用量を計上します。
            </p>
          </FiniteDialog>
        );
      })}
      {snapshot.memoryNotices.map((notice) => {
        const { action, reason } = memoryRecoveryOptions[notice.recovery];
        const dialogProps = { notice, snapshot, service, busy, command };
        return (
          <article key={notice.jobId}>
            <p>
              {snapshot.catalog.agents.find((a) => a.id === notice.agentId)
                ?.name ?? "住人"}
              の記憶整理を確認してください。確定済みの記憶は保持しています。
            </p>
            <p>
              {notice.failure === "MemorySourceRangeLimit"
                ? "整理対象が一括処理の上限（保持済みの記憶を含む4,096件）を超えたため、送信前に停止しました。"
                : reason}
            </p>
            <MemoryRecoveryDialog
              {...dialogProps}
              key={action}
              action={action}
            />
          </article>
        );
      })}
      {executions.length > 0 && (
        <AccountingTable
          snapshot={snapshot}
          service={service}
          busy={busy}
          command={command}
          executions={executions}
        />
      )}
      <button type="button" onClick={openUsage}>
        利用量で未確定の明細を確認
      </button>
    </section>
  );
}

function AccountingTable({
  snapshot,
  service,
  busy,
  command,
  executions,
}: Props & { executions: AccountingExecution[] }) {
  const guided = useContext(GuidedDialogContext);
  return (
    <div className="usage-table-scroll">
      <table>
        <caption>確認が必要な利用</caption>
        <thead>
          <tr>
            <th>所有世界</th>
            <th>接続・モデル</th>
            <th>状態</th>
            <th>入力</th>
            <th>出力</th>
            <th>合計</th>
            <th>確認</th>
          </tr>
        </thead>
        <tbody>
          {executions.map((execution) => (
            <tr key={execution.executionId}>
              <td id={`accounting-owner-${execution.executionId}`}>
                <AccountingOwner execution={execution} />
              </td>
              <td>
                {execution.connectionName}
                <br />
                {execution.modelName} ({execution.modelId})
              </td>
              <td>{statuses[execution.status] ?? "確認待ち"}</td>
              <td>{execution.input ?? "—"}</td>
              <td>{execution.output ?? "—"}</td>
              <td>{execution.total ?? "—"}</td>
              <td>
                {execution.status === "Unknown" && (
                  <UsageConfirmation
                    execution={execution}
                    service={service}
                    busy={busy}
                    command={command}
                  />
                )}
                {execution.status === "PendingSettlement" &&
                guided?.target === `usageRecovery:${execution.executionId}` ? (
                  <ActionDialog
                    title="保存済み実績で精算"
                    guideTarget={guided.target}
                    busy={busy}
                    disabled={
                      snapshot.runIntent ||
                      !["Stopped", "Paused"].includes(snapshot.lifecycle)
                    }
                  >
                    <p>
                      精算先 <AccountingOwner execution={execution} />
                    </p>
                    <p>
                      {execution.connectionName} / {execution.modelName}
                      の保存済み実績を使って精算します。この操作で外部には送信しません。
                    </p>
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() =>
                        void command(
                          () =>
                            service.repairKnownUsage(
                              execution.executionId,
                              execution.usageRevision,
                            ),
                          "保存済み実績を精算しました。",
                        )
                      }
                    >
                      精算を確定する
                    </button>
                  </ActionDialog>
                ) : (
                  execution.status === "PendingSettlement" && (
                    <div>
                      <p>
                        会話を停止し、保存済みの実績を使って精算します。この操作で外部には送信しません。
                      </p>
                      <button
                        aria-describedby={`accounting-owner-${execution.executionId}`}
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
                  )
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

/** Selector value for connection-check records that belong to no world. */
export const WORLDLESS_REVIEW_WORLD = "world-independent-connection-test";

export function UsageReviewDetails({
  snapshot,
  service,
  busy,
  command,
  worlds,
  initialWorldId,
}: Props & {
  worlds: { id: string; name: string }[];
  initialWorldId?: string;
}) {
  const firstWorld = () =>
    worlds.find(({ id }) => id !== WORLDLESS_REVIEW_WORLD)?.id ??
    worlds[0]?.id ??
    "";
  const [opened, setOpened] = useState(false);
  const [selection, setSelection] = useState({
    id: initialWorldId ?? snapshot.catalog.world?.id ?? "",
    page: 0,
  });
  const [result, setResult] = useState<{
    worldId: string;
    page: number;
    response?: UsageReviewPage;
    failed?: boolean;
  }>();
  const [refresh, setRefresh] = useState(0);
  const feedback = useContext(CommandFeedbackContext);
  const worldId = selection.id
    ? worlds.find(({ id }) => id === selection.id)?.id
    : firstWorld();
  const currentResult =
    result?.worldId === worldId && result?.page === selection.page
      ? result
      : undefined;
  const response = currentResult?.response;
  useEffect(() => {
    if (!opened || !worldId) return;
    let active = true;
    const queryWorldId = worldId === WORLDLESS_REVIEW_WORLD ? null : worldId;
    void service.queryUsageReview(queryWorldId, selection.page).then(
      (value) => {
        if (!active) return;
        setResult({ worldId, page: selection.page, response: value });
      },
      () => {
        if (active) setResult({ worldId, page: selection.page, failed: true });
      },
    );
    return () => {
      active = false;
    };
  }, [opened, worldId, selection.page, service, feedback.version, refresh]);
  if (!worlds.length && !selection.id) return null;
  function select(id: string, page: number) {
    setResult(undefined);
    setSelection({ id, page });
  }
  return (
    <details
      className="settings-card"
      onToggle={(event) => {
        const open = event.currentTarget.open;
        if (open && !selection.id && worldId) select(worldId, 0);
        setOpened(open);
      }}
    >
      <summary>未確定・精算待ちの明細</summary>
      {opened && (
        <>
          <p>個別の利用実績を確認できます。接続確認の利用は世界予算外です。</p>
          <label>
            明細を表示する世界
            <select
              value={worldId ?? ""}
              onChange={(event) => select(event.target.value, 0)}
            >
              {!worldId && (
                <option value="" disabled>
                  世界を選び直す
                </option>
              )}
              {worlds.map((world) => (
                <option key={world.id} value={world.id}>
                  {world.name}
                </option>
              ))}
            </select>
          </label>
          <button
            type="button"
            disabled={!worldId}
            onClick={() => setRefresh((value) => value + 1)}
          >
            明細を更新
          </button>
          {!worldId ? (
            <p role="status">
              選んだ世界の明細を表示できません。世界を選び直してください。
            </p>
          ) : currentResult?.failed ? (
            <p role="alert">明細を取得できませんでした。</p>
          ) : !response ? (
            <p role="status">明細を読み込んでいます…</p>
          ) : (
            <>
              {initialWorldId &&
                worldId !== snapshot.catalog.world?.id &&
                response.executions.some(
                  (execution) =>
                    execution.worldId === worldId &&
                    execution.scope === "World" &&
                    execution.status === "PendingSettlement",
                ) && <p>表示中の世界に確定済みで精算待ちの利用があります。</p>}
              {response.executions.length > 0 ? (
                <AccountingTable
                  snapshot={snapshot}
                  service={service}
                  busy={busy}
                  command={command}
                  executions={response.executions}
                />
              ) : (
                <p>このページに未確定・精算待ちの明細はありません。</p>
              )}
              <button
                type="button"
                disabled={selection.page === 0}
                onClick={() => select(worldId, selection.page - 1)}
              >
                新しい明細
              </button>
              <button
                type="button"
                disabled={!response.hasMore}
                onClick={() => select(worldId, selection.page + 1)}
              >
                古い明細
              </button>
            </>
          )}
        </>
      )}
    </details>
  );
}
