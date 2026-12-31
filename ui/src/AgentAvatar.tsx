import { useEffectEvent, useLayoutEffect, useRef, useState } from "react";

export function AgentAvatar({
  name,
  iconDataUrl,
}: {
  name: string;
  iconDataUrl?: string | null;
}) {
  const [failedIcon, setFailedIcon] = useState<string>();
  const local =
    typeof iconDataUrl === "string" &&
    iconDataUrl.startsWith("data:image/png;base64,") &&
    iconDataUrl.length <= 175000;
  return (
    <span className="resident-avatar" aria-hidden="true">
      {local && iconDataUrl !== failedIcon ? (
        <img
          src={iconDataUrl}
          alt=""
          onError={() => setFailedIcon(iconDataUrl)}
        />
      ) : (
        Array.from(name)[0]
      )}
    </span>
  );
}

export async function importAvatar(file: File): Promise<string> {
  if (file.size > 5 * 1024 * 1024 || file.size === 0)
    throw new Error("PNG・JPEGの画像を5MB以内で選んでください。");
  const head = new Uint8Array(await file.arrayBuffer());
  const png = [137, 80, 78, 71, 13, 10, 26, 10].every((n, i) => head[i] === n);
  const jpeg = head[0] === 255 && head[1] === 216 && head[2] === 255;
  if (!png && !jpeg) throw new Error("PNG・JPEGの画像を選んでください。");
  const view = new DataView(head.buffer);
  let dimensions: [number, number] | undefined;
  if (png && head.length >= 24)
    dimensions = [view.getUint32(16), view.getUint32(20)];
  if (jpeg) {
    let position = 2;
    while (position + 3 < head.length) {
      if (head[position++] !== 255) break;
      while (head[position] === 255) position++;
      const marker = head[position++];
      if (marker === 217 || marker === 218) break;
      if (marker === 1 || (marker >= 208 && marker <= 215)) continue;
      if (position + 2 > head.length) break;
      const length = view.getUint16(position);
      if (length < 2 || position + length > head.length) break;
      if (
        [
          192, 193, 194, 195, 197, 198, 199, 201, 202, 203, 205, 206, 207,
        ].includes(marker) &&
        length >= 8
      ) {
        dimensions = [
          view.getUint16(position + 5),
          view.getUint16(position + 3),
        ];
        break;
      }
      position += length;
    }
  }
  if (!dimensions) throw new Error("PNG・JPEGの画像を読み込めませんでした。");
  if (dimensions.some((edge) => edge === 0 || edge > 4096))
    throw new Error("画像の縦・横は4,096ピクセル以内にしてください。");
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
  disabled,
  onChange,
  onBusy,
  onCancel,
}: {
  name: string;
  value: string | null;
  disabled: boolean;
  onChange: (icon: string | null) => void;
  onBusy: (busy: boolean) => void;
  onCancel: () => void;
}) {
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(false);
  const picker = useRef<HTMLDivElement>(null);
  const flight = useRef<symbol | null>(null);
  const cancel = useEffectEvent(() => {
    flight.current = null;
    setLoading(false);
    setError("");
    onBusy(false);
    onCancel();
  });

  useLayoutEffect(() => {
    // Invalidate the draft before the dialog can open again. The close
    // event itself is queued and can arrive after the next open.
    const dialog = picker.current?.closest("dialog");
    const beforeToggle = (event: ToggleEvent) => {
      if (event.newState === "closed") cancel();
    };
    dialog?.addEventListener("beforetoggle", beforeToggle);
    return () => {
      dialog?.removeEventListener("beforetoggle", beforeToggle);
      flight.current = null;
    };
  }, []);

  async function load(file: File) {
    const dialog = picker.current?.closest("dialog");
    const isOpen = () => dialog?.open ?? true;
    if (disabled || flight.current || !isOpen()) return;
    const operation = Symbol();
    flight.current = operation;
    setLoading(true);
    onBusy(true);
    setError("");
    try {
      const icon = await importAvatar(file);
      if (flight.current === operation && isOpen()) onChange(icon);
    } catch (error) {
      if (flight.current === operation && isOpen()) {
        setError(
          error instanceof Error &&
            /^(PNG・JPEG|画像の縦・横)/.test(error.message)
            ? error.message
            : "画像を読み込めませんでした。別のPNG・JPEGを選んでください。",
        );
      }
    } finally {
      if (flight.current === operation) {
        flight.current = null;
        setLoading(false);
        onBusy(false);
      }
    }
  }

  return (
    <div className="avatar-picker" ref={picker}>
      <AgentAvatar name={name || "住人"} iconDataUrl={value} />
      <label className="field">
        <span>住人のアイコン</span>
        <input
          type="file"
          accept="image/png,image/jpeg"
          disabled={disabled || loading}
          onChange={(event) => {
            const file = event.currentTarget.files?.[0];
            event.currentTarget.value = "";
            if (file) void load(file);
          }}
        />
      </label>
      <div
        className="avatar-paste"
        tabIndex={disabled ? -1 : 0}
        aria-disabled={disabled || loading}
        onPaste={(event) => {
          event.preventDefault();
          if (disabled || flight.current) return;
          const file = Array.from(event.clipboardData.files).find(
            ({ type }) => type === "image/png" || type === "image/jpeg",
          );
          if (file) void load(file);
          else
            setError(
              "貼り付けられる画像がありません。PNG・JPEGの画像をコピーしてください。",
            );
        }}
      >
        ここを選んで Ctrl+V で画像を貼り付け
      </div>
      <p>
        PNG・JPEG、5MB以内、縦・横4,096px以内。中央を正方形に切り取り、128pxのアイコンとしてこのアプリに保存します。
      </p>
      {loading && <p role="status">画像を読み込んでいます。</p>}
      {error && <p role="alert">{error}</p>}
      {value && (
        <button
          type="button"
          disabled={disabled || loading}
          onClick={() => {
            if (flight.current) return;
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
