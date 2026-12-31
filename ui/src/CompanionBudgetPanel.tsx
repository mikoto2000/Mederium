import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { periodLabel } from "./PeriodUsageAdjustments.js";
import type {
  ResourceApplicationService,
  UsageAdjustmentPeriod,
} from "./resourceApplication.js";
import { distinctName } from "./WorldSetFiles.js";
import type {
  CompanionBudget,
  CompanionService,
  CompanionUsage,
  CompanionUsagePage,
  CompanionWorld,
} from "./companionApplication.js";

const communication: Record<CompanionUsage["communication"], string> = {
  Claimed: "通信結果を確認中",
  Response: "応答受領",
  Interrupted: "通信の終了を確認できない",
  NotDispatched: "未送信",
};

export function CompanionUsageSection({
  service,
  resources,
  initialWorldId,
  focusOnOpen,
  revision,
}: {
  service: CompanionService;
  resources: Pick<ResourceApplicationService, "adjustmentPeriods">;
  initialWorldId?: string;
  focusOnOpen: boolean;
  revision: number;
}) {
  const [worlds, setWorlds] = useState<CompanionWorld[]>();
  const [failed, setFailed] = useState(false);
  const [worldId, setWorldId] = useState(initialWorldId ?? "");
  const heading = useRef<HTMLHeadingElement>(null);
  const world = worlds?.find((item) => item.id === worldId);

  useLayoutEffect(() => {
    if (focusOnOpen) heading.current?.focus();
  }, [focusOnOpen]);

  useEffect(() => {
    let active = true;
    void service.tree().then(
      (items) => {
        if (active) setWorlds(items);
      },
      () => {
        if (active) setFailed(true);
      },
    );
    return () => {
      active = false;
    };
  }, [service]);

  return (
    <section className="settings-card" aria-labelledby="companion-usage">
      <h3 id="companion-usage" tabIndex={-1} ref={heading}>
        観察仲間の利用量
      </h3>
      <p>観察仲間の専用口座は世界ごとに管理します。</p>
      {failed ? (
        <p role="alert">世界の一覧を取得できませんでした。</p>
      ) : !worlds ? (
        <p role="status">世界を読み込んでいます…</p>
      ) : worlds.length === 0 ? (
        <p>まだ世界がありません。箱庭画面で世界を登録できます。</p>
      ) : (
        <>
          <label className="companion-usage-world">
            観察仲間の予算・利用実績を表示する世界
            <select
              value={world?.id ?? ""}
              onChange={(event) => setWorldId(event.target.value)}
            >
              <option value="">世界を選んでください</option>
              {worlds.map((item, index) => (
                <option key={item.id} value={item.id}>
                  {distinctName(worlds, index)}
                </option>
              ))}
            </select>
          </label>
          {world && (
            <CompanionBudgetPanel
              key={world.id}
              service={service}
              resources={resources}
              world={world}
              worldLabel={distinctName(worlds, worlds.indexOf(world))}
              revision={revision}
            />
          )}
        </>
      )}
    </section>
  );
}

function CompanionBudgetPanel({
  service,
  resources,
  world,
  worldLabel,
  revision,
}: {
  service: CompanionService;
  resources: Pick<ResourceApplicationService, "adjustmentPeriods">;
  world: CompanionWorld;
  worldLabel: string;
  revision: number;
}) {
  const worldId = world.id;
  const [change, setChange] = useState(0);
  const [budget, setBudget] = useState<CompanionBudget | null>();
  const [capacity, setCapacity] = useState("");
  const [confirmPeriod, setConfirmPeriod] = useState(false);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let active = true;
    void service.budget(worldId).then(
      (value) => {
        if (active) setBudget(value);
      },
      () => {
        if (active) setError("専用の予算を取得できませんでした。");
      },
    );
    return () => {
      active = false;
    };
  }, [service, worldId, revision, change]);
  const apply = async (action: () => Promise<unknown>, failure: string) => {
    setBusy(true);
    setError("");
    try {
      await action();
      setChange((value) => value + 1);
    } catch {
      setError(failure);
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className="companion-conversation">
      <section className="settings-card">
        <h3>{worldLabel}の観察仲間予算</h3>
        {budget === undefined ? (
          <p>予算を読み込んでいます…</p>
        ) : budget ? (
          <>
            <dl className="companion-budget">
              <div>
                <dt>上限</dt>
                <dd>{budget.capacity.toLocaleString()} トークン</dd>
              </div>
              <div>
                <dt>消費</dt>
                <dd>{budget.consumed.toLocaleString()} トークン</dd>
              </div>
              <div>
                <dt>予約・保留</dt>
                <dd>{budget.held.toLocaleString()} トークン</dd>
              </div>
              <div>
                <dt>利用可能</dt>
                <dd>{budget.available.toLocaleString()} トークン</dd>
              </div>
            </dl>
            {budget.guarded && (
              <p role="status">
                利用実績の確認が必要です。以前の期間の保留も引き続き確認できます。
              </p>
            )}
          </>
        ) : (
          <p>この世界の観察仲間の予算は未設定です。</p>
        )}
        {error && (
          <p role="alert" className="error">
            {error}
          </p>
        )}
        <form
          className="companion-form"
          onSubmit={(event) => {
            event.preventDefault();
            if (!confirmPeriod) {
              setConfirmPeriod(true);
              return;
            }
            void apply(async () => {
              await service.newPeriod(
                worldId,
                budget?.periodId ?? null,
                Number(capacity),
              );
              setConfirmPeriod(false);
            }, "予算を保存できませんでした。現在の期間を読み込み直してください。");
          }}
        >
          <label>
            専用期間の上限（トークン）
            <input
              required
              min={0}
              max={1_000_000_000_000}
              step={1}
              type="number"
              value={capacity}
              onChange={(event) => {
                setCapacity(event.target.value);
                setConfirmPeriod(false);
              }}
            />
          </label>
          {confirmPeriod && (
            <p role="status">
              上限 {Number(capacity).toLocaleString()}{" "}
              トークンで専用期間を開始します。旧期間の実績と保留は保持されます。
            </p>
          )}
          <button disabled={busy || budget === undefined}>
            {confirmPeriod ? "確認して専用期間を開始" : "専用期間の上限を確認"}
          </button>
        </form>
      </section>
      <CompanionUsageList
        service={service}
        resources={resources}
        world={world}
        revision={revision}
        change={change}
        refresh={() => setChange((value) => value + 1)}
        busy={busy}
        apply={apply}
      />
    </div>
  );
}

function CompanionUsageList({
  service,
  resources,
  world,
  revision,
  change,
  refresh,
  busy,
  apply,
}: {
  service: CompanionService;
  resources: Pick<ResourceApplicationService, "adjustmentPeriods">;
  world: CompanionWorld;
  revision: number;
  change: number;
  refresh: () => void;
  busy: boolean;
  apply: (action: () => Promise<unknown>, failure: string) => Promise<void>;
}) {
  const worldId = world.id;
  const [periods, setPeriods] = useState<UsageAdjustmentPeriod[]>([]);
  const [periodError, setPeriodError] = useState(false);
  const [periodId, setPeriodId] = useState<string | null>(null);
  const [cursors, setCursors] = useState<(string | null)[]>([null]);
  const [page, setPage] = useState<CompanionUsagePage>();
  const [readError, setReadError] = useState(false);
  const beforeId = cursors.at(-1) ?? null;
  const labels = periods.map((period) => ({ name: periodLabel(period) }));

  useEffect(() => {
    let active = true;
    void resources.adjustmentPeriods(worldId, "Companion").then(
      ({ periods }) => {
        if (!active) return;
        setPeriods(periods);
        setPeriodError(false);
      },
      () => {
        if (active) setPeriodError(true);
      },
    );
    return () => {
      active = false;
    };
  }, [resources, worldId, revision, change]);

  useEffect(() => {
    let active = true;
    void service.usagePage(worldId, periodId, beforeId).then(
      (value) => {
        if (!active) return;
        setPage(value);
        setReadError(false);
      },
      () => {
        if (!active) return;
        setPage(undefined);
        setReadError(true);
      },
    );
    return () => {
      active = false;
    };
  }, [service, worldId, periodId, beforeId, revision, change]);

  return (
    <section aria-label="観察仲間の利用実績">
      <h3>観察仲間の利用実績</h3>
      {periodError && (
        <p role="alert">専用予算の期間を取得できませんでした。</p>
      )}
      <label className="companion-usage-world">
        観察仲間の利用実績を表示する予算期間（UTC）
        <select
          value={periodId ?? ""}
          disabled={busy}
          onChange={(event) => {
            setPage(undefined);
            setReadError(false);
            setPeriodId(event.target.value || null);
            setCursors([null]);
          }}
        >
          <option value="">すべての専用期間</option>
          {periods.map((period, index) => (
            <option key={period.id} value={period.id}>
              {distinctName(labels, index)}
            </option>
          ))}
        </select>
      </label>
      <button type="button" disabled={busy} onClick={refresh}>
        利用実績を更新
      </button>
      {readError ? (
        <p role="alert">利用実績を取得できませんでした。</p>
      ) : !page ? (
        <p role="status">利用実績を読み込んでいます…</p>
      ) : page.rows.length === 0 ? (
        <p>記録された利用はありません。</p>
      ) : (
        page.rows.map((row) => (
          <article
            className="settings-card companion-entry"
            key={row.operationId}
          >
            <h4>
              {row.purpose === "Chat" ? "チャット" : "観察日誌"} ·{" "}
              {new Date(row.usedMs).toLocaleString("ja-JP")}
            </h4>
            <p>
              {row.connectionName} / {row.model} ·{" "}
              {row.placeId
                ? (world.places.find((p) => p.id === row.placeId)?.name ??
                  row.placeId)
                : "世界全体"}
            </p>
            <p>
              予約 {row.upper.toLocaleString()} · 実績{" "}
              {row.known === null
                ? "未確定"
                : BigInt(row.known).toLocaleString("ja-JP")}{" "}
              · 計上 {row.accounted.toLocaleString()} トークン
            </p>
            <p>
              {communication[row.communication]} ·{" "}
              {row.settlement === "Held" ? "精算保留" : "精算済み"}
              {row.overrun
                ? row.overrunCleared
                  ? " · 上限超過の確認済み"
                  : " · 上限超過"
                : ""}
            </p>
            <details>
              <summary>期間と送信範囲</summary>
              <p>
                期間 {row.periodId} · 実行 {row.operationId}
              </p>
              <ul>
                {row.coverage.map((position) => (
                  <li key={position.placeId + "/" + position.position}>
                    {world.places.find((p) => p.id === position.placeId)
                      ?.name ?? position.placeId}{" "}
                    · ターン {position.position}
                  </li>
                ))}
              </ul>
            </details>
            {row.settlement === "Held" && row.known !== null && (
              <button
                disabled={busy}
                type="button"
                onClick={() =>
                  void apply(
                    () => service.repairUsage(worldId, row.operationId),
                    "保存済みの実績を精算できませんでした。",
                  )
                }
              >
                保存済み実績で精算
              </button>
            )}
            {["Response", "Interrupted"].includes(row.communication) && (
              <UsageCorrection
                row={row}
                busy={busy}
                save={(confirmedTotal) =>
                  apply(
                    () =>
                      service.correctUsage({
                        worldId,
                        operationId: row.operationId,
                        approvalId: crypto.randomUUID(),
                        previouslyKnown: row.known,
                        previousRevision: row.usageRevision,
                        confirmedTotal,
                        providerEnded: true,
                      }),
                    "実績を精算できませんでした。現在の精算状態と明細を確認してください。",
                  )
                }
              />
            )}
            {row.overrun &&
              !row.overrunCleared &&
              row.settlement === "Settled" && (
                <details>
                  <summary>上限超過の保留を確認</summary>
                  <p>
                    「設定」で送信時に使ったモデル設定の上限情報を確認して保存し、専用口座の未精算を解消してください。その設定を削除済みの場合は、同じ接続に同じモデルIDを登録してください。
                  </p>
                  <button
                    disabled={busy}
                    type="button"
                    onClick={() =>
                      void apply(
                        () =>
                          service.acknowledgeOverrun(worldId, row.operationId),
                        "送信時のモデル設定を再確認し、残っている精算を確認してください。",
                      )
                    }
                  >
                    修正済みのモデル契約を確認して保留を解除
                  </button>
                </details>
              )}
          </article>
        ))
      )}
      {page && (cursors.length > 1 || page.nextBeforeId !== null) && (
        <nav aria-label="観察仲間の利用実績のページ">
          <button
            type="button"
            disabled={busy || cursors.length === 1}
            onClick={() => {
              setPage(undefined);
              setCursors(cursors.slice(0, -1));
            }}
          >
            新しい利用実績
          </button>
          <span>{cursors.length} ページ</span>
          <button
            type="button"
            disabled={busy || page.nextBeforeId === null}
            onClick={() => {
              if (!page.nextBeforeId) return;
              setPage(undefined);
              setCursors([...cursors, page.nextBeforeId]);
            }}
          >
            古い利用実績
          </button>
        </nav>
      )}
    </section>
  );
}

function UsageCorrection({
  row,
  busy,
  save,
}: {
  row: CompanionUsage;
  busy: boolean;
  save: (amount: number) => Promise<void>;
}) {
  const [amount, setAmount] = useState("");
  const [verified, setVerified] = useState(false);
  return (
    <details>
      <summary>
        {row.known === null
          ? "接続先の明細で実績を確認"
          : "接続先の明細で実績を訂正"}
      </summary>
      <form
        className="companion-form"
        onSubmit={(event) => {
          event.preventDefault();
          if (verified && amount !== "")
            void save(Number(amount)).then(() => setVerified(false));
        }}
      >
        <label>
          確認できた総使用量（トークン）
          <input
            required
            type="number"
            min={0}
            max={1_000_000_000_000}
            value={amount}
            onChange={(event) => {
              setAmount(event.target.value);
              setVerified(false);
            }}
          />
        </label>
        <label className="companion-check">
          <input
            type="checkbox"
            checked={verified}
            onChange={(event) => setVerified(event.target.checked)}
          />
          接続先の明細でこの実行の終了と総使用量を確認しました。
        </label>
        <button disabled={busy || !verified || amount === ""}>
          この実績で精算する
        </button>
      </form>
    </details>
  );
}
