import { useEffect, useState } from "react";
import type {
  CompanionProfile,
  CompanionService,
} from "./companionApplication.js";
import type { Catalog } from "./resourceApplication.js";

export function CompanionSettings({
  service,
  catalog,
  modelId,
  onModelChange,
}: {
  service: CompanionService;
  catalog: Catalog;
  modelId: string;
  onModelChange: (id: string) => void;
}) {
  const [draft, setDraft] = useState<CompanionProfile>();
  const [failed, setFailed] = useState(false);
  const [saving, setSaving] = useState(false);
  const [message, setMessage] = useState("");
  const [saveFailed, setSaveFailed] = useState(false);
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
      <div className="companion-form">
        <label>
          観察仲間が使う登録済みモデル
          <select
            value={validModel ? modelId : ""}
            aria-describedby="companion-model-help"
            onChange={(event) => onModelChange(event.target.value)}
          >
            <option value="">未選択</option>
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
          チャットと観察日誌で使います。アプリを開き直すと選択は解除されます。
        </p>
        {modelId && !validModel && (
          <p role="status">
            選んだモデルは登録一覧にありません。モデルを選び直してください。
          </p>
        )}
      </div>
      {failed ? (
        <p role="alert">観察仲間のプロフィールを読み込めませんでした。</p>
      ) : !draft ? (
        <p role="status">プロフィールを読み込んでいます…</p>
      ) : (
        <form
          className="companion-form"
          onSubmit={(event) => {
            event.preventDefault();
            if (saving) return;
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
          {message && <p role={saveFailed ? "alert" : "status"}>{message}</p>}
          <button disabled={saving}>プロフィールを保存</button>
        </form>
      )}
    </>
  );
}
