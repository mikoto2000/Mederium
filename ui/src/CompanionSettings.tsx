import { useContext, useEffect, useState } from "react";
import { CommandFeedbackContext } from "./CommandFeedback.js";
import type {
  CompanionApproval,
  CompanionProfile,
  CompanionService,
} from "./companionApplication.js";
import type { Catalog } from "./resourceApplication.js";

export function CompanionSettings({
  service,
  catalog,
}: {
  service: CompanionService;
  catalog: Catalog;
}) {
  const [draft, setDraft] = useState<CompanionProfile>();
  const [saved, setSaved] = useState<CompanionProfile>();
  const [failed, setFailed] = useState(false);
  const [operation, setOperation] = useState<"save" | "reload">();
  const [staleRevision, setStaleRevision] = useState(false);
  const [needsModelChoice, setNeedsModelChoice] = useState(false);
  const [message, setMessage] = useState("");
  const [saveFailed, setSaveFailed] = useState(false);
  const [approval, setApproval] = useState<CompanionApproval | null>(null);
  const [approvalLoaded, setApprovalLoaded] = useState(false);
  const [approvalLoadFailed, setApprovalLoadFailed] = useState(false);
  const [approvalBusy, setApprovalBusy] = useState(false);
  const [approvalFailed, setApprovalFailed] = useState(false);
  const [approvalMessage, setApprovalMessage] = useState("");
  const [approvalRefresh, setApprovalRefresh] = useState(0);
  const { beginSuccess } = useContext(CommandFeedbackContext);
  const modelId = draft?.modelProfileId ?? "";
  const validModel = catalog.profiles.some((profile) => profile.id === modelId);
  const savedModelId = saved?.modelProfileId;
  const savedModelRetired =
    !!savedModelId && !catalog.profiles.some(({ id }) => id === savedModelId);
  const needsReload = staleRevision || savedModelRetired;
  const canSave =
    !operation && !needsReload && !needsModelChoice && (!modelId || validModel);

  useEffect(() => {
    let active = true;
    void service.profile().then(
      (profile) => {
        if (active) {
          setSaved(profile);
          setDraft(profile);
        }
      },
      () => {
        if (active) setFailed(true);
      },
    );
    return () => {
      active = false;
    };
  }, [service]);

  function reload() {
    if (operation || !draft || !saved) return;
    setOperation("reload");
    setMessage("");
    setSaveFailed(false);
    void service
      .profile()
      .then(
        (latest) => {
          setSaved(latest);
          setDraft({
            revision: latest.revision,
            name: draft.name === saved.name ? latest.name : draft.name,
            soul: draft.soul === saved.soul ? latest.soul : draft.soul,
            memoryBytes:
              draft.memoryBytes === saved.memoryBytes
                ? latest.memoryBytes
                : draft.memoryBytes,
            modelProfileId: null,
          });
          setStaleRevision(false);
          setNeedsModelChoice(true);
        },
        () => {
          setMessage(
            "最新版を読み込めませんでした。下書きは保持されています。",
          );
          setSaveFailed(true);
        },
      )
      .finally(() => setOperation(undefined));
  }

  const catalogRevision = [
    ...catalog.profiles.map(({ id, revision }) => `${id}:${revision}`),
    ...catalog.connections.map(({ id, revision }) => `${id}:${revision}`),
  ].join("|");
  useEffect(() => {
    let active = true;
    // While the approval is re-read after a catalog change, do not keep showing
    // the previous "pre-approved" state beside the new destination.
    setApprovalLoaded(false);
    setApprovalLoadFailed(false);
    void service.approval().then(
      (current) => {
        if (!active) return;
        setApproval(current);
        setApprovalLoaded(true);
      },
      () => {
        if (!active) return;
        setApprovalLoaded(true);
        setApprovalLoadFailed(true);
      },
    );
    return () => {
      active = false;
    };
  }, [service, catalogRevision, approvalRefresh]);

  function reloadApproval() {
    setApprovalLoaded(false);
    setApprovalLoadFailed(false);
    setApprovalRefresh((count) => count + 1);
  }

  function approve() {
    if (approvalBusy || !saved || !saved.modelProfileId) return;
    const notifySuccess = beginSuccess?.();
    setApprovalBusy(true);
    setApprovalFailed(false);
    setApprovalMessage("");
    void service
      .approveCompanion(saved.revision, saved.modelProfileId)
      .then(
        (next) => {
          setApproval(next);
          setApprovalLoaded(true);
          setApprovalLoadFailed(false);
          notifySuccess?.("事前承認を記録しました。");
        },
        () => {
          setApprovalFailed(true);
          setApprovalMessage(
            "事前承認を記録できませんでした。モデルとプロフィールを保存し直してください。",
          );
        },
      )
      .finally(() => setApprovalBusy(false));
  }

  function revoke() {
    if (approvalBusy) return;
    const notifySuccess = beginSuccess?.();
    setApprovalBusy(true);
    setApprovalFailed(false);
    setApprovalMessage("");
    void service
      .revokeApproval()
      .then(
        () => {
          setApproval(null);
          setApprovalLoaded(true);
          setApprovalLoadFailed(false);
          notifySuccess?.("事前承認を取り消しました。");
          setApprovalMessage(
            "実行中の処理は取り消されず、観察仲間画面で「観察仲間の処理を中止」から止められます。",
          );
        },
        () => {
          setApprovalFailed(true);
          setApprovalMessage("事前承認を取り消せませんでした。");
        },
      )
      .finally(() => setApprovalBusy(false));
  }

  const approvedModel = catalog.profiles.find(({ id }) => id === savedModelId);
  const approvedConnection = catalog.connections.find(
    ({ id }) => id === approvedModel?.connectionId,
  );

  return (
    <>
      <h3 tabIndex={-1}>観察仲間</h3>
      {failed ? (
        <p role="alert">観察仲間のプロフィールを読み込めませんでした。</p>
      ) : !draft ? (
        <p role="status">プロフィールを読み込んでいます…</p>
      ) : (
        <form
          className="companion-form"
          onSubmit={(event) => {
            event.preventDefault();
            if (!canSave) return;
            const notifySuccess = beginSuccess?.();
            setOperation("save");
            setMessage("");
            setSaveFailed(false);
            void service
              .saveProfile(draft)
              .then(
                (profile) => {
                  setSaved(profile);
                  setDraft(profile);
                  notifySuccess?.("プロフィールを保存しました。");
                  // Saving can change the selected model even when the
                  // registration list is unchanged. Re-read through the same
                  // loading/failure path so the old "pre-approved" state does not
                  // sit beside the new destination.
                  setApprovalLoaded(false);
                  setApprovalLoadFailed(false);
                  setApprovalRefresh((count) => count + 1);
                },
                (error) => {
                  setSaveFailed(true);
                  if (
                    error === "Conflict" ||
                    error === "ModelContractMissing"
                  ) {
                    setStaleRevision(true);
                    setMessage(
                      "保存済みの設定が変わりました。最新版を読み込んでください。下書きは保持されています。",
                    );
                  } else {
                    setMessage("プロフィールを保存できませんでした。");
                  }
                },
              )
              .finally(() => setOperation(undefined));
          }}
        >
          <label>
            名前
            <input
              required
              disabled={!!operation}
              value={draft.name}
              onChange={(event) =>
                setDraft({ ...draft, name: event.target.value })
              }
            />
          </label>
          <label>
            SOUL.txt
            <textarea
              required
              disabled={!!operation}
              rows={4}
              value={draft.soul}
              onChange={(event) =>
                setDraft({ ...draft, soul: event.target.value })
              }
            />
          </label>
          <label>
            MEMORY 容量（バイト）
            <input
              type="number"
              required
              disabled={!!operation}
              min={0}
              max={65536}
              value={Number.isNaN(draft.memoryBytes) ? "" : draft.memoryBytes}
              onChange={(event) =>
                setDraft({ ...draft, memoryBytes: event.target.valueAsNumber })
              }
            />
          </label>
          <label>
            観察仲間が使う登録済みモデル
            <select
              disabled={!!operation || needsReload}
              value={needsModelChoice ? "reselect" : modelId}
              aria-describedby={
                needsModelChoice
                  ? "companion-model-help companion-reselect"
                  : "companion-model-help"
              }
              onChange={(event) => {
                setDraft({
                  ...draft,
                  modelProfileId: event.target.value || null,
                });
                setNeedsModelChoice(false);
              }}
            >
              {needsModelChoice && (
                <option value="reselect" disabled>
                  選び直してください
                </option>
              )}
              <option value="">未選択</option>
              {modelId && !validModel && (
                <option value={modelId} disabled>
                  登録一覧にないモデル
                </option>
              )}
              {catalog.profiles.map((profile) => (
                <option key={profile.id} value={profile.id}>
                  {catalog.connections.find(
                    ({ id }) => id === profile.connectionId,
                  )?.name ?? profile.connectionId}
                  {" / "}
                  {profile.modelId}
                </option>
              ))}
            </select>
          </label>
          <p id="companion-model-help">
            保存したモデルはチャットと観察日誌で使います。送信時の確認は事前承認の状態に従います。
          </p>
          {modelId && !validModel && (
            <p role="status">
              選んだモデルは登録一覧にありません。モデルを選び直してください。
            </p>
          )}
          {savedModelRetired && !staleRevision && (
            <p role="status">
              保存したモデルの登録がなくなりました。最新版を読み込んでください。
            </p>
          )}
          {message && (saveFailed || !needsReload) && (
            <p role={saveFailed ? "alert" : "status"}>{message}</p>
          )}
          {needsReload && (
            <button type="button" disabled={!!operation} onClick={reload}>
              最新版を読み込む
            </button>
          )}
          {needsModelChoice && (
            <p id="companion-reselect" role="status">
              モデルまたは未選択を選び直してください。
            </p>
          )}
          <button disabled={!canSave}>プロフィールを保存</button>
        </form>
      )}
      <section className="settings-card" aria-label="観察仲間の事前承認">
        <h4>外部送信の事前承認</h4>
        <p>
          事前承認中は、チャットと観察日誌を送信ボタンで依頼できます。承認はすべての世界・場に適用されます。送信する対象は各依頼で選びます。
        </p>
        <ul>
          <li>
            送信するデータ: SOUL（観察仲間のプロフィール）、観察仲間の
            MEMORY、対象の世界・場の公開観察ログ（発話・テーマ・入退席・確定した沈黙・公開行動の描写）、確定日誌、チャットでは質問の本文・同じ対象の直近チャット・質問に一致した確定日誌。
          </li>
          <li>
            送信先: {approvedConnection?.name ?? "未選択"}
            {approvedConnection ? `（${approvedConnection.url}）` : ""}
          </li>
          <li>モデル: {approvedModel?.modelId ?? "未選択"}</li>
          <li>
            接続先で料金が発生する場合があります。トークンの使用量は、対象の世界ごとの観察仲間専用の予算から引かれます。世界観察の予算とは別に管理します。
          </li>
          <li>
            接続・モデル・プロフィールを変更すると予算やモデルの条件が変わるため、事前承認は失効し、もう一度確認が必要になります。
          </li>
        </ul>
        {approvalFailed && (
          <p className="error" role="alert">
            {approvalMessage}
          </p>
        )}
        {!approvalFailed && approvalMessage && <p>{approvalMessage}</p>}
        {!approvalLoaded ? (
          <p>事前承認を読み込んでいます…</p>
        ) : approvalLoadFailed ? (
          <>
            <p className="error">
              事前承認の状態を読み込めませんでした。状態が分からないため、事前承認済みとして送信しません。
            </p>
            <button type="button" onClick={reloadApproval}>
              事前承認を再読み込みする
            </button>
          </>
        ) : approval && approval.active ? (
          <p>
            事前承認済みです。モデル・プロフィール・接続を変更すると承認は失効します。実行中の処理は取り消せません。処理を止めるには観察仲間画面の「観察仲間の処理を中止」を使います。
          </p>
        ) : approval ? (
          <p>
            保存済みのモデル・プロフィール・接続が変わったため、事前承認は失効しました。承認し直すか、取り消してください。
          </p>
        ) : (
          <p>事前承認はありません。</p>
        )}
        {(approval || approvalLoadFailed) && (
          <button type="button" disabled={approvalBusy} onClick={revoke}>
            事前承認を取り消す
          </button>
        )}
        {saved && savedModelId && (
          <button
            type="button"
            disabled={approvalBusy || !approvalLoaded}
            onClick={approve}
          >
            上記の送信先で事前承認する
          </button>
        )}
      </section>
    </>
  );
}
