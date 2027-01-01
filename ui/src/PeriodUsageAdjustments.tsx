import { useEffect, useRef, useState } from "react";
import { ActionDialog } from "./ActionDialog.js";
import { usageUtc } from "./ResourceUsage.js";
import { distinctName } from "./WorldSetFiles.js";
import type {
  PeriodUsageAccount,
  PeriodUsageScope,
  ResourceApplicationService,
  UsageAdjustmentDetail,
  UsageAdjustmentDraft,
  UsageAdjustmentPeriod,
  UsageAdjustmentPeriods,
  UsageAdjustmentPreview,
} from "./resourceApplication.js";

const accountName = {
  World: "通常観察の世界予算",
  Companion: "観察仲間の専用予算",
};
const disclosure = "予算残量や接続先の請求額は変わりません。";

type Props = {
  service: ResourceApplicationService;
  busy: boolean;
  worlds: { id: string; name: string }[];
  initialWorld: string;
  initialAccount: PeriodUsageAccount;
  revision: string;
};

export function periodLabel(period: UsageAdjustmentPeriod) {
  const start = usageUtc(period.startsMs);
  const range = period.endsMs
    ? `${start} ～ ${usageUtc(period.endsMs)}`
    : `${start} から`;
  return period.current ? `${range}（現在）` : range;
}

export function PeriodUsageAdjustments({
  service,
  busy,
  worlds,
  initialWorld,
  initialAccount,
  revision,
}: Props) {
  const [worldId, setWorldId] = useState(initialWorld);
  const [account, setAccount] = useState(initialAccount);
  const world = worlds.find((item) => item.id === worldId) ?? worlds[0];
  if (!world) return null;
  return (
    <section
      className="settings-card period-usage"
      id="period-usage-adjustments"
      aria-label="予算期間の利用量"
    >
      <h3>予算期間の利用量</h3>
      <label>
        調整対象の世界
        <select
          value={world.id}
          onChange={(event) => setWorldId(event.target.value)}
        >
          {worlds.map((item) => (
            <option key={item.id} value={item.id}>
              {item.name}
            </option>
          ))}
        </select>
      </label>
      <label>
        会計の種類
        <select
          value={account}
          onChange={(event) =>
            setAccount(
              event.target.value === "Companion" ? "Companion" : "World",
            )
          }
        >
          <option value="World">{accountName.World}</option>
          <option value="Companion">{accountName.Companion}</option>
        </select>
      </label>
      <AccountPeriods
        key={`${world.id}:${account}`}
        service={service}
        busy={busy}
        world={world}
        account={account}
        revision={revision}
      />
    </section>
  );
}

function AccountPeriods({
  service,
  busy,
  world,
  account,
  revision,
}: Pick<Props, "service" | "busy" | "revision"> & {
  world: Props["worlds"][number];
  account: PeriodUsageAccount;
}) {
  const [result, setResult] = useState<UsageAdjustmentPeriods>();
  const [failed, setFailed] = useState(false);
  const [selected, setSelected] = useState("");
  const [refresh, setRefresh] = useState(0);
  const worldId = world.id;
  useEffect(() => {
    let active = true;
    void service.adjustmentPeriods(worldId, account).then(
      (value) => {
        if (!active) return;
        setResult(value);
        setFailed(false);
      },
      () => {
        if (active) setFailed(true);
      },
    );
    return () => {
      active = false;
    };
  }, [service, worldId, account, revision, refresh]);
  const periods = result?.periods ?? [];
  const labels = periods.map((period) => ({ name: periodLabel(period) }));
  const period = periods.find((item) => item.id === selected) ?? periods[0];

  return (
    <>
      <button type="button" onClick={() => setRefresh((value) => value + 1)}>
        予算期間の利用量を更新
      </button>
      {failed ? (
        <p role="alert">予算期間を取得できませんでした。</p>
      ) : !result ? (
        <p role="status">予算期間を読み込んでいます…</p>
      ) : !period ? (
        <p>この会計には予算期間がありません。</p>
      ) : (
        <>
          <label>
            調整対象の予算期間（UTC）
            <select
              value={period.id}
              onChange={(event) => setSelected(event.target.value)}
            >
              {periods.map((item, index) => (
                <option key={item.id} value={item.id}>
                  {distinctName(labels, index)}
                </option>
              ))}
            </select>
          </label>
          <PeriodDetail
            key={period.id}
            service={service}
            busy={busy}
            scope={{ worldId, account, periodId: period.id }}
            periodName={distinctName(labels, periods.indexOf(period))}
            worldName={world.name}
            retired={result.retired}
            revision={`${revision}:${refresh}`}
          />
        </>
      )}
    </>
  );
}

function PeriodDetail({
  service,
  busy,
  scope,
  periodName,
  worldName,
  retired,
  revision,
}: Pick<Props, "service" | "busy" | "revision"> & {
  scope: PeriodUsageScope;
  periodName: string;
  worldName: string;
  retired: boolean;
}) {
  const { worldId, account, periodId } = scope;
  const [page, setPage] = useState(0);
  const [refresh, setRefresh] = useState(0);
  const [detail, setDetail] = useState<UsageAdjustmentDetail>();
  const [failed, setFailed] = useState(false);
  const [exportResult, setExportResult] = useState("");
  const [exporting, setExporting] = useState(false);
  useEffect(() => {
    let active = true;
    void service.adjustmentDetail({ worldId, account, periodId }, page).then(
      (value) => {
        if (!active) return;
        setDetail(value);
        setFailed(false);
      },
      () => {
        if (active) setFailed(true);
      },
    );
    return () => {
      active = false;
    };
  }, [service, worldId, account, periodId, page, refresh, revision]);
  if (failed)
    return <p role="alert">予算期間の利用量を取得できませんでした。</p>;
  if (!detail) return <p role="status">予算期間の利用量を読み込んでいます…</p>;
  const dialog = {
    service,
    scope,
    periodName,
    worldName,
    busy,
    onSaved: () => {
      setPage(0);
      setRefresh((value) => value + 1);
    },
  };
  return (
    <>
      <dl className="companion-budget" aria-label="予算期間の集計">
        <div>
          <dt>予算計上（精算済み）</dt>
          <dd>{detail.settled} トークン</dd>
        </div>
        <div>
          <dt>調整後（参考）</dt>
          <dd>{detail.reference} トークン</dd>
        </div>
        <div>
          <dt>記録した差額</dt>
          <dd>{detail.latestDelta ?? "—"}</dd>
        </div>
        {detail.remaining !== undefined && (
          <div>
            <dt>送信判定用の予算残量</dt>
            <dd>
              {detail.remaining === null
                ? "上限なし"
                : `${detail.remaining} トークン`}
            </dd>
          </div>
        )}
        <div>
          <dt>利用量が未確定</dt>
          <dd>{detail.unknown} 件</dd>
        </div>
        <div>
          <dt>利用量判明・精算待ち</dt>
          <dd>{detail.knownUnsettled} 件</dd>
        </div>
      </dl>
      <p>{disclosure}</p>
      {detail.status === "NeedsReview" && (
        <p role="status">
          要確認。差額は履歴にあり、参考値への反映は保留中です。
        </p>
      )}
      {detail.status === "Resolved" && (
        <p>
          対象の利用実績が揃ったため、参考値に精算済み実績を表示しています。
        </p>
      )}
      {retired ? (
        <p>削除済みの世界の調整履歴を表示しています。</p>
      ) : (
        <>
          <AdjustmentDialog {...dialog} cancel={false} />
          {detail.canCancel && <AdjustmentDialog {...dialog} cancel />}
        </>
      )}
      {detail.status === "Cancelled" && (
        <p role="status">最新の調整を取り消しました。</p>
      )}
      <details>
        <summary>調整履歴</summary>
        <p>確定操作の新しい順。時刻は UTC、参考値は確定した時点の値です。</p>
        {!detail.history.length ? (
          <p>調整履歴はありません。</p>
        ) : (
          <div className="usage-table-scroll">
            <table>
              <caption>予算期間の調整履歴</caption>
              <thead>
                <tr>
                  <th scope="col">確定日時（UTC）</th>
                  <th scope="col">差額（トークン）</th>
                  <th scope="col">確定時の参考値</th>
                  <th scope="col">対象実行</th>
                  <th scope="col">理由</th>
                </tr>
              </thead>
              <tbody>
                {detail.history.map((entry) => (
                  <tr key={entry.operationId}>
                    <td>{usageUtc(entry.confirmedMs)}</td>
                    <td>{entry.delta ?? "取消"}</td>
                    <td>{entry.referenceAtConfirmation}</td>
                    <td>
                      {entry.delta === null
                        ? "—"
                        : entry.coverageConfirmed
                          ? `${entry.coveredCount} 件`
                          : "要確認"}
                    </td>
                    <td>{entry.reason || "—"}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
        <button
          type="button"
          disabled={page === 0}
          onClick={() => setPage(page - 1)}
        >
          新しい調整
        </button>
        <button
          type="button"
          disabled={!detail.hasMore}
          onClick={() => setPage(page + 1)}
        >
          古い調整
        </button>
        <button
          type="button"
          disabled={busy || exporting}
          onClick={() => {
            setExporting(true);
            setExportResult("");
            void service
              .exportPeriodAdjustments(scope)
              .then(
                (saved) =>
                  setExportResult(
                    saved
                      ? "調整履歴のCSVを保存しました。"
                      : "CSVの保存を取り消しました。",
                  ),
                () => setExportResult("調整履歴のCSVを保存できませんでした。"),
              )
              .finally(() => setExporting(false));
          }}
        >
          調整履歴CSVを保存
        </button>
        {exportResult && <p role="status">{exportResult}</p>}
      </details>
    </>
  );
}

function AdjustmentDialog({
  service,
  scope,
  periodName,
  worldName,
  busy,
  cancel,
  onSaved,
}: Pick<Props, "service" | "busy"> & {
  scope: PeriodUsageScope;
  periodName: string;
  worldName: string;
  cancel: boolean;
  onSaved: () => void;
}) {
  const [preview, setPreview] = useState<{
    result: UsageAdjustmentPreview;
    draft: UsageAdjustmentDraft;
    operationId: string;
  }>();
  const [working, setWorking] = useState(false);
  const [saved, setSaved] = useState(false);
  const [error, setError] = useState("");
  const flight = useRef(false);

  const run = async (
    task: () => Promise<void>,
    failure: (error: unknown) => void,
  ) => {
    if (flight.current) return;
    flight.current = true;
    setWorking(true);
    setError("");
    try {
      await task();
    } catch (cause) {
      failure(cause);
    } finally {
      setWorking(false);
      flight.current = false;
    }
  };
  return (
    <ActionDialog
      title={cancel ? "利用量の調整を取り消す" : "利用量を調整する"}
      busy={busy || working}
      closeOnSuccess={false}
      onOpened={() => {
        setPreview(undefined);
        setError("");
        setSaved(false);
      }}
    >
      <p>
        {worldName} ／ {accountName[scope.account]} ／ {periodName}
      </p>
      <details>
        <summary>対象の識別情報</summary>
        <dl>
          <dt>世界 ID</dt>
          <dd>{scope.worldId}</dd>
          <dt>予算期間 ID</dt>
          <dd>{scope.periodId}</dd>
        </dl>
      </details>
      <p>{disclosure}</p>
      {!saved ? (
        <form
          onSubmit={(event) => {
            event.preventDefault();
            const fields = new FormData(event.currentTarget);
            const draft: UsageAdjustmentDraft = {
              scope,
              change: cancel
                ? { kind: "Cancel" }
                : {
                    kind: "Set",
                    delta: String(fields.get("delta") ?? "").trim(),
                    reason: String(fields.get("reason") ?? "").trim(),
                    coverageConfirmed: fields.has("coverage"),
                  },
            };
            void run(
              async () => {
                const result = await service.previewPeriodAdjustment(draft);
                setPreview({ result, draft, operationId: crypto.randomUUID() });
              },
              () =>
                setError(
                  "確認できませんでした。対象期間と差額の範囲を確認してください。",
                ),
            );
          }}
          onChange={() => {
            setPreview(undefined);
            setError("");
          }}
        >
          {!cancel && (
            <>
              <p>
                通信の中断などで利用量に差があるときに記録できます。プラスは増加、マイナスは減少です。精算済みの利用量からの差を、絶対値が
                1〜1兆トークンの整数で入力してください。
              </p>
              <label>
                差額（トークン）
                <input
                  name="delta"
                  required
                  maxLength={14}
                  pattern="[+\-]?[0-9]+"
                  disabled={working}
                />
              </label>
              <label>
                調整理由（任意）
                <input name="reason" maxLength={256} disabled={working} />
              </label>
              <label>
                <input name="coverage" type="checkbox" disabled={working} />
                差額の対象がこの世界・会計・期間の記録と一致することを確認した
              </label>
              <p>対象を照合できない差額も、要確認として履歴に保存できます。</p>
            </>
          )}
          {cancel && (
            <p>今回の取消を履歴に加え、参考値を精算済み利用量に戻します。</p>
          )}
          <button type="submit" disabled={busy || working}>
            調整内容を確認
          </button>
          {preview && (
            <>
              <dl>
                <dt>予算計上（精算済み）</dt>
                <dd>{preview.result.settled} トークン</dd>
                <dt>現在の参考値</dt>
                <dd>{preview.result.before} トークン</dd>
                <dt>調整後（参考）</dt>
                <dd>{preview.result.after} トークン</dd>
              </dl>
              {preview.result.status === "NeedsReview" && (
                <p>要確認として履歴に保存します。</p>
              )}
              {preview.result.status === "Applied" && (
                <p>照合した対象実行 {preview.result.coveredCount} 件</p>
              )}
              <button
                type="button"
                disabled={busy || working}
                onClick={() => {
                  void run(
                    async () => {
                      await service.confirmPeriodAdjustment(
                        preview.draft,
                        preview.result.confirmation,
                        preview.operationId,
                      );
                      setSaved(true);
                      onSaved();
                    },
                    (cause) => {
                      if (
                        cause === "StaleBudgetSnapshot" ||
                        cause === "Conflict"
                      ) {
                        setPreview(undefined);
                        setError(
                          "利用実績か調整履歴が更新されました。もう一度、調整内容を確認してください。",
                        );
                      } else {
                        setError(
                          "保存を確認できませんでした。同じ確認内容で再試行できます。",
                        );
                      }
                    },
                  );
                }}
              >
                {cancel ? "取消を確定" : "調整を保存"}
              </button>
            </>
          )}
        </form>
      ) : (
        <p role="status">
          {cancel ? "取消を記録しました。" : "調整を保存しました。"}
        </p>
      )}
      {error && <p role="alert">{error}</p>}
    </ActionDialog>
  );
}
