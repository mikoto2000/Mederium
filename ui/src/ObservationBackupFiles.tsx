import { useEffect, useRef, useState } from "react";
import { ActionDialog } from "./ActionDialog.js";
import type { ResourceCommand } from "./ResourceManagement.js";
import type {
  ObservationBackupPreview,
  ObservationBackupReceipt,
  ObservationBackups,
  WorldSetScope,
} from "./resourceApplication.js";

function errorMessage(error: unknown) {
  switch (String(error)) {
    case "ObservationBackupWorldSetFile":
      return "ワールドセットです。定義だけを取り込む場合は「ワールドセットを取り込む」を使ってください。";
    case "ObservationBackupResidentFile":
      return "住人ファイルです。「住人」画面のファイル取り込みを使ってください。";
    case "UnsupportedObservationBackup":
      return "この種別・版のバックアップは復元できません。観察状態バックアップ v1 を選んでください。";
    case "ObservationBackupTooLarge":
      return "96 MiB を超えるファイルは取り込めません。";
    case "ObservationBackupPreviewExpired":
    case "GateClosed":
      return "観察を停止して、バックアップの内容をもう一度確認してください。";
    case "ObservationBackupPreviewAlreadyStarted":
      return "このプレビューは処理を開始済みのため取り消せません。完了を待ってください。";
    case "Conflict":
      return "対象の構成、パッケージ、保存先のいずれかが競合しました。内容を確認し、別の保存先で再試行してください。";
    case "AccountingReviewRequired":
      return "未確定の利用量があります。既存の復旧画面で解消してから再試行してください。";
    case "InvalidInput":
      return "ファイルの構成・参照・文字列・上限を確認してください。";
    default:
      return "ファイル操作を完了できませんでした。元のファイルや既存の世界を確認してから再試行してください。";
  }
}

function usePreview(service: ObservationBackups) {
  const [preview, setPreview] = useState<ObservationBackupPreview | null>(null);
  const current = useRef<string | null>(null);
  const mounted = useRef(false);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
      if (current.current) void service.cancel(current.current).catch(() => {});
      current.current = null;
    };
  }, [service]);
  function update(value: ObservationBackupPreview | null) {
    if (current.current && current.current !== value?.id) {
      void service.cancel(current.current).catch(() => {});
    }
    if (!mounted.current) {
      if (value) void service.cancel(value.id).catch(() => {});
      return;
    }
    current.current = value?.id ?? null;
    setPreview(value);
  }
  return { preview, update };
}

function Contents({ preview }: { preview: ObservationBackupPreview }) {
  return (
    <>
      <p>
        観察状態 v{preview.version} · {preview.worldName} · 保存時点{" "}
        {preview.committedAt}
      </p>
      <ul>
        <li>場: {preview.placeNames.join("、")}</li>
        <li>住人: {preview.residentNames.join("、") || "なし"}</li>
        <li>参考の利用期間: {preview.periodCount} 件</li>
      </ul>
    </>
  );
}

type Controls = {
  scope: WorldSetScope | null;
  service: ObservationBackups;
  busy: boolean;
  disabled: boolean;
  command: ResourceCommand;
};

export function ObservationBackupExport({
  scope,
  service,
  busy,
  disabled,
  command,
}: Controls) {
  const { preview, update } = usePreview(service);
  const savedNotice = "観察状態を保存しました。";
  return (
    <ActionDialog
      title="観察状態をバックアップ"
      busy={busy}
      disabled={disabled || !scope}
      onClosed={() => update(null)}
      closeOnSuccess={savedNotice}
    >
      <p>
        確定した観察の記憶・経験・公開履歴・過去の確定消費を一つの ZIP
        に保存します。自由記述に機密を含めている場合、その本文もファイルに入ります。
      </p>
      <p>
        このバックアップファイルは暗号化されません。パスワードや鍵を付けないため、
        ファイルを読める人は誰でも保存した本文を読めます。アクセスを制限したローカルの
        フォルダへ保存し、共有・同期・クラウドのフォルダは避けてください。
      </p>
      <p>
        保存中にアプリが強制終了すると、保存先と同じフォルダに「.mederium-resident-」で始まり
        「.tmp」で終わる一時ファイルが、暗号化されない内容のまま残ることがあります。残っている場合は削除してください。
        同じフォルダへ次に保存したときに、1
        時間より古い一時ファイルは自動で削除されます。
      </p>
      <p>
        接続先や認証の設定、未確定の利用量は含まれません。保存しただけでは送信も課金も起きません。
      </p>
      {preview ? (
        <>
          <Contents preview={preview} />
          <button
            type="button"
            disabled={busy}
            onClick={() => {
              let saved = false;
              void command(
                async () => {
                  try {
                    saved = await service.save(preview.id);
                  } finally {
                    update(null);
                  }
                },
                () => (saved ? savedNotice : ""),
                errorMessage,
                false,
              );
            }}
          >
            保存先を選ぶ
          </button>
        </>
      ) : (
        <button
          type="button"
          disabled={busy || !scope}
          onClick={() => {
            if (!scope) return;
            void command(
              async () => update(await service.previewExport(scope)),
              "",
              errorMessage,
              false,
            );
          }}
        >
          書き出す構成を確認
        </button>
      )}
    </ActionDialog>
  );
}

export function ObservationBackupImport({
  scope,
  service,
  busy,
  disabled,
  command,
  openWorld,
}: Controls & {
  openWorld: (receipt: ObservationBackupReceipt) => void;
}) {
  const { preview, update } = usePreview(service);
  const [result, setResult] = useState<ObservationBackupReceipt | null>(null);
  const addedNotice = "新しい世界として復元しました。";
  return (
    <>
      <ActionDialog
        title="観察状態を復元する"
        busy={busy}
        disabled={disabled}
        onClosed={() => update(null)}
      >
        <p>
          バックアップから独立した新しい世界を作ります。復元しただけでは送信も課金も始まりません。新しい世界トークン予算、接続先、モデルを設定してから明示的に再開してください。
        </p>
        {!preview ? (
          <button
            type="button"
            disabled={busy}
            onClick={() => {
              void command(
                async () => update(await service.previewImport(scope)),
                "",
                errorMessage,
                false,
              );
            }}
          >
            ファイルを選ぶ
          </button>
        ) : (
          <>
            <Contents preview={preview} />
            {preview.sameName && (
              <p>
                同じ名前の世界があります。必要なら新しい世界に別の名前を付けてください。
              </p>
            )}
            {preview.existing && (
              <p>
                {preview.existing.deleted
                  ? "このバックアップから復元した世界は削除済みです。"
                  : `このバックアップは「${preview.existing.worldName}」として復元済みです。`}
              </p>
            )}
            {preview.existing && !preview.existing.deleted && (
              <button
                type="button"
                disabled={busy}
                onClick={() => {
                  const existing = preview.existing;
                  update(null);
                  if (existing) openWorld(existing);
                }}
              >
                復元済みの世界を開く
              </button>
            )}
            <form
              onSubmit={(event) => {
                event.preventDefault();
                const name = String(
                  new FormData(event.currentTarget).get("worldName") ?? "",
                ).trim();
                void command(
                  async () => {
                    try {
                      setResult(await service.accept(preview.id, name || null));
                    } catch (error) {
                      if (error !== "Storage") update(null);
                      throw error;
                    }
                  },
                  addedNotice,
                  errorMessage,
                  false,
                );
              }}
            >
              <label>
                新しい世界の名前
                <input
                  name="worldName"
                  maxLength={100}
                  placeholder={preview.worldName}
                  disabled={busy}
                />
              </label>
              <button type="submit" disabled={busy}>
                新しい世界として復元する
              </button>
            </form>
          </>
        )}
      </ActionDialog>
      {result && !result.deleted && (
        <button
          type="button"
          disabled={busy || disabled}
          onClick={() => openWorld(result)}
        >
          「{result.worldName}」を開く
        </button>
      )}
    </>
  );
}
