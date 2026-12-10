import { useCallback, useEffect, useRef, useState } from "react";
import type {
  ResourceApplicationService,
  Snapshot,
} from "./resourceApplication.js";
import { CommandFeedbackContext } from "./ActionDialog.js";
import { ResourceBudgetAlerts } from "./ResourceBudgetAlerts.js";
import {
  observationMemoryBlockers,
  ResourceObserver,
} from "./ResourceObserver.js";
import type { ObservationReadingSession } from "./ResourceObserver.js";
import { ResourceManagement } from "./ResourceManagement.js";
import type { ResourceCommand, ManagementPage } from "./ResourceManagement.js";
import { ModelResponseCheck } from "./ResourceRecovery.js";
import { ResourceCommandGate } from "./resourceCommandGate.js";

export function resourceErrorMessage(error: unknown): string {
  const messages: Record<string, string> = {
    Conflict:
      "別の処理や設定の変更がありました。開いている確認画面を閉じ、現在の状態を確認してから、必要な操作を開き直してください。",
    InvalidInput: "入力内容を確認してください。",
    BudgetInsufficient:
      "世界の残量が足りません。上限や期間を確認してください。",
    AccountingReviewRequired:
      "利用実績や期間の確認が必要です。「設定」の「復旧」を開いてください。「期間と時計を確認」が表示されていれば開き、「確認が必要な利用」に精算待ちがあれば「保存済み実績で精算」を選んでください。未確定の実績は接続先の明細で確認できた値を入力してください。",
    ConnectionResponseCheckRequired:
      "接続が保留されているため、記憶整理を進められません。この画面を閉じ、「設定」の「復旧」で対象モデルの「モデルの応答を確認」を実行してください。成功したら、記憶整理の復旧を開き直してください。",
    StaleBudgetSnapshot:
      "確認を開いてから設定や利用状況が変わりました。画面を閉じ、今回の内容と上限を確認し直してください。",
    GateClosed:
      "会話を止めて、接続・モデル・世界の上限と住人の準備を確認してください。",
    CredentialUnavailable: "接続先のAPIキー登録を確認してください。",
    ModelVerificationRequired:
      "接続とモデルの設定で、入力計数と総出力上限を確認してください。",
    ModelFixedSnapshotRequired:
      "モデルIDを日付入りの固定版に変更し、上限を確認してください。",
    ModelCapabilitiesChanged:
      "モデルの能力や上限が変わりました。接続とモデルの設定で再確認してください。",
    ModelSourceRequired:
      "入力計数と総出力上限の根拠を、接続とモデルの設定で確認してください。",
    ModelInUse:
      "このモデルを選んでいる住人がいます。「住人たち」の「設定を見る」で会話に使うモデルを変更し、保存してから削除してください。",
    SendingDisabled:
      "外部送信が無効です。「接続とモデル」で「外部送信を有効にする」を確認してください。",
    RouteApprovalRequired:
      "現在の送信経路が承認されていません。「接続とモデル」で対象の接続先を開き、「送信先を承認」から承認してください。",
    WorldBudgetUnconfigured:
      "世界の予算が未設定です。「利用量」の世界の上限設定を保存してください。",
    ModelApiFormatInvalid:
      "この接続先では OpenAI 公式の入力計数を使えません。「API形式とモデル情報を確認」で、接続先に対応する形式を選んで再保存してください。",
    ModelContractMissing: "モデルのトークン上限と安全条件を確認してください。",
    ModelContractChanged:
      "「接続とモデルの設定」で対象モデルの「API形式とモデル情報を確認」を開き、現在の設定を保存してください。",
    ProbeContextLimitRequired:
      "モデルの応答確認には、対象モデルに設定したコンテキスト容量以上のトークン上限が必要です。",
    AlreadySent:
      "この実行は送信済みです。「設定」の「復旧」で実行の状態を確認してください。利用が未確定の場合は、接続先の明細で実績を確認してください。",
  };
  return typeof error === "string" && Object.hasOwn(messages, error)
    ? messages[error]
    : "状態を確認できませんでした。自動再送はしていません。確認画面を閉じ、「設定」の「復旧」に案内が出ているか確認してください。";
}

/** One public native source. Polling reads state; commands never retry work. */
export function ResourceApp({
  service,
}: {
  service: ResourceApplicationService;
}) {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [page, setPage] = useState<"observe" | ManagementPage | "recovery">();
  const [busy, setBusy] = useState(false);
  const [pollError, setPollError] = useState("");
  const [feedback, setFeedback] = useState({
    version: 0,
    error: "",
    notice: "",
  });
  const snapshotReceivedAt = useRef(0);
  const observationReading = useRef<ObservationReadingSession>({
    reading: null,
    scrollTop: 0,
  });
  const alive = useRef(false);
  const gate = useRef(new ResourceCommandGate());
  const stopFlight = useRef(false);
  const [interrupting, setInterrupting] = useState(false);
  const fetching = useRef<Promise<void> | null>(null);
  const refresh = useCallback((): Promise<void> => {
    if (fetching.current) return fetching.current;
    const task = (async () => {
      const value = await service.snapshot();
      if (alive.current) {
        setPage(
          (current) => current ?? (value.catalog.world ? "observe" : "garden"),
        );
        snapshotReceivedAt.current = performance.now();
        setSnapshot(value);
      }
    })().finally(() => {
      if (fetching.current === task) fetching.current = null;
    });
    fetching.current = task;
    return task;
  }, [service]);
  useEffect(() => {
    alive.current = true;
    let disposed = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const read = async () => {
      if (
        !gate.current.busy &&
        !stopFlight.current &&
        document.visibilityState !== "hidden"
      ) {
        try {
          await refresh();
          if (!disposed) setPollError("");
        } catch (error) {
          if (!disposed) {
            setPollError(resourceErrorMessage(error));
          }
        }
      }
    };
    const loop = async () => {
      await read();
      if (!disposed) timer = setTimeout(() => void loop(), 2000);
    };
    const visibility = () => {
      if (document.visibilityState !== "hidden") void read();
    };
    document.addEventListener("visibilitychange", visibility);
    void loop();
    return () => {
      disposed = true;
      alive.current = false;
      clearTimeout(timer);
      document.removeEventListener("visibilitychange", visibility);
    };
  }, [refresh]);
  const command: ResourceCommand = useCallback(
    async (work, notice) => {
      if (gate.current.busy || stopFlight.current) return false;
      setBusy(true);
      try {
        // Finish an older read before work, then fetch the saved result once.
        // A failed command is never automatically repeated.
        const outcome = await gate.current.run(
          () => fetching.current ?? Promise.resolve(),
          work,
          refresh,
        );
        if (outcome === "busy") return false;
        if (alive.current)
          setFeedback((previous) => ({
            version: previous.version + 1,
            error: "",
            notice:
              outcome === "interrupted"
                ? "停止を要求しました。確定済みの結果と保留は維持しています。"
                : typeof notice === "function"
                  ? notice()
                  : notice,
          }));
        return true;
      } catch (error) {
        if (alive.current)
          setFeedback((previous) => ({
            version: previous.version + 1,
            error: resourceErrorMessage(error),
            notice: "",
          }));
        return false;
      } finally {
        if (alive.current) setBusy(false);
      }
    },
    [refresh],
  );
  const interrupt = useCallback(async () => {
    if (stopFlight.current) return;
    stopFlight.current = true;
    gate.current.interrupt();
    setInterrupting(true);
    try {
      await service.control("Stop");
      await refresh();
      if (alive.current)
        setFeedback((previous) => ({
          version: previous.version + 1,
          error: "",
          notice: "停止を要求しました。確定済みの結果と保留は維持しています。",
        }));
    } catch (error) {
      if (alive.current)
        setFeedback((previous) => ({
          version: previous.version + 1,
          error: resourceErrorMessage(error),
          notice: "",
        }));
    } finally {
      stopFlight.current = false;
      if (alive.current) setInterrupting(false);
    }
  }, [service, refresh]);
  const activePage = page === "recovery" ? "settings" : (page ?? "garden");
  const management = activePage !== "observe";
  const scopeWorld =
    activePage === "observe"
      ? snapshot?.catalog.world
      : activePage === "usage" || activePage === "residents"
        ? snapshot?.editingCatalog.world
        : null;
  function tab(id: ManagementPage | "observe", label: string) {
    const unavailable = id === "observe" && !snapshot?.catalog.world;
    return (
      <button
        type="button"
        aria-current={activePage === id ? "page" : undefined}
        disabled={unavailable}
        aria-describedby={unavailable ? "observe-unavailable" : undefined}
        onClick={() => setPage(id)}
      >
        {label}
      </button>
    );
  }
  return (
    <CommandFeedbackContext.Provider
      value={{ ...feedback, busy: busy || interrupting, interrupt }}
    >
      <div className={management ? "layout" : "layout observing"}>
        {!snapshot?.catalog.world && (
          <header>
            <h1>Mederium</h1>
            <p>壁になって推しを愛でる。</p>
            {snapshot && <small>{snapshot.appVersion}</small>}
          </header>
        )}
        <nav className="primary-navigation" aria-label="画面の切り替え">
          <div className="nav-group">
            {tab("observe", "観察")}
            {tab("garden", "箱庭")}
            {tab("residents", "住人")}
          </div>
          {scopeWorld && (
            <span className="world-scope">
              <small>世界</small> {scopeWorld.name}
            </span>
          )}
          <div className="nav-group nav-admin">
            {tab("usage", "利用量")}
            {tab("settings", "設定")}
          </div>
        </nav>
        {snapshot && !snapshot.catalog.world && (
          <small id="observe-unavailable">世界を登録すると観察できます。</small>
        )}
        <main aria-busy={busy || interrupting || !snapshot}>
          {(busy || interrupting || snapshot?.busy) && (
            <button disabled={interrupting} onClick={() => void interrupt()}>
              処理を中断して会話を停止
            </button>
          )}
          {pollError && pollError !== feedback.error && (
            <p role="alert" className="error">
              {pollError}
            </p>
          )}
          {feedback.error && (
            <p role="alert" className="error command-error">
              {feedback.error}
            </p>
          )}
          {snapshot?.lastError &&
            (management ||
              !["Conflict", "GateClosed"].includes(snapshot.lastError) ||
              observationMemoryBlockers(snapshot).length === 0) &&
            resourceErrorMessage(snapshot.lastError) !== feedback.error && (
              <p role="alert" className="error">
                {resourceErrorMessage(snapshot.lastError)}
              </p>
            )}
          {feedback.notice && (
            <p role="status" className="notice">
              {feedback.notice}
            </p>
          )}
          {snapshot && (
            <ResourceBudgetAlerts
              alerts={snapshot.settings.budgetAlerts}
              busy={busy || interrupting}
              onSettings={() => setPage("usage")}
              onDismiss={(alert) => {
                void command(
                  () =>
                    service.dismissBudgetAlert(
                      alert.worldId,
                      alert.periodId,
                      alert.alertRevision,
                    ),
                  "残量の通知を確認済みにしました。",
                );
              }}
            />
          )}
          {!snapshot ? (
            <p>箱庭を読み込んでいます…</p>
          ) : management ? (
            <ResourceManagement
              openRecovery={page === "recovery"}
              page={activePage}
              onNavigate={setPage}
              snapshot={snapshot}
              service={service}
              busy={busy || interrupting}
              command={command}
            />
          ) : (
            <ResourceObserver
              snapshot={snapshot}
              timingObservedAt={pollError ? null : snapshotReceivedAt.current}
              readingSession={observationReading}
              busy={busy || interrupting}
              onManage={() => setPage("garden")}
              onBudget={() => setPage("usage")}
              onRecovery={() => setPage("recovery")}
              renderResponseCheck={(profile) => (
                <ModelResponseCheck
                  profile={profile}
                  snapshot={snapshot}
                  busy={busy || interrupting || snapshot.busy}
                  service={service}
                  command={command}
                  buttonLabel="モデルの応答確認へ"
                />
              )}
              onCare={() => {
                const world = snapshot.catalog.world;
                return world
                  ? command(
                      () => service.care(world.id),
                      "お手入れを受け付けました。",
                    )
                  : Promise.resolve(false);
              }}
              onControl={(action) =>
                command(
                  () => service.control(action),
                  action === "Start"
                    ? "会話の開始を受け付けました。"
                    : "会話の操作を受け付けました。",
                )
              }
              onTheme={(text) =>
                command(
                  () => service.introduceTheme(text),
                  "話題の種を受け付けました。住人には次の会話から届きます。",
                )
              }
            />
          )}
        </main>
      </div>
    </CommandFeedbackContext.Provider>
  );
}
