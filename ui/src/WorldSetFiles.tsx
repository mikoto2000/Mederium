import { useEffect, useRef, useState } from "react";
import { ActionDialog } from "./ActionDialog.js";
import samples from "./worldSetSamples.json" with { type: "json" };
import type { ResourceCommand } from "./ResourceManagement.js";
import type {
  WorldSetPreview,
  WorldSetReceipt,
  WorldSetScope,
  WorldSets,
} from "./resourceApplication.js";

function errorMessage(error: unknown) {
  switch (String(error)) {
    case "WorldSetResidentFile":
      return "住人ファイルです。「住人」画面のファイル取り込みを使ってください。";
    case "UnsupportedWorldSet":
      return "この種別・版のワールドセットは取り込めません。ワールドセット v1 を選んでください。";
    case "WorldSetTooLarge":
      return "128 MiB を超えるファイルは取り込めません。";
    case "WorldSetPreviewExpired":
    case "GateClosed":
      return "会話を停止して、ワールドセットの内容をもう一度確認してください。";
    case "Conflict":
      return "対象の構成、パッケージ、保存先のいずれかが競合しました。内容を確認し、別の保存先で再試行してください。";
    case "InvalidInput":
      return "ファイルの構成・参照・文字列・上限を確認してください。";
    default:
      return "ファイル操作を完了できませんでした。元のファイルや既存の世界を確認してから再試行してください。";
  }
}

function usePreview(service: WorldSets) {
  const [preview, setPreview] = useState<WorldSetPreview | null>(null);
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
  function update(value: WorldSetPreview | null) {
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

export function distinctName(
  items: readonly { name: string }[],
  index: number,
) {
  const name = items[index].name;
  const duplicates = items.filter((item) => item.name === name);
  return duplicates.length > 1
    ? `${name}（${duplicates.indexOf(items[index]) + 1}）`
    : name;
}

function Contents({
  preview,
  importing,
}: {
  preview: WorldSetPreview;
  importing?: boolean;
}) {
  return (
    <>
      <p>
        ワールドセット v{preview.version} · {preview.name}
      </p>
      <ul>
        {preview.places.map((place, index) => (
          <li key={index}>
            <strong>{distinctName(preview.places, index)}</strong>
            {place.initial && "（初期表示場）"}
            {place.residents.length > 0 && (
              <ul>
                {place.residents.map((resident, residentIndex) => (
                  <li key={residentIndex}>
                    {distinctName(place.residents, residentIndex)}
                    {" · "}
                    {resident.staminaAssessed
                      ? "持続力評価済み"
                      : "持続力未評価"}
                    {" · "}
                    {resident.memoryAssessed ? "容量評価済み" : "暫定容量"}
                    {importing && " · モデル未設定"}
                  </li>
                ))}
              </ul>
            )}
          </li>
        ))}
      </ul>
    </>
  );
}

type Controls = {
  scope: WorldSetScope | null;
  service: WorldSets;
  busy: boolean;
  disabled: boolean;
  command: ResourceCommand;
};

export function WorldSetExport({
  scope,
  service,
  busy,
  disabled,
  command,
}: Controls) {
  const { preview, update } = usePreview(service);
  const savedNotice = "ワールドセットを保存しました。";
  return (
    <ActionDialog
      title="ワールドセットを書き出す"
      busy={busy}
      disabled={disabled || !scope}
      onClosed={() => update(null)}
      closeOnSuccess={savedNotice}
    >
      <p>
        世界・場・住人の定義、初期配置、利用できる静的な評価を一つの ZIP
        に保存します。自由記述の WORLD・PLACE・SOUL
        に機密を書いている場合はファイルにも含まれます。共有する本文を確認してください。
      </p>
      <p>記憶・経験・観察履歴・消費・接続と認証の設定は含まれません。</p>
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

export function WorldSetImport({
  scope,
  service,
  busy,
  disabled,
  command,
  openWorld,
  source = "file",
  fromPreparation = false,
}: Controls & {
  openWorld: (receipt: WorldSetReceipt) => void;
  source?: "file" | "samples";
  fromPreparation?: boolean;
}) {
  const { preview, update } = usePreview(service);
  const [result, setResult] = useState<WorldSetReceipt | null>(null);
  const addedNotice = "新しい世界を追加しました。";
  const choosingSample = source === "samples";
  const origin = choosingSample ? "このサンプル" : "このファイル";
  function select(sampleId?: string) {
    void command(
      async () => update(await service.previewImport(scope, sampleId)),
      "",
      errorMessage,
      false,
    );
  }
  const openAddedWorld = result && !result.deleted && (
    <button
      type="button"
      disabled={busy || disabled}
      onClick={() => openWorld(result)}
    >
      「{result.worldName}」を開く
    </button>
  );
  return (
    <>
      <ActionDialog
        title={
          choosingSample ? "サンプルワールドを選ぶ" : "ワールドセットを取り込む"
        }
        busy={busy}
        disabled={disabled}
        guideTarget={choosingSample ? "world-set-samples" : undefined}
        closeOnSuccess={!fromPreparation}
        onClosed={() => update(null)}
      >
        <p>
          初期構成を新しい世界として追加します。追加後は世界トークン予算、接続先とモデルを設定し、必要な評価を確認してから招待・開始してください。
        </p>
        {fromPreparation && result ? (
          openAddedWorld
        ) : !preview ? (
          choosingSample ? (
            samples.map((sample) => (
              <section key={sample.sampleId}>
                <h3>{sample.name}</h3>
                <p>{sample.summary}</p>
                <ul>
                  {sample.places.map((place) => (
                    <li key={place.placeKey}>
                      <strong>{place.name}</strong>
                      {sample.initialPlaceKey === place.placeKey &&
                        "（初期表示場）"}
                      <p>{place.description}</p>
                      <p>
                        住人{" "}
                        {place.residents
                          .map((resident) => resident.name)
                          .join("、")}
                      </p>
                    </li>
                  ))}
                </ul>
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => select(sample.sampleId)}
                >
                  「{sample.name}」の内容を確認
                </button>
              </section>
            ))
          ) : (
            <button type="button" disabled={busy} onClick={() => select()}>
              ファイルを選ぶ
            </button>
          )
        ) : (
          <>
            <Contents preview={preview} importing />
            {choosingSample && (
              <button
                type="button"
                disabled={busy}
                onClick={() => update(null)}
              >
                サンプル一覧へ戻る
              </button>
            )}
            {preview.sameName && (
              <p>
                同じ名前の世界があります。必要なら新しい世界に別の名前を付けてください。
              </p>
            )}
            {preview.existing && (
              <p>
                {preview.existing.deleted
                  ? `${origin}から取り込んだ世界は削除済みです。`
                  : `${origin}は「${preview.existing.worldName}」として取り込み済みです。`}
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
                取り込み済みの世界を開く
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
                      setResult(
                        await service.accept(
                          preview.id,
                          !!preview.existing,
                          name || null,
                        ),
                      );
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
                  placeholder={preview.name}
                  disabled={busy}
                />
              </label>
              <button type="submit" disabled={busy}>
                {preview.existing
                  ? "別の世界として追加する"
                  : "新しい世界として追加する"}
              </button>
            </form>
          </>
        )}
      </ActionDialog>
      {!fromPreparation && openAddedWorld}
    </>
  );
}
