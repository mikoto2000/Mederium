import { useState } from "react";
import type {
  AccountingExecution,
  ReconciliationInput,
} from "./application.js";
const scopes: Record<string, string> = {
  activity: "本人の活動",
  app_daily: "アプリ・日次",
  app_monthly: "アプリ・月次",
  world_daily: "世界・日次",
  world_monthly: "世界・月次",
};
const units: Record<string, string> = {
  money: "USD",
  tokens: "トークン",
  requests: "回数",
};
const statuses: Record<string, string> = {
  NotAvailable: "未取得",
  Partial: "一部未確定",
  Complete: "確定",
  Pending: "処理中",
  Missing: "未取得",
  Invalid: "不採用",
  Valid: "取得済み",
  Held: "予約保留",
  Unknown: "実績不明",
  Settled: "精算済み",
  Released: "解放済み",
};
export function ReconciliationPanel({
  records,
  busy,
  canConfigure,
  onSave,
}: {
  records: AccountingExecution[];
  busy: boolean;
  canConfigure: boolean;
  onSave: (value: ReconciliationInput) => Promise<boolean>;
}) {
  return (
    <section>
      <h2>実行ごとの実績と明示精算</h2>
      <p>
        未入力の口座は変更しません。通信を再送せず、失われた発話は復元しません。接続保留の解除は別の接続確認が必要です。
      </p>
      <p>
        最近の実行を最大100件表示します。回数・トークン・USD金額は、確認した累積実績を入力してください。
      </p>
      {records.length === 0 && <p>精算対象の実行はありません。</p>}
      {records.map((record) => (
        <details key={record.executionId}>
          <summary>
            {record.executionId} ·{" "}
            {statuses[record.usageStatus] ?? record.usageStatus} · 本文{" "}
            {statuses[record.resultStatus] ?? record.resultStatus}
          </summary>
          <table>
            <thead>
              <tr>
                <th>制約</th>
                <th>単位</th>
                <th>予約</th>
                <th>保留</th>
                <th>実績</th>
                <th>状態</th>
              </tr>
            </thead>
            <tbody>
              {record.accounts.map((a) => (
                <tr key={a.scope}>
                  <td>{scopes[a.scope] ?? a.scope}</td>
                  <td>{units[a.unit] ?? a.unit}</td>
                  <td>{a.reserved}</td>
                  <td>{a.held}</td>
                  <td>{a.accounted}</td>
                  <td>{statuses[a.state] ?? a.state}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <p>
            4つの金銭口座は同じ1件の費用への制約です。表示金額を合算しないでください。過去の予約が属する期間へ精算します。
          </p>
          <ReconciliationForm
            key={record.revision}
            record={record}
            disabled={busy || !canConfigure}
            onSave={onSave}
          />
        </details>
      ))}
    </section>
  );
}
function ReconciliationForm({
  record,
  disabled,
  onSave,
}: {
  record: AccountingExecution;
  disabled: boolean;
  onSave: (value: ReconciliationInput) => Promise<boolean>;
}) {
  const [source, setSource] =
    useState<ReconciliationInput["source"]>("ProviderUsage");
  const [confirmed, setConfirmed] = useState(false);
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        if (disabled || !confirmed) return;
        const data = new FormData(event.currentTarget);
        const value = (name: string) => {
          const text = String(data.get(name) ?? "").trim();
          return text === "" ? null : text;
        };
        void onSave({
          executionId: record.executionId,
          expectedRevision: record.revision,
          source,
          requests: source === "ConfirmedNoRequest" ? "0" : value("requests"),
          tokens: source === "ConfirmedNoRequest" ? "0" : value("tokens"),
          money:
            source === "ConfirmedNoRequest"
              ? "0"
              : source === "BillingRecord"
                ? value("money")
                : null,
        });
      }}
    >
      <fieldset disabled={disabled}>
        <label>
          確認した根拠
          <select
            value={source}
            onChange={(event) => {
              setSource(
                event.currentTarget.value as ReconciliationInput["source"],
              );
              setConfirmed(false);
            }}
          >
            <option value="ProviderUsage">提供元の利用記録</option>
            <option value="BillingRecord">請求・利用記録の実額</option>
            <option value="ConfirmedNoRequest">
              提供元で実行・請求なしを確認
            </option>
          </select>
        </label>
        {source !== "ConfirmedNoRequest" && (
          <>
            <label>
              確定した回数（0または1）
              <input
                name="requests"
                inputMode="numeric"
                autoComplete="off"
                maxLength={1}
              />
            </label>
            <label>
              確定した合計トークン
              <input
                name="tokens"
                inputMode="numeric"
                autoComplete="off"
                maxLength={19}
              />
            </label>
            {source === "BillingRecord" && (
              <label>
                確定した1件の費用（USD）
                <input
                  name="money"
                  inputMode="decimal"
                  autoComplete="off"
                  maxLength={32}
                />
              </label>
            )}
          </>
        )}
        <p>
          不明な値を0として入力しないでください。送信済みの確証がある回数は0へ戻せません。料金契約と異なる請求は、契約の再確認まで再利用を止めます。
        </p>
        <label>
          <input
            type="checkbox"
            checked={confirmed}
            onChange={(event) => setConfirmed(event.currentTarget.checked)}
          />
          この実行の根拠と入力内容を確認し、累積実績として精算する
        </label>
        <button disabled={!confirmed}>確認した実績を精算</button>
      </fieldset>
    </form>
  );
}
