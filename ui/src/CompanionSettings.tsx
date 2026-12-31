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
  const [failed, setFailed] = useState(false);
  const [saving, setSaving] = useState(false);
  const [message, setMessage] = useState("");
  const [saveFailed, setSaveFailed] = useState(false);
  const modelId = draft?.modelProfileId ?? "";
  const validModel = catalog.profiles.some((profile) => profile.id === modelId);

  useEffect(() => {
    let active = true;
    void service.profile().then(
      (profile) => {
        if (active) setDraft(profile);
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
            if (saving || (modelId && !validModel)) return;
            setSaving(true);
            setMessage("");
            setSaveFailed(false);
            void service
              .saveProfile(draft)
              .then(
                (saved) => {
                  setDraft(saved);
                  setMessage("プロフィールを保存しました。");
                },
                () => {
                  setSaveFailed(true);
                  setMessage("プロフィールを保存できませんでした。");
                },
              )
              .finally(() => setSaving(false));
          }}
        >
          <label>
            名前
            <input
              required
              disabled={saving}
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
              disabled={saving}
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
              disabled={saving}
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
              disabled={saving}
              value={modelId}
              aria-describedby="companion-model-help"
              onChange={(event) =>
                setDraft({
                  ...draft,
                  modelProfileId: event.target.value || null,
                })
              }
            >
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
          {message && <p role={saveFailed ? "alert" : "status"}>{message}</p>}
          <button disabled={saving || (!!modelId && !validModel)}>
            プロフィールを保存
          </button>
        </form>
      )}
    </>
  );
}
