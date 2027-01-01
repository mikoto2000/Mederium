import { useCallback, useId, useState } from "react";
import { ActionDialog } from "./ActionDialog.js";
import samples from "./worldSetSamples.json" with { type: "json" };
import type { ResourceCommand } from "./ResourceManagement.js";
import { useFilePreview } from "./useFilePreview.js";
import type {
  WorldSetPreview,
  WorldSetMemoryReview,
  WorldSetReceipt,
  WorldSetScope,
  WorldSets,
} from "./resourceApplication.js";

function errorMessage(error: unknown) {
  switch (String(error)) {
    case "WorldSetResidentFile":
      return "住人ファイルです。設定の住人ファイルの取り込みを使ってください。";
    case "UnsupportedWorldSet":
      return "この種別・版のワールドセットは取り込めません。ワールドセット v1 または v2 を選んでください。";
    case "WorldSetTooLarge":
      return "128 MiB を超えるファイルは取り込めません。";
    case "WorldSetPreviewExpired":
    case "GateClosed":
      return "会話を停止して、ワールドセットの内容をもう一度確認してください。";
    case "Conflict":
      return "対象の構成、パッケージ、保存先のいずれかが競合しました。内容を確認し、別の保存先で再試行してください。";
    case "InvalidInput":
      return "ファイルの構成・参照・文字列・上限を確認してください。";
    case "MemoryCapacityExceeded":
      return "選んだ長期記憶本文が受入先の初期長期記憶の容量を超えています。";
    default:
      return "ファイル操作を完了できませんでした。元のファイルや既存の世界を確認してから再試行してください。";
  }
}

export function distinctName(
  items: readonly { name: string }[],
  index: number,
) {
  const name = items[index].name;
  const names = items.map((item) => item.name);
  if (names.indexOf(name) === names.lastIndexOf(name)) return name;

  let remaining = names
    .slice(0, index + 1)
    .filter((item) => item === name).length;
  // A real name can already end in a number that looks like a display suffix.
  const reserved = new Set(names);
  for (let number = 1; ; number++) {
    const label = `${name}（${number}）`;
    if (reserved.has(label)) continue;
    remaining -= 1;
    if (remaining === 0) return label;
  }
}

type ExportResidentIdentity = {
  number: number;
  name: string;
  place: string;
};

function ResidentIdentity({
  id,
  identity,
}: {
  id?: string;
  identity: ExportResidentIdentity;
}) {
  return (
    <dl id={id} className="world-set-resident-identity">
      <div>
        <dt>一覧番号</dt>
        <dd>{identity.number}</dd>
      </div>
      <div>
        <dt>名前</dt>
        <dd dir="auto">{identity.name}</dd>
      </div>
      <div>
        <dt>場</dt>
        <dd dir="auto">{identity.place}</dd>
      </div>
    </dl>
  );
}

function Contents({
  preview,
  importing,
  selection,
}: {
  preview: WorldSetPreview;
  importing?: boolean;
  selection?: {
    identities: ReadonlyMap<string, ExportResidentIdentity>;
    keys: ReadonlySet<string>;
    memoryKeys: ReadonlySet<string>;
    disabled: boolean;
    change: (key: string, included: boolean) => void;
    changeMemory: (key: string, included: boolean) => void;
  };
}) {
  const id = useId();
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
                {place.residents.map((resident, residentIndex) => {
                  const key = resident.selectionKey;
                  const identity = key && selection?.identities.get(key);
                  if (selection && key && identity) {
                    const detailsId = `${id}-${identity.number}`;
                    return (
                      <li key={key}>
                        <ResidentIdentity id={detailsId} identity={identity} />
                        <label className="checkbox-field">
                          <input
                            type="checkbox"
                            checked={selection.keys.has(key)}
                            disabled={selection.disabled}
                            onChange={(event) =>
                              selection.change(key, event.currentTarget.checked)
                            }
                            aria-label={`一覧番号 ${identity.number} の住人の定義を含める`}
                            aria-describedby={detailsId}
                          />
                          <span className="world-set-resident-option">
                            定義を含める
                          </span>
                        </label>
                        {selection.keys.has(key) && (
                          <label className="checkbox-field">
                            <input
                              type="checkbox"
                              checked={selection.memoryKeys.has(key)}
                              disabled={selection.disabled}
                              onChange={(event) =>
                                selection.changeMemory(
                                  key,
                                  event.currentTarget.checked,
                                )
                              }
                              aria-label={`一覧番号 ${identity.number} の長期記憶本文を含める`}
                              aria-describedby={detailsId}
                            />
                            <span className="world-set-resident-option">
                              長期記憶本文を含める
                            </span>
                          </label>
                        )}
                      </li>
                    );
                  }
                  return (
                    <li key={residentIndex}>
                      {distinctName(place.residents, residentIndex)}
                      {importing && (
                        <>
                          {" · "}
                          {resident.staminaAssessed
                            ? "持続力評価済み"
                            : "持続力未評価"}
                          {" · "}
                          {resident.memoryAssessed
                            ? "容量評価済み"
                            : "暫定容量"}
                          {" · モデル未設定"}
                          {resident.initialMemory &&
                            " · 本人専用の初期長期記憶あり"}
                        </>
                      )}
                    </li>
                  );
                })}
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

type DisplayedMemoryReview = Omit<WorldSetMemoryReview, "residents"> & {
  residents: {
    selectionKey: string;
    identity: ExportResidentIdentity;
    included: boolean;
  }[];
};

export function WorldSetExport({
  scope,
  service,
  busy,
  disabled,
  command,
  worldName,
}: Controls & { worldName?: string }) {
  const cancel = useCallback((id: string) => service.cancel(id), [service]);
  const { preview, update } = useFilePreview<WorldSetPreview>(cancel);
  const { preview: review, update: updateReview } =
    useFilePreview<DisplayedMemoryReview>(cancel);
  const locked = busy || disabled || !scope;
  const [selected, setSelected] = useState<Set<string>>(() => new Set());
  const [memory, setMemory] = useState<Set<string>>(() => new Set());
  const identities = new Map<string, ExportResidentIdentity>();
  preview?.places.forEach((place, index) => {
    const placeName = distinctName(preview.places, index);
    for (const { selectionKey, name } of place.residents) {
      if (!selectionKey) continue;
      identities.set(selectionKey, {
        number: identities.size + 1,
        name,
        place: placeName,
      });
    }
  });
  const residentKeys = [...identities.keys()];
  const savedNotice = "ワールドセットを保存しました。";
  function beginSelection() {
    if (!scope) return;
    updateReview(null);
    void command(
      async () => {
        const next = await service.previewExport(scope);
        setSelected(new Set());
        setMemory(new Set());
        update(next);
      },
      "",
      errorMessage,
      false,
    );
  }
  function publish(save: () => Promise<boolean>) {
    let saved = false;
    void command(
      async () => {
        try {
          saved = await save();
        } finally {
          update(null);
          updateReview(null);
        }
      },
      () => (saved ? savedNotice : ""),
      errorMessage,
      false,
    );
  }
  return (
    <ActionDialog
      title="ワールドセットを書き出す"
      busy={busy}
      disabled={disabled || !scope}
      onClosed={() => {
        update(null);
        updateReview(null);
      }}
      closeOnSuccess={savedNotice}
    >
      {worldName && <p>書き出す世界　{worldName}</p>}
      <p>
        世界と全ての場、選んだ住人の定義・初期配置・利用できる静的な評価を一つの
        ZIP に保存します。自由記述の WORLD・PLACE・SOUL
        に機密を書いている場合はファイルにも含まれます。共有する本文を確認してください。
      </p>
      <p>
        長期記憶本文は住人ごとに選べます。経験・観察履歴・消費・接続と認証の設定は含まれません。
      </p>
      {review ? (
        <>
          <p>{review.worldName} の長期記憶の共有範囲</p>
          {review.includesPrivateMemory && (
            <p>
              保存先は平文 ZIP
              です。選んだ現在の長期記憶本文には、過去の発話や内面が含まれることがあります。ファイルを渡した相手は本文を読めます。
            </p>
          )}
          <ul>
            {review.residents.map((resident) => (
              <li key={resident.selectionKey}>
                <ResidentIdentity identity={resident.identity} />
                {resident.included
                  ? "長期記憶本文を含む"
                  : "確定済み長期記憶本文なし"}
              </li>
            ))}
          </ul>
          <button type="button" disabled={locked} onClick={beginSelection}>
            構成を選び直す
          </button>
          <button
            type="button"
            disabled={locked}
            onClick={() => publish(() => service.saveReviewed(review.id))}
          >
            {review.includesPrivateMemory
              ? "平文 ZIP の共有を確認して保存先を選ぶ"
              : "保存先を選ぶ"}
          </button>
        </>
      ) : preview ? (
        <>
          {residentKeys.length > 0 && (
            <div aria-label="書き出す住人の選択">
              <p>書き出す住人を選んでください。現在 {selected.size} 人です。</p>
              <button
                type="button"
                disabled={locked || selected.size === residentKeys.length}
                onClick={() => setSelected(new Set(residentKeys))}
              >
                住人を全選択
              </button>
              <button
                type="button"
                disabled={locked || selected.size === 0}
                onClick={() => {
                  setSelected(new Set());
                  setMemory(new Set());
                }}
              >
                住人の選択を解除
              </button>
            </div>
          )}
          <Contents
            preview={preview}
            selection={{
              identities,
              keys: selected,
              memoryKeys: memory,
              disabled: locked,
              change: (key, included) => {
                setSelected((current) => {
                  const next = new Set(current);
                  if (included) next.add(key);
                  else next.delete(key);
                  return next;
                });
                if (!included) {
                  setMemory((current) => {
                    const next = new Set(current);
                    next.delete(key);
                    return next;
                  });
                }
              },
              changeMemory: (key, included) => {
                setMemory((current) => {
                  const next = new Set(current);
                  if (included) next.add(key);
                  else next.delete(key);
                  return next;
                });
              },
            }}
          />
          <button
            type="button"
            disabled={locked}
            onClick={() => {
              if (memory.size === 0) {
                publish(() => service.save(preview.id, [...selected]));
                return;
              }
              void command(
                async () => {
                  try {
                    const next = await service.reviewExport(
                      preview.id,
                      [...selected],
                      [...memory],
                    );
                    const residents = next.residents.flatMap((resident) => {
                      const { selectionKey, included } = resident;
                      const identity = identities.get(selectionKey);
                      return identity && memory.has(selectionKey)
                        ? [{ selectionKey, identity, included }]
                        : [];
                    });
                    const keys = new Set(
                      residents.map(({ selectionKey }) => selectionKey),
                    );
                    if (
                      next.residents.length !== memory.size ||
                      keys.size !== memory.size
                    ) {
                      await service.cancel(next.id);
                      throw "Conflict";
                    }
                    residents.sort(
                      (a, b) => a.identity.number - b.identity.number,
                    );
                    updateReview({ ...next, residents });
                  } finally {
                    update(null);
                  }
                },
                "",
                errorMessage,
                false,
              );
            }}
          >
            {memory.size > 0 ? "共有する長期記憶を確認" : "保存先を選ぶ"}
          </button>
        </>
      ) : (
        <button type="button" disabled={locked} onClick={beginSelection}>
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
  onResidentFile,
}: Controls & {
  openWorld: (receipt: WorldSetReceipt) => void;
  source?: "file" | "samples";
  fromPreparation?: boolean;
  onResidentFile?: () => void;
}) {
  const cancel = useCallback((id: string) => service.cancel(id), [service]);
  const { preview, update } = useFilePreview<WorldSetPreview>(cancel);
  const [result, setResult] = useState<WorldSetReceipt | null>(null);
  const [residentFile, setResidentFile] = useState(false);
  const addedNotice = "新しい世界を追加しました。";
  const choosingSample = source === "samples";
  const origin = choosingSample ? "このサンプル" : "このファイル";
  function select(sampleId?: string) {
    setResidentFile(false);
    void command(
      async () => update(await service.previewImport(scope, sampleId)),
      "",
      (error) => {
        setResidentFile(error === "WorldSetResidentFile");
        return errorMessage(error);
      },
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
        closeOnSuccess={!fromPreparation}
        onClosed={() => {
          update(null);
          setResidentFile(false);
        }}
      >
        <p>
          停止中の新しい世界として追加します。世界のトークン予算、接続先とモデルを設定し、必要な評価を確認して住人を招待してください。観察は手動で開始します。
        </p>
        {residentFile && onResidentFile && (
          <button type="button" disabled={busy} onClick={onResidentFile}>
            住人ファイルの取り込みへ
          </button>
        )}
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
                  disabled={busy || disabled}
                  onClick={() => select(sample.sampleId)}
                >
                  「{sample.name}」の内容を確認
                </button>
              </section>
            ))
          ) : (
            <button
              type="button"
              disabled={busy || disabled}
              onClick={() => select()}
            >
              ファイルを選ぶ
            </button>
          )
        ) : (
          <>
            <Contents preview={preview} importing />
            {preview.includesPrivateMemory && (
              <p>
                平文 ZIP
                に含まれる長期記憶本文を、表示した住人の本人専用の初期長期記憶として保存します。過去の発話や内面が本文に含まれることがあります。追加時は停止中で、観察・推論・課金は始まりません。
              </p>
            )}
            {choosingSample && (
              <button
                type="button"
                disabled={busy || disabled}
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
                disabled={busy || disabled}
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
                if (busy || disabled) return;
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
                  disabled={busy || disabled}
                />
              </label>
              <button type="submit" disabled={busy || disabled}>
                {preview.includesPrivateMemory
                  ? "長期記憶を含めて新しい世界として追加する"
                  : preview.existing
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
