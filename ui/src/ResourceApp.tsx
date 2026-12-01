import { useCallback, useEffect, useRef, useState } from "react";
import type {
  ResourceApplicationService,
  Snapshot,
} from "./resourceApplication.js";
import { CommandFeedbackContext } from "./ActionDialog.js";
import { ResourceObserver } from "./ResourceObserver.js";
import { ResourceManagement } from "./ResourceManagement.js";
import type { ResourceCommand } from "./ResourceManagement.js";

export function resourceErrorMessage(error: unknown): string {
  const messages: Record<string, string> = {
    Conflict:
      "別の処理や設定の変更がありました。現在の状態を確認してください。",
    DefinitionImmutable: "登録確定したWORLD・SOULは変更できません。",
    InvalidInput: "入力内容を確認してください。",
    BudgetInsufficient:
      "世界の残量が足りません。上限や期間を確認してください。",
    AccountingReviewRequired:
      "未確定の利用や期間の確認が必要です。保留は維持しています。",
    StaleBudgetSnapshot: "設定が変わりました。現在の状態を確認してください。",
    GateClosed:
      "会話を止めて、接続・モデル・世界の上限と住人の準備を確認してください。",
    CredentialUnavailable: "接続先のAPIキー登録を確認してください。",
    ModelContractMissing: "モデルのトークン上限と安全条件を確認してください。",
    ModelContractChanged:
      "モデル設定が変わりました。安全条件を確認してください。",
    AlreadySent:
      "この実行は送信済みです。利用実績と復旧の状態を確認してください。",
  };
  return typeof error === "string" && Object.hasOwn(messages, error)
    ? messages[error]
    : "状態を確認できませんでした。自動再送はしていません。現在の保存状態を確認してください。";
}

/** One public native source. Polling reads state; commands never retry work. */
export function ResourceApp({
  service,
}: {
  service: ResourceApplicationService;
}) {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [page, setPage] = useState<"observe" | "manage">("observe");
  const [busy, setBusy] = useState(false);
  const [pollError, setPollError] = useState("");
  const [feedback, setFeedback] = useState({
    version: 0,
    error: "",
    notice: "",
  });
  const alive = useRef(false);
  const locked = useRef(false);
  const fetching = useRef<Promise<void> | null>(null);
  const refresh = useCallback((): Promise<void> => {
    if (fetching.current) return fetching.current;
    const task = (async () => {
      const value = await service.snapshot();
      if (alive.current) setSnapshot(value);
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
      if (!locked.current && document.visibilityState !== "hidden") {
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
      if (locked.current) return false;
      locked.current = true;
      setBusy(true);
      try {
        // Finish an older read before work, then fetch the saved result once.
        // A failed command is never automatically repeated.
        if (fetching.current) await fetching.current;
        await work();
        await refresh();
        if (alive.current)
          setFeedback((previous) => ({
            version: previous.version + 1,
            error: "",
            notice,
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
        locked.current = false;
        if (alive.current) setBusy(false);
      }
    },
    [refresh],
  );
  const management =
    page === "manage" || (snapshot !== null && snapshot.catalog.world === null);
  return (
    <CommandFeedbackContext.Provider value={{ ...feedback, busy }}>
      <div className={management ? "layout" : "layout observing"}>
        <header>
          <h1>Mederium</h1>
          <p>壁になって推しを愛でる。</p>
          {snapshot && <small>{snapshot.appVersion}</small>}
        </header>
        <nav aria-label="画面の切り替え">
          <button
            aria-current={!management ? "page" : undefined}
            onClick={() => setPage("observe")}
            disabled={!snapshot?.catalog.world}
          >
            観察
          </button>
          <button
            aria-current={management ? "page" : undefined}
            onClick={() => setPage("manage")}
          >
            箱庭の管理
          </button>
        </nav>
        <main aria-busy={busy || !snapshot}>
          {pollError && pollError !== feedback.error && (
            <p role="alert" className="error">
              {pollError}
            </p>
          )}
          {feedback.error && (
            <p role="alert" className="error">
              {feedback.error}
            </p>
          )}
          {feedback.notice && (
            <p role="status" className="notice">
              {feedback.notice}
            </p>
          )}
          {!snapshot ? (
            <p>箱庭を読み込んでいます…</p>
          ) : management ? (
            <ResourceManagement
              snapshot={snapshot}
              service={service}
              busy={busy}
              command={command}
            />
          ) : (
            <ResourceObserver
              snapshot={snapshot}
              busy={busy}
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
                  "話題の種を届けました。",
                )
              }
            />
          )}
        </main>
      </div>
    </CommandFeedbackContext.Provider>
  );
}
