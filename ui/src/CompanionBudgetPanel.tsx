import { useEffect, useState } from "react";
import type {
  CompanionBudget,
  CompanionService,
  CompanionUsage,
  CompanionWorld,
} from "./companionApplication.js";

const communication: Record<CompanionUsage["communication"], string> = {
  Claimed: "通信結果を確認中",
  Response: "応答受領",
  Interrupted: "通信の終了を確認できない",
  NotDispatched: "未送信",
};

export function CompanionBudgetPanel({
  service,
  world,
  revision,
}: {
  service: CompanionService;
  world: CompanionWorld | undefined;
  revision: number;
}) {
  const worldId = world?.id;
  const [change, setChange] = useState(0);
  const [budget, setBudget] = useState<CompanionBudget | null>();
  const [usage, setUsage] = useState<CompanionUsage[]>([]);
  const [capacity, setCapacity] = useState("");
  const [confirmPeriod, setConfirmPeriod] = useState(false);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!worldId) return;
    let active = true;
    void Promise.all([service.budget(worldId), service.usage(worldId)])
      .then(([nextBudget, nextUsage]) => {
        if (active) {
          setBudget(nextBudget);
          setUsage(nextUsage);
        }
      })
      .catch(() => {
        if (active) setError("専用の予算と利用実績を取得できませんでした。");
      });
    return () => {
      active = false;
    };
  }, [service, worldId, revision, change]);

  if (!world || !worldId)
    return <p>予算と利用実績を確認する世界を選んでください。</p>;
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
        <h3>{world.name}の観察仲間予算</h3>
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
                <dd>
                  {(budget.guarded
                    ? 0
                    : Math.max(
                        0,
                        budget.capacity - budget.consumed - budget.held,
                      )
                  ).toLocaleString()}{" "}
                  トークン
                </dd>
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
      <section aria-label="観察仲間の利用実績">
        <h3>観察仲間の利用実績</h3>
        <button type="button" onClick={() => setChange((value) => value + 1)}>
          利用実績を更新
        </button>
        {usage.length === 0 ? (
          <p>記録された利用はありません。</p>
        ) : (
          usage.map((row) => (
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
                {row.known?.toLocaleString() ?? "未確定"} · 計上{" "}
                {row.accounted.toLocaleString()} トークン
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
                      「設定」で同じ接続・モデルの上限情報を更新し、専用口座の未精算を解消してください。
                    </p>
                    <button
                      disabled={busy}
                      type="button"
                      onClick={() =>
                        void apply(
                          () =>
                            service.acknowledgeOverrun(
                              worldId,
                              row.operationId,
                            ),
                          "同じ接続・モデルの上限情報を更新し、残っている精算を確認してください。",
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
      </section>
    </div>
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
