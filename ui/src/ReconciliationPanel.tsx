import { ActionDialog } from "./ActionDialog.js";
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
const purposes: Record<string, string> = {
  Decision: "発話意思の判断",
  Utterance: "発話生成",
  Summary: "記憶の要約",
  ConnectionTest: "接続確認",
  InputTokenCount: "入力の長さの確認（生成なし）",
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
  onLookup,
}: {
  records: AccountingExecution[];
  busy: boolean;
  canConfigure: boolean;
  onSave: (value: ReconciliationInput) => Promise<boolean>;
  onLookup?: (executionId: string) => Promise<AccountingExecution | null>;
}) {
  const [selected, setSelected] = useState<AccountingExecution | null>(null);
  const [looking, setLooking] = useState(false);
  const [notice, setNotice] = useState("");
  const shown = selected
    ? [
        records.find((v) => v.executionId === selected.executionId) ?? selected,
        ...records.filter((v) => v.executionId !== selected.executionId),
      ]
    : records;
  return (
    <section className="accounting-records">
      <h2>利用明細</h2>

      <p>
        最近の利用を最大100件表示します。未確定の利用がある場合は、その明細で確認・精算できます。
      </p>
      {onLookup && (
        <ActionDialog title="過去の利用明細を探す" busy={busy || looking}>
          <form
            onSubmit={(event) => {
              event.preventDefault();
              const id = String(
                new FormData(event.currentTarget).get("executionId") ?? "",
              ).trim();
              setLooking(true);
              setNotice("");
              void onLookup(id)
                .then((record) => {
                  setSelected(record);
                  if (!record) setNotice("対象の実行が見つかりません。");
                })
                .catch(() =>
                  setNotice(
                    "実行を取得できませんでした。IDを確認してください。",
                  ),
                )
                .finally(() => setLooking(false));
            }}
          >
            <label>
              古い実行をIDで確認
              <input
                name="executionId"
                required
                maxLength={36}
                autoComplete="off"
              />
            </label>
            <button disabled={busy || looking}>実績を表示</button>
            {notice && <p role="status">{notice}</p>}
          </form>
        </ActionDialog>
      )}
      {notice && <p role="status">{notice}</p>}
      {records.length === 0 && <p>精算対象の実行はありません。</p>}
      {shown.map((record) => (
        <ActionDialog
          key={record.executionId}
          title={`${record.actorName ?? "利用"}：${purposes[record.purpose ?? ""] ?? "利用明細"}`}
          busy={busy}
        >
          {record.countedInputTokens != null && (
            <p>
              生成前の入力計数：{record.countedInputTokens}{" "}
              token（計数HTTP自体の生成token消費ではありません）
            </p>
          )}
          {record.reportedUsage ? (
            <p>
              提供元報告: 入力 {record.reportedUsage.input} / 出力{" "}
              {record.reportedUsage.output} / 合計 {record.reportedUsage.total}{" "}
              トークン
              {record.reportedUsage.cachedInput !== null &&
                `（入力のうちキャッシュ済み ${record.reportedUsage.cachedInput}）`}
              {record.reportedUsage.reasoningOutput !== null &&
                `（出力のうち内部推論 ${record.reportedUsage.reasoningOutput}）`}
            </p>
          ) : (
            <p>
              提供元のトークン報告は未確定です。回数・金銭の口座精算とは別に表示します。
            </p>
          )}
          {record.fee && (
            <p>
              API利用料金：
              {record.fee.amount === null
                ? "不明"
                : `${record.fee.amount} USD`}{" "}
              ·{" "}
              {(
                {
                  APIReported: "接続先の報告値",
                  Calculated: "確認した料金から算出",
                  Estimated: "推定値",
                  VerifiedNoCharge: "無課金確認済み",
                  Unknown: "確認できません",
                } as Record<string, string>
              )[record.fee.source] ?? "確認できません"}
            </p>
          )}
          {record.fee?.source === "Unknown" &&
            record.resultStatus !== "Pending" && (
              <ActionDialog
                title="確認した利用料金を記録"
                busy={busy || !canConfigure}
              >
                <p>
                  提供元の利用明細で料金を確認できた場合に記録できます。通常の上限なし利用を続けるために必要な操作ではありません。
                </p>
                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    const money = String(
                      new FormData(e.currentTarget).get("money"),
                    );
                    void onSave({
                      executionId: record.executionId,
                      expectedRevision: record.revision,
                      source: "BillingRecord",
                      money,
                      requests: null,
                      tokens: null,
                    });
                  }}
                >
                  <label className="field">
                    <span>利用明細で確認した料金（USD）</span>
                    <input name="money" inputMode="decimal" required />
                  </label>
                  <label className="checkbox-field">
                    <input type="checkbox" required />
                    提供元の利用明細で確認しました
                  </label>
                  <button type="submit" disabled={busy || !canConfigure}>
                    料金を記録する
                  </button>
                </form>
              </ActionDialog>
            )}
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
          {record.accounts.some((a) => a.unit === "money") && (
            <p>
              金銭口座は同じ1件の費用への制約です。表示金額を合算しないでください。過去の予約が属する期間へ精算します。
            </p>
          )}
          <details>
            <summary>記録の識別番号</summary>
            <p>{record.executionId}</p>
          </details>
          {record.resultStatus !== "Pending" &&
            record.accounts.some(
              (account) =>
                account.state === "Unknown" ||
                account.state === "Held" ||
                !/^0(?:\.0+)?$/.test(account.held),
            ) && (
              <ReconciliationForm
                key={record.revision}
                record={record}
                disabled={busy || looking || !canConfigure}
                onSave={async (value) => {
                  const saved = await onSave(value);
                  if (
                    saved &&
                    selected?.executionId === value.executionId &&
                    onLookup
                  )
                    setSelected(await onLookup(value.executionId));
                  return saved;
                }}
              />
            )}
        </ActionDialog>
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
      <p>
        未入力の口座は変更しません。通信は再送せず、失われた発話は復元しません。
      </p>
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
