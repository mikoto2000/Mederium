import { useEffect, useState } from "react";
import type {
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
    </>
  );
}
