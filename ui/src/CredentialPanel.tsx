import { ActionDialog } from "./ActionDialog.js";
import { useRef, useState } from "react";
import type { FormEvent } from "react";
import type {
  Connection,
  CredentialState,
  CredentialTarget,
} from "./application.js";

export async function storeCredentialInput(
  input: Pick<HTMLInputElement, "value">,
  save: (secret: string) => Promise<boolean>,
) {
  const secret = input.value;
  input.value = "";
  try {
    return await save(secret);
  } finally {
    input.value = "";
  }
}
const labels: Record<string, string> = {
  Empty: "未登録",
  Stored: "OS保管済み",
  RequiresRebind: "接続変更後の再登録が必要",
  Indeterminate: "処理結果の確認が必要",
};
export function CredentialPanel({
  connection,
  metadata,
  enabled,
  canConfigure,
  busy,
  onStore,
  onDelete,
}: {
  connection: Connection;
  metadata?: CredentialState;
  enabled: boolean;
  canConfigure: boolean;
  busy: boolean;
  onStore: (target: CredentialTarget, secret: string) => Promise<boolean>;
  onDelete: (target: CredentialTarget) => Promise<boolean>;
}) {
  const input = useRef<HTMLInputElement>(null);
  const [pending, setPending] = useState(false);
  const [confirmedRevision, setConfirmedRevision] = useState<number | null>(
    null,
  );
  const [error, setError] = useState("");
  const locked = busy || pending || !enabled || !canConfigure;
  const target: CredentialTarget = {
    connectionId: connection.id,
    connectionRevision: connection.revision,
    credentialRevision: metadata?.revision ?? 0,
  };
  const confirmed = confirmedRevision === target.credentialRevision;
  async function store(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const field = input.current;
    if (!field) return;
    if (locked || connection.authMode !== "bearer") {
      field.value = "";
      return;
    }
    setPending(true);
    setError("");
    try {
      await storeCredentialInput(field, (secret) => onStore(target, secret));
    } catch {
      setError(
        "キーを保管できませんでした。接続設定とOSの保管状態を確認してください。",
      );
    } finally {
      field.value = "";
      setPending(false);
    }
  }
  async function remove() {
    if (locked || !confirmed) return;
    if (input.current) input.current.value = "";
    setPending(true);
    setError("");
    try {
      if (await onDelete(target)) setConfirmedRevision(null);
    } catch {
      setError("キーを削除できませんでした。OSの保管状態を確認してください。");
    } finally {
      if (input.current) input.current.value = "";
      setPending(false);
    }
  }
  return (
    <ActionDialog
      title={`${connection.name}：APIキー`}
      buttonLabel="APIキーを登録・変更"
      busy={busy || pending}
      disabled={!enabled || !canConfigure}
      onClosed={() => {
        if (input.current) input.current.value = "";
        setConfirmedRevision(null);
      }}
    >
      <p>
        キーはOSの資格情報ストアに保管します。送信先は接続設定で確認してください。入力欄は送信時に空になります。
      </p>
      <p>状態：{labels[metadata?.state ?? "Empty"] ?? "要確認"}</p>
      {metadata?.cleanupPending && (
        <p className="notice">古いキーの後片付けが残っています。</p>
      )}
      {!enabled && (
        <p className="notice">この環境ではAPIキーを保管できません。</p>
      )}
      {!canConfigure && (
        <p className="hint">停止または一時停止してから編集してください。</p>
      )}
      {error && <p role="alert">{error}</p>}
      <form onSubmit={(event) => void store(event)}>
        <fieldset disabled={locked}>
          {connection.authMode !== "bearer" && (
            <p>認証なしの接続です。キーの登録は不要です。</p>
          )}
          <label className="field">
            <span>新しいAPIキー</span>
            <input
              ref={input}
              name="credentialSecret"
              type="password"
              autoComplete="new-password"
              spellCheck={false}
              maxLength={16384}
              required
              disabled={connection.authMode !== "bearer"}
            />
          </label>
          <button type="submit" disabled={connection.authMode !== "bearer"}>
            APIキーをOSに保管する
          </button>
        </fieldset>
      </form>
      <fieldset disabled={locked || !metadata || metadata.state === "Empty"}>
        <label className="checkbox-field">
          <input
            name="confirmDeleteCredential"
            type="checkbox"
            checked={confirmed}
            onChange={(event) =>
              setConfirmedRevision(
                event.currentTarget.checked ? target.credentialRevision : null,
              )
            }
          />
          この接続に保管したキーを削除する
        </label>
        <button
          type="button"
          disabled={!confirmed}
          onClick={() => void remove()}
        >
          APIキーを削除する
        </button>
      </fieldset>
    </ActionDialog>
  );
}
