import { MoneyPolicyPanel } from "./MoneyPolicyPanel.js";
import { activityBudgetInput } from "./activityBudgetInput.js";
import { SetupAnchor, SetupFocusContext } from "./SetupFocus.js";
import { ActionDialog } from "./ActionDialog.js";
import { useState, useContext, useEffect } from "react";
import type { FormEvent, ReactNode } from "react";
import type {
  ActivityBudget,
  Agent,
  BudgetGrant,
  BudgetOverview,
  GlobalBudget,
  BudgetCalendar,
  BudgetTimezone,
} from "./application.js";

type Props = {
  editingTimezone?: BudgetTimezone | null;
  onTimezone?: (value: BudgetTimezone) => void;
  calendar?: BudgetCalendar;
  onConfirmClock?: (revision: number, utcMs: number) => void;
  overview: BudgetOverview;
  agents: (Pick<Agent, "id" | "name"> & { modelProfileId?: string | null })[];
  profiles?: import("./application.js").Profile[];
  connections?: import("./application.js").Connection[];
  contracts?: import("./application.js").ModelContractSetting[];
  onMoneyPolicy?: (v: import("./application.js").MoneyPolicyChoice) => void;
  worldId: string;
  busy: boolean;
  editingGlobal?: GlobalBudget | null;
  editingActivities?: ActivityBudget[];
  editingConnectionTests?: ActivityBudget[];
  onConnectionTest?: (v: ActivityBudget) => void;
  onGlobal: (v: GlobalBudget) => void;
  onActivity: (v: ActivityBudget) => void;
  onGrant: (v: BudgetGrant) => void;
};
const text = (d: FormData, key: string) => String(d.get(key) ?? "");
function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <label className="field">
      <span>{label}</span>
      {children}
    </label>
  );
}
function submit(e: FormEvent<HTMLFormElement>, save: (d: FormData) => void) {
  e.preventDefault();
  save(new FormData(e.currentTarget));
}
function ActivityEditor({
  agent,
  value,
  timezone,
  busy,
  onSave,
  onGrant,
  initialCapacity = "100",
  requestsOnly = false,
  tokensAvailable = false,
}: {
  agent: Pick<Agent, "id" | "name">;
  value?: ActivityBudget;
  timezone: string | null;
  busy: boolean;
  onSave: Props["onActivity"];
  onGrant: Props["onGrant"];
  initialCapacity?: string;
  requestsOnly?: boolean;
  tokensAvailable?: boolean;
}) {
  return (
    <SetupAnchor
      code={[
        "CountBudgetUnavailable",
        "ActivityBudgetMissing",
        "BudgetUnavailable",
        "BudgetNeedsSetup",
        "LegacyActivityBudget",
      ]}
      id={agent.id}
    >
      <section className="card activity-budget-card">
        <h3>{agent.name}の活動予算</h3>
        <ActionDialog title={`${agent.name}の予算を設定`} busy={busy}>
          <form
            onSubmit={(e) =>
              submit(e, (d) => {
                if (!timezone) return;
                onSave(
                  activityBudgetInput(
                    agent.id,
                    value,
                    {
                      unit: text(d, "unit"),
                      refill: text(d, "refill"),
                      capacity: text(d, "capacity"),
                    },
                    timezone,
                  ),
                );
              })
            }
          >
            <fieldset disabled={busy || !timezone}>
              <Field label="方式">
                <select
                  name="unit"
                  required
                  defaultValue={
                    value?.unit === "money" ? "" : (value?.unit ?? "requests")
                  }
                >
                  {value?.unit === "money" && (
                    <option value="" disabled>
                      旧金額方式：新しい方式を選んでください
                    </option>
                  )}
                  <option value="requests">リクエスト回数（おすすめ）</option>
                  {!requestsOnly && (
                    <>
                      <option value="tokens" disabled={!tokensAvailable}>
                        トークン数
                      </option>
                    </>
                  )}
                </select>
              </Field>
              <p>回数：AIを利用した回数に応じて元気が減ります。</p>
              {!requestsOnly && (
                <p>
                  トークン数：AIが処理した入力や出力の量に応じて元気が減ります。
                  {!tokensAvailable &&
                    "接続テストで使用量と安全な上限を確認すると選べます。"}
                </p>
              )}
              {value?.unit === "money" && (
                <p role="alert">
                  これまでの実績と保留を残します。新しい方式と容量を確認・設定してください。金額からの換算は行いません。
                </p>
              )}
              <Field label="基本容量（回数またはトークン数）">
                <input
                  name="capacity"
                  inputMode="decimal"
                  required
                  defaultValue={
                    value?.unit === "money"
                      ? ""
                      : (value?.capacity ?? initialCapacity)
                  }
                />
              </Field>
              <Field label="補充方式">
                <select name="refill" defaultValue={value?.refill ?? "manual"}>
                  <option value="manual">手動</option>
                  <option value="daily">日次</option>
                  <option value="monthly">月次</option>
                </select>
              </Field>
              <p>
                補充の共通タイムゾーン：
                {timezone ?? "先に全体予算で設定してください。"}
              </p>
              <p>
                容量の編集では付与済みの量を増やしません。方式を変えると別の予算枠を作成し、以前の実績・保留を残します。
              </p>
              <button type="submit">活動予算を保存する</button>
            </fieldset>
          </form>
        </ActionDialog>
        {value && value.unit !== "money" && (
          <ActionDialog title={`${agent.name}の活動予算を追加`} busy={busy}>
            <form
              onSubmit={(e) =>
                submit(e, (d) =>
                  onGrant({
                    id: value.accountId,
                    unit: value.unit,
                    amount: text(d, "amount"),
                    revision: 0,
                  }),
                )
              }
            >
              <fieldset disabled={busy}>
                <Field
                  label={`追加する量（${{ money: "USD", requests: "回", tokens: "トークン" }[value.unit] ?? value.unit}）`}
                >
                  <input name="amount" inputMode="decimal" required />
                </Field>
                <button type="submit">活動予算を追加する</button>
              </fieldset>
            </form>
          </ActionDialog>
        )}
      </section>
    </SetupAnchor>
  );
}
const scopes: Record<string, string> = {
  activity: "活動予算",
  app_daily: "アプリ日次上限",
  app_monthly: "アプリ月次上限",
  world_daily: "世界の日次上限",
  world_monthly: "世界の月次上限",
};
export function BudgetPanel({
  editingTimezone,
  onTimezone,
  calendar,
  onConfirmClock,
  overview,
  agents,
  profiles = [],
  connections = [],
  contracts = [],
  onMoneyPolicy,
  worldId,
  busy,
  editingGlobal,
  editingActivities,
  editingConnectionTests,
  onConnectionTest,
  onGlobal,
  onActivity,
  onGrant,
}: Props) {
  const [ids] = useState(() =>
    Array.from({ length: 4 }, () => crypto.randomUUID()),
  );
  const global = editingGlobal ?? overview.global;
  const timezone = editingTimezone ?? overview.timezone;
  const [linked, setLinked] = useState(global?.linked ?? true);
  useEffect(
    () => setLinked(global?.linked ?? true),
    [global?.revision, global?.linked],
  );
  const selectedIssue = useContext(SetupFocusContext);
  const policyTargetId = [
    "MoneyConsentMissing",
    "MoneyProtectionUnavailable",
  ].includes(selectedIssue?.code ?? "")
    ? selectedIssue?.targetId
    : undefined;
  return (
    <section>
      <h1>予算</h1>
      {calendar?.review && (
        <SetupAnchor code="ClockReview">
          <section className="card" aria-label="予算の時計確認">
            <h2>予算の時計を確認</h2>
            <p>
              {{
                backward: "前回より古い会計時刻を検出しました。",
                forward: "PCの時刻が大きく進んだことを検出しました。",
                monotonic:
                  "経過時間を確認できませんでした。予算の時刻を確認してください。",
                unobserved: "終了中の経過時間を確認できませんでした。",
                period_gap: "未確認の期間を飛び越えています。",
              }[calendar.review] ?? "会計時刻の確認が必要です。"}
            </p>
            <p>
              現在の会計時刻（UTC）:{" "}
              {new Date(calendar.observedUtcMs).toISOString()}
            </p>
            {calendar.highWaterMs !== null && (
              <p>
                前回までの会計時刻（UTC）:{" "}
                {new Date(calendar.highWaterMs).toISOString()}
              </p>
            )}
            <p>
              飛び越えた期間の埋合せ付与は行いません。表示した現在期間へ一回だけ移り、未消費残量は繰り越しません。旧保留・実績・債務は保持します。
            </p>
            {calendar.grants.length ? (
              <ul>
                {calendar.grants.map((g) => (
                  <li key={g.accountId}>
                    {g.agentId
                      ? `${agents.find((a) => a.id === g.agentId)?.name ?? "住人"} · `
                      : ""}
                    {scopes[g.scope] ?? g.scope}: 新期間の付与 {g.granted}{" "}
                    {g.unit === "money"
                      ? "USD"
                      : g.unit === "tokens"
                        ? "トークン"
                        : "回"}
                    （現残量 {g.previousAvailable} / 持ち越す保留{" "}
                    {g.retainedHolds}）。債務はこの付与から別途控除します。
                  </li>
                ))}
              </ul>
            ) : (
              <p>期間は更新せず、時計の確認だけを行います。</p>
            )}
            {calendar.cannotConfirm && (
              <p role="status">
                {{
                  TurnActive: "処理中のターンが終了するまで待ってください。",
                  PowerUnavailable: "復帰とアプリの状態を確認してください。",
                  ClockBeforeHighWater:
                    "前回の会計時刻以降になるまで確認できません。",
                  ClockBeforePeriod: "既存期間より古い時刻には戻せません。",
                  InvalidClock: "有効な会計時刻を取得できません。",
                  QuantityOverflow:
                    "保留数量を処理できません。先に利用記録を照合してください。",
                }[calendar.cannotConfirm] ?? "利用記録を確認してください。"}
              </p>
            )}
            <p>この操作では会話を自動再開しません。</p>
            <button
              disabled={busy || !calendar.canConfirm}
              onClick={() =>
                onConfirmClock?.(calendar.revision, calendar.observedUtcMs)
              }
            >
              表示した時刻・付与量を確認する
            </button>
          </section>
        </SetupAnchor>
      )}
      <p>会話と記憶整理の利用量を、同じ活動予算で管理します。</p>
      <SetupAnchor
        code={[
          "GlobalBudgetMissing",
          "MoneyPolicyMissing",
          "MoneyProtectionUnavailable",
          "MoneyConsentMissing",
          "AppDailyBudgetUnavailable",
          "AppMonthlyBudgetUnavailable",
          "WorldDailyBudgetUnavailable",
          "WorldMonthlyBudgetUnavailable",
        ]}
        id={policyTargetId}
      >
        <MoneyPolicyPanel
          preferredProfileId={policyTargetId}
          policy={overview.moneyPolicy}
          worldId={worldId}
          profiles={profiles}
          connections={connections}
          contracts={contracts}
          busy={busy}
          onSave={onMoneyPolicy}
        >
          <form
            className="card"
            key={`global:${global?.revision ?? 0}`}
            onSubmit={(e) =>
              submit(e, (d) =>
                onGlobal({
                  id: worldId,
                  appDailyId: global?.appDailyId ?? ids[0]!,
                  appMonthlyId: global?.appMonthlyId ?? ids[1]!,
                  worldDailyId: global?.worldDailyId ?? ids[2]!,
                  worldMonthlyId: global?.worldMonthlyId ?? ids[3]!,
                  appDaily: text(d, "daily"),
                  appMonthly: text(d, "monthly"),
                  worldDaily: text(d, d.has("linked") ? "daily" : "worldDaily"),
                  worldMonthly: text(
                    d,
                    d.has("linked") ? "monthly" : "worldMonthly",
                  ),
                  linked: d.has("linked"),
                  applyCurrent: d.has("applyCurrent"),
                  timezone:
                    global?.timezone ??
                    overview.timezone?.timezone ??
                    text(d, "timezone"),
                  revision: global?.revision ?? 0,
                }),
              )
            }
          >
            <h2>全体予算（USD）</h2>
            <fieldset disabled={busy}>
              <Field label="日次上限">
                <input
                  name="daily"
                  inputMode="decimal"
                  required
                  defaultValue={global?.appDaily ?? "0"}
                />
              </Field>
              <Field label="月次上限">
                <input
                  name="monthly"
                  inputMode="decimal"
                  required
                  defaultValue={global?.appMonthly ?? "0"}
                />
              </Field>
              <p>
                0
                USDは無制限ではありません。無課金確認済みの接続に限り、金銭予約0で利用できます。
              </p>
              <section className="config-group">
                <h3>世界ごとの上限</h3>
                <label className="checkbox-field">
                  <input
                    type="checkbox"
                    name="linked"
                    checked={linked}
                    onChange={(e) => setLinked(e.target.checked)}
                  />
                  世界の上限をアプリと同額で更新する
                </label>
                {!linked && (
                  <>
                    <Field label="世界の日次上限（リンク解除時・USD）">
                      <input
                        name="worldDaily"
                        inputMode="decimal"
                        required
                        defaultValue={global?.worldDaily ?? "0"}
                      />
                    </Field>
                    <Field label="世界の月次上限（リンク解除時・USD）">
                      <input
                        name="worldMonthly"
                        inputMode="decimal"
                        required
                        defaultValue={global?.worldMonthly ?? "0"}
                      />
                    </Field>
                  </>
                )}
                <Field label="予算のタイムゾーン">
                  <input
                    name="timezone"
                    required
                    disabled={!!global || !!overview.timezone}
                    defaultValue={
                      global?.timezone ??
                      overview.timezone?.timezone ??
                      "Asia/Tokyo"
                    }
                  />
                </Field>
                <label className="checkbox-field">
                  <input type="checkbox" name="applyCurrent" />
                  上限の変更差分を現在期間の付与量にも反映する
                </label>
                <p>
                  アプリと世界の両上限を満たす必要があります。両口座を足した金額が使えるわけではありません。
                </p>
              </section>
              <button type="submit">全体予算を保存する</button>
            </fieldset>
          </form>
        </MoneyPolicyPanel>
      </SetupAnchor>
      {timezone && (
        <ActionDialog title="共通タイムゾーンを変更" busy={busy}>
          <p>
            共通設定：{overview.timezone?.timezone ?? timezone.timezone}
            。各口座の現在期間と切替予定は下に表示します。
          </p>
          <form
            key={`timezone:${timezone.revision}`}
            onSubmit={(e) =>
              submit(e, (d) =>
                onTimezone?.({ ...timezone, timezone: text(d, "newTimezone") }),
              )
            }
          >
            <fieldset disabled={busy || !overview.canConfigure}>
              <Field label="新しい共通タイムゾーン（IANA）">
                <input
                  name="newTimezone"
                  required
                  defaultValue={timezone.timezone}
                />
              </Field>
              <p>
                停止・一時停止中に保存し、各口座の次の境界から適用します。同じ暦日・月の二重付与を避けるため、移行期間が長くなる場合があります。現在の付与・実績・保留は変えず、会話を自動再開しません。
              </p>
              <button type="submit">停止中に、次の境界から適用する</button>
            </fieldset>
          </form>
        </ActionDialog>
      )}
      {!!overview.timezoneTransitions?.length && (
        <section className="card">
          <h2>タイムゾーンの切替予定</h2>
          <ul>
            {overview.timezoneTransitions.map((t) => {
              const account = overview.accounts.find(
                (a) => a.id === t.accountId,
              );
              return (
                <li key={t.accountId}>
                  {account
                    ? (scopes[account.scope] ?? account.scope)
                    : "予算口座"}{" "}
                  → {t.timezone}（旧期間の終了：
                  {new Date(t.afterMs).toISOString()} UTC）
                </li>
              );
            })}
          </ul>
        </section>
      )}
      {agents.map((agent) => {
        const value = (editingActivities ?? overview.activities).find(
          (v) => v.id === agent.id,
        );
        return (
          <ActivityEditor
            key={`${agent.id}:${value?.accountId ?? "new"}:${value?.revision ?? 0}`}
            agent={agent}
            value={value}
            timezone={
              overview.timezone?.timezone ??
              overview.global?.timezone ??
              "Asia/Tokyo"
            }
            busy={busy}
            tokensAvailable={
              overview.methods?.some(
                (m) => m.profileId === agent.modelProfileId && m.tokens,
              ) ?? false
            }
            onSave={onActivity}
            onGrant={onGrant}
          />
        );
      })}
      {onConnectionTest && (
        <ActivityEditor
          key={`connection-test:${worldId}:${(editingConnectionTests ?? overview.connectionTests)?.find((v) => v.id === worldId)?.accountId ?? "new"}:${(editingConnectionTests ?? overview.connectionTests)?.find((v) => v.id === worldId)?.revision ?? 0}`}
          agent={{ id: worldId, name: "接続確認" }}
          value={(editingConnectionTests ?? overview.connectionTests)?.find(
            (v) => v.id === worldId,
          )}
          timezone={
            overview.timezone?.timezone ??
            overview.global?.timezone ??
            "Asia/Tokyo"
          }
          initialCapacity="10"
          requestsOnly
          busy={busy || !overview.canConfigure}
          onSave={onConnectionTest}
          onGrant={onGrant}
        />
      )}
      <h2>残りの予算と利用実績</h2>
      {overview.fees && (
        <section className="card" aria-label="API利用料金の明細">
          <h3>API利用料金</h3>
          <p>確認できた利用料金：{overview.fees.knownNanoUsd} USD</p>
          <p>
            利用料金を確認できないリクエスト：{overview.fees.unknownRequests}回
          </p>
          {overview.fees.estimatedRequests > 0 && (
            <p>
              推定料金のあるリクエスト：{overview.fees.estimatedRequests}
              回（上記の確認済み合計には含みません）
            </p>
          )}
        </section>
      )}
      {overview.global && overview.moneyPolicy?.mode !== "Uncapped" && (
        <p>
          適用済みの実効上限：日次 {overview.effectiveDaily} USD / 月次{" "}
          {overview.effectiveMonthly} USD
        </p>
      )}
      <p>
        全体上限と世界の上限は、同じ利用額に適用する上限です。合算した金額を使えるわけではありません。
      </p>
      {!overview.accounts.length && (
        <p>実LLM用の予算はまだ設定されていません。</p>
      )}
      {overview.accounts.map((a) => (
        <article className="card" key={a.id}>
          <h3>
            {a.agentId
              ? `${agents.find((v) => v.id === a.agentId)?.name ?? "住人"} · `
              : ""}
            {scopes[a.scope] ?? a.scope}
            {!a.active ? "（旧口座・新規利用停止）" : ""}
          </h3>
          <p>
            {a.unit === "money"
              ? "USD"
              : a.unit === "tokens"
                ? "トークン"
                : "回"}{" "}
            ·{" "}
            {a.refill === "manual"
              ? "手動補充"
              : a.refill === "daily"
                ? "日次補充"
                : "月次補充"}{" "}
            · {a.timezone}
          </p>
          <dl className="budget-facts">
            {[
              ["利用可能残量", a.available],
              ["利用済み", a.consumed],
              ["保留中", a.held],
            ].map(([label, value]) => (
              <div key={label}>
                <dt>{label}</dt>
                <dd>{value}</dd>
              </div>
            ))}
          </dl>
          <details>
            <summary>予算の内訳を確認</summary>
            <dl className="budget-facts">
              {[
                ["利用可能残量", a.available],
                ["基本容量", a.capacity],
                ["期間内の付与", a.granted],
                ["期間内の実績", a.consumed],
                ["現在期間の保留", a.held],
                ["旧期間からの保留", a.carriedHolds],
                ["うち利用額が未確定（保留に含む）", a.unknown],
                ["過去の超過利用への充当", a.absorbedDebt],
                ["超過利用訂正の返金", a.refundedDebt],
                ["未精算の超過利用", a.unpaidDebt],
              ].map(([label, value]) => (
                <div key={label}>
                  <dt>{label}</dt>
                  <dd>{value}</dd>
                </div>
              ))}
            </dl>
          </details>
        </article>
      ))}
    </section>
  );
}
