import { useEffect, useState } from "react";

export function AgentAvatar({
  name,
  iconDataUrl,
}: {
  name: string;
  iconDataUrl?: string | null;
}) {
  const [failed, setFailed] = useState(false);
  useEffect(() => setFailed(false), [iconDataUrl]);
  const local =
    iconDataUrl?.startsWith("data:image/png;base64,") &&
    iconDataUrl.length <= 175000;
  return (
    <span className="resident-avatar" aria-hidden="true">
      {local && !failed ? (
        <img src={iconDataUrl!} alt="" onError={() => setFailed(true)} />
      ) : (
        Array.from(name)[0]
      )}
    </span>
  );
}

export async function importAvatar(file: File): Promise<string> {
  if (file.size > 5 * 1024 * 1024 || file.size === 0)
    throw new Error("PNG・JPEGの画像を5MB以内で選んでください。");
  const head = new Uint8Array(await file.slice(0, 8).arrayBuffer());
  const png = [137, 80, 78, 71, 13, 10, 26, 10].every((n, i) => head[i] === n);
  const jpeg = head[0] === 255 && head[1] === 216 && head[2] === 255;
  if (!png && !jpeg) throw new Error("PNG・JPEGの画像を選んでください。");
  const bitmap = await createImageBitmap(file);
  try {
    if (
      !bitmap.width ||
      !bitmap.height ||
      bitmap.width > 4096 ||
      bitmap.height > 4096
    )
      throw new Error("画像の縦・横は4,096ピクセル以内にしてください。");
    const canvas = document.createElement("canvas");
    canvas.width = canvas.height = 128;
    const context = canvas.getContext("2d");
    if (!context) throw new Error("画像を読み込めませんでした。");
    const edge = Math.min(bitmap.width, bitmap.height);
    context.drawImage(
      bitmap,
      (bitmap.width - edge) / 2,
      (bitmap.height - edge) / 2,
      edge,
      edge,
      0,
      0,
      128,
      128,
    );
    return canvas.toDataURL("image/png");
  } finally {
    bitmap.close();
  }
}

export function AvatarPicker({
  name,
  value,
  onChange,
  onBusy,
}: {
  name: string;
  value: string | null;
  onChange: (icon: string | null) => void;
  onBusy: (busy: boolean) => void;
}) {
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(false);
  return (
    <div className="avatar-picker">
      <AgentAvatar name={name || "住人"} iconDataUrl={value} />
      <label className="field">
        <span>住人のアイコン</span>
        <input
          type="file"
          accept="image/png,image/jpeg"
          disabled={loading}
          onChange={async (event) => {
            const file = event.currentTarget.files?.[0];
            event.currentTarget.value = "";
            if (!file) return;
            setLoading(true);
            onBusy(true);
            setError("");
            try {
              onChange(await importAvatar(file));
            } catch (error) {
              setError(
                error instanceof Error &&
                  /^(PNG・JPEG|画像の縦・横)/.test(error.message)
                  ? error.message
                  : "画像を読み込めませんでした。別のPNG・JPEGを選んでください。",
              );
            } finally {
              setLoading(false);
              onBusy(false);
            }
          }}
        />
      </label>
      <p>
        PNG・JPEG、5MB以内、縦・横4,096px以内。中央を正方形に切り取り、128pxのアイコンとしてこのアプリに保存します。
      </p>
      {loading && <p role="status">画像を読み込んでいます。</p>}
      {error && <p role="alert">{error}</p>}
      {value && (
        <button
          type="button"
          disabled={loading}
          onClick={() => {
            onChange(null);
            setError("");
          }}
        >
          アイコンを削除
        </button>
      )}
    </div>
  );
}
