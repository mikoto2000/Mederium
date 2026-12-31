import { useEffect, useState } from "react";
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
  const [approval, setApproval] = useState<
    CompanionApproval | null | undefined
  >(undefined);
  const [approvalBusy, setApprovalBusy] = useState(false);
  const [approvalFailed, setApprovalFailed] = useState(false);
  const [approvalMessage, setApprovalMessage] = useState("");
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

  useEffect(() => {
    let active = true;
    void service.approval().then(
      (current) => {
        if (active) setApproval(current);
      },
      () => {
        if (active) setApproval(null);
      },
    );
    return () => {
      active = false;
    };
  }, [service]);

  function approve() {
    if (approvalBusy || !saved) return;
    setApprovalBusy(true);
    setApprovalFailed(false);
    setApprovalMessage("");
    void service
      .approveCompanion(saved.revision, saved.modelProfileId ?? "")
      .then(
        (next) => {
          setApproval(next);
          setApprovalMessage("事前承認を記録しました。");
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
    setApprovalBusy(true);
    setApprovalFailed(false);
    setApprovalMessage("");
    void service
      .revokeApproval()
      .then(
        () => {
          setApproval(null);
          setApprovalMessage("事前承認を取り消しました。");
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
            setOperation("save");
            setMessage("");
            setSaveFailed(false);
            void service
              .saveProfile(draft)
              .then(
                (profile) => {
                  setSaved(profile);
                  setDraft(profile);
                  setMessage("プロフィールを保存しました。");
                  void service.approval().then(
                    (current) => setApproval(current),
                    () => undefined,
                  );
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
            保存するとチャットと観察日誌で使います。送信する内容は依頼ごとに確認します。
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
          観察仲間のチャットと観察日誌は、登録済みの接続とモデルへ公開記録を送信します。次の範囲を事前に承認すると、承認済みのあいだは毎回の確認を表示せず、送信の操作だけで依頼します。
        </p>
        <ul>
          <li>
            送信するのは、選択した世界・場の公開観察ログと、観察仲間のプロフィール・メモリ・確定日誌です。
          </li>
          <li>
            接続先: {approvedConnection?.name ?? "未選択"}
            {approvedModel ? ` / ${approvedModel.modelId}` : ""}
          </li>
          <li>接続先で料金が発生する場合があります。</li>
        </ul>
        {approvalFailed && <p className="error">{approvalMessage}</p>}
        {!approvalFailed && approvalMessage && <p>{approvalMessage}</p>}
        {approval === undefined ? (
          <p>事前承認を読み込んでいます…</p>
        ) : approval && approval.active ? (
          <p>
            事前承認済みです。モデル・プロフィール・接続を変更すると承認は失効します。
          </p>
        ) : approval ? (
          <p>
            保存済みのモデル・プロフィール・接続が変わったため、事前承認は失効しました。
          </p>
        ) : (
          <p>事前承認はありません。</p>
        )}
        {approval && (
          <button type="button" disabled={approvalBusy} onClick={revoke}>
            事前承認を取り消す
          </button>
        )}
        {saved && savedModelId && (
          <button
            type="button"
            disabled={approvalBusy || !savedModelId}
            onClick={approve}
          >
            この範囲を事前承認する
          </button>
        )}
      </section>
    </>
  );
}
