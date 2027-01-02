import { useCallback, useState } from "react";
import { ActionDialog } from "./ActionDialog.js";
import samples from "./worldSetSamples.json" with { type: "json" };
import type { ResourceCommand } from "./ResourceManagement.js";
import { useFilePreview } from "./useFilePreview.js";
import type {
  WorldSetItem,
  WorldSetPreview,
  WorldSetReceipt,
  WorldSetReview,
  WorldSetSelection,
  WorldSets,
} from "./resourceApplication.js";

function errorMessage(error: unknown) {
  switch (String(error)) {
    case "WorldSetResidentFile":
      return "住人ファイルです。設定の住人ファイルの取り込みを使ってください。";
    case "UnsupportedWorldSet":
      return "この種別・版のワールドセットは取り込めません。ワールドセット v3 を選んでください。";
    case "WorldSetTooLarge":
      return "128 MiB を超えるファイルは取り込めません。";
    case "WorldSetPreviewExpired":
    case "GateClosed":
      return "観察を停止して、ワールドセットの内容をもう一度確認してください。";
    case "Conflict":
      return "確認した構成やファイル、保存先が変わりました。内容を確認し直してください。";
    case "InvalidInput":
      return "ファイルの構成・参照・文字列・上限を確認してください。";
    case "MemoryCapacityExceeded":
      return "選んだ長期記憶が住人の記憶容量を超えています。";
    default:
      return "ファイル操作を完了できませんでした。内容を確認してから再試行してください。";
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
  const reserved = new Set(names);
  for (let number = 1; ; number++) {
    const label = `${name}（${number}）`;
    if (reserved.has(label)) continue;
    remaining -= 1;
    if (remaining === 0) return label;
  }
}

const kinds = { world: "世界", place: "場", resident: "住人" } as const;
const empty: WorldSetSelection = { definitions: [], memory: [] };

function labels(items: WorldSetItem[]) {
  return new Map(
    items.map((item, index) => [
      item.key,
      `一覧番号 ${index + 1}　${item.name}`,
    ]),
  );
}

function SelectionFields({
  items,
  selection,
  change,
  locked,
}: {
  items: WorldSetItem[];
  selection: WorldSetSelection;
  change: (value: WorldSetSelection) => void;
  locked: boolean;
}) {
  const [hint, setHint] = useState("");
  const names = labels(items);
  const selected = new Set(selection.definitions);
  function toggle(item: WorldSetItem, checked: boolean) {
    setHint("");
    if (checked) {
      selected.add(item.key);
      if (item.parent) selected.add(item.parent);
    } else {
      if (
        items.some(
          (candidate) =>
            candidate.parent === item.key && selected.has(candidate.key),
        )
      ) {
        setHint(
          `「${item.name}」を外すには、先にこの世界の場の選択を解除してください。`,
        );
        return;
      }
      selected.delete(item.key);
    }
    change({
      definitions: items
        .filter((row) => selected.has(row.key))
        .map((row) => row.key),
      memory: selection.memory.filter((key) => selected.has(key)),
    });
  }

  return (
    <>
      <p>場を選ぶと親世界も選ばれます。</p>
      <div className="inline-actions">
        <button
          type="button"
          disabled={locked || !items.length}
          onClick={() => {
            setHint("");
            change({ ...selection, definitions: items.map(({ key }) => key) });
          }}
        >
          定義を全選択
        </button>
        <button
          type="button"
          disabled={locked || !selected.size}
          onClick={() => {
            setHint("");
            change(empty);
          }}
        >
          全選択を解除
        </button>
      </div>
      <p aria-live="polite">
        {selected.size} 件の定義、{selection.memory.length} 人の記憶を選択
      </p>
      {hint && <p role="status">{hint}</p>}
      {(Object.keys(kinds) as WorldSetItem["kind"][]).map((kind) => {
        const rows = items.filter((item) => item.kind === kind);
        return (
          rows.length > 0 && (
            <fieldset key={kind} disabled={locked}>
              <legend>{kinds[kind]}</legend>
              {rows.map((item) => {
                const included = selected.has(item.key);
                return (
                  <div key={item.key}>
                    <label className="checkbox-field">
                      <input
                        type="checkbox"
                        checked={included}
                        onChange={(event) =>
                          toggle(item, event.currentTarget.checked)
                        }
                      />
                      <span className="world-set-item-label">
                        {names.get(item.key)}
                        {item.parent && ` ／ 親世界 ${names.get(item.parent)}`}
                      </span>
                    </label>
                    {included && item.hasMemory && (
                      <label className="checkbox-field">
                        <input
                          type="checkbox"
                          checked={selection.memory.includes(item.key)}
                          aria-label={`${names.get(item.key)}の記憶を含める`}
                          onChange={(event) =>
                            change({
                              ...selection,
                              memory: event.currentTarget.checked
                                ? [...selection.memory, item.key]
                                : selection.memory.filter(
                                    (key) => key !== item.key,
                                  ),
                            })
                          }
                        />
                        <span className="world-set-item-label">
                          記憶を含める
                        </span>
                      </label>
                    )}
                  </div>
                );
              })}
            </fieldset>
          )
        );
      })}
    </>
  );
}

type Controls = {
  service: WorldSets;
  busy: boolean;
  disabled: boolean;
  command: ResourceCommand;
};

type ImportOptions = {
  source?: "file" | "samples";
  fromPreparation?: boolean;
  openWorld: (worldId: string, placeId: string) => void;
  onResidentFile?: () => void;
};

export function WorldSetExport(props: Controls) {
  return <WorldSetWorkflow {...props} />;
}

export function WorldSetImport(props: Controls & ImportOptions) {
  return <WorldSetWorkflow {...props} importing />;
}

function WorldSetWorkflow({
  service,
  busy,
  disabled,
  command,
  importing = false,
  source = "file",
  fromPreparation = false,
  openWorld,
  onResidentFile,
}: Controls & Partial<ImportOptions> & { importing?: boolean }) {
  const cancel = useCallback((id: string) => service.cancel(id), [service]);
  const { preview, update } = useFilePreview<WorldSetPreview>(cancel);
  const [selection, setSelection] = useState(empty);
  const [review, setReview] = useState<WorldSetReview | null>(null);
  const [result, setResult] = useState<{
    receipt: WorldSetReceipt;
    numbers: ReadonlyMap<string, number>;
  } | null>(null);
  const [residentFile, setResidentFile] = useState(false);
  const sample = source === "samples";
  const title = sample
    ? "サンプルワールドを選ぶ"
    : importing
      ? "ワールドセットを取り込む"
      : "ワールドセットを書き出す";
  const done = importing
    ? "ワールドセットの受入結果を確認しました。"
    : "ワールドセットを保存しました。";
  const locked = busy || disabled;

  function clear() {
    update(null);
    setSelection(empty);
    setReview(null);
    setResidentFile(false);
  }

  function start(sampleId?: string) {
    clear();
    setResult(null);
    void command(
      async () => {
        const next = importing
          ? await service.previewImport(sampleId)
          : await service.previewExport();
        update(next);
        if (next?.sample) {
          setSelection({
            definitions: next.items.map(({ key }) => key),
            memory: [],
          });
        }
      },
      "",
      (error) => {
        setResidentFile(error === "WorldSetResidentFile");
        return errorMessage(error);
      },
      false,
    );
  }

  function reviewSelection(additionalCopy = false) {
    if (!preview || !selection.definitions.length) return;
    setReview(null);
    void command(
      async () => {
        setReview(
          importing
            ? await service.reviewImport(preview.id, selection, additionalCopy)
            : await service.reviewExport(preview.id, selection),
        );
      },
      "",
      errorMessage,
      false,
    );
  }

  function confirm() {
    if (!review || !preview) return;
    let notice = done;
    void command(
      async () => {
        try {
          if (importing) {
            const numbers = new Map(
              preview.items.map(({ key }, index) => [key, index + 1]),
            );
            const receipt = await service.accept(review.id);
            setResult({ receipt, numbers });
            clear();
          } else if (await service.saveReviewed(review.id)) {
            clear();
          } else {
            setReview(null);
            notice = "";
          }
        } catch (error) {
          if (error !== "Storage") clear();
          throw error;
        }
      },
      () => notice,
      errorMessage,
      false,
    );
  }

  const itemLabels = labels(preview?.items ?? []);
  const accepted = result && (
    <section aria-label="受入結果">
      <ul>
        {result.receipt.items.map((item) => {
          const worldId = item.worldId;
          const parent = result.receipt.items.find(
            (world) => world.kind === "world" && world.id === worldId,
          );
          const number = `一覧番号 ${result.numbers.get(item.key)}`;
          const parentLabel = parent
            ? `（親世界 一覧番号 ${result.numbers.get(parent.key)}　${parent.name ?? "削除済み"}）`
            : "";
          return (
            <li key={item.key}>
              {item.kind === "place" &&
              !item.deleted &&
              worldId &&
              openWorld ? (
                <button
                  type="button"
                  disabled={locked}
                  onClick={() => openWorld(worldId, item.id)}
                >
                  {number}　「{item.name}」を開く{parentLabel}
                </button>
              ) : (
                <>
                  {number}　{kinds[item.kind]}
                  {item.deleted ? "（削除済み）" : `「${item.name}」`}
                  {parentLabel}
                </>
              )}
            </li>
          );
        })}
      </ul>
      {result.receipt.items.some(
        (item) => item.kind === "resident" && !item.deleted,
      ) && (
        <p>
          新しく取り込んだ住人は、住人画面で世界への所属と場への配置を行い、観察の準備画面で招待します。
        </p>
      )}
    </section>
  );

  return (
    <>
      <ActionDialog
        title={title}
        disabled={disabled}
        busy={busy}
        closeOnSuccess={fromPreparation ? false : done}
        onOpened={!importing ? () => start() : undefined}
        onClosed={clear}
      >
        {residentFile && onResidentFile && (
          <button type="button" disabled={locked} onClick={onResidentFile}>
            住人ファイルの取り込みへ
          </button>
        )}
        {fromPreparation && result ? (
          accepted
        ) : review ? (
          <>
            <h3>選択内容の確認</h3>
            <ul>
              {review.items.map((item) => (
                <li key={item.key}>
                  {kinds[item.kind]}　{itemLabels.get(item.key)}
                  {item.parent && ` ／ 親世界 ${itemLabels.get(item.parent)}`}
                  {review.memoryKeys.includes(item.key) && "（本人記憶を含む）"}
                </li>
              ))}
            </ul>
            {review.memoryKeys.length > 0 && (
              <p>
                平文 ZIP
                には、選んだ本人の長期記憶と未整理経験が含まれます。本文や経験には過去の発話や内面が含まれることがあります。
              </p>
            )}
            {importing && (
              <p>
                世界は停止中で追加し、住人は世界未所属・場未配置・未参加で受け入れます。
              </p>
            )}
            {review.existing && (
              <p>
                {review.additionalCopy
                  ? "同じ選択を新しい ID で追加します。"
                  : "同じ選択の取り込み済みの結果を表示します。"}
              </p>
            )}
            <button
              type="button"
              disabled={locked}
              onClick={() => {
                void command(
                  async () => {
                    await service.cancel(review.id);
                    setReview(null);
                  },
                  "",
                  errorMessage,
                  false,
                );
              }}
            >
              選び直す
            </button>
            {review.existing && !review.additionalCopy && (
              <button
                type="button"
                disabled={locked}
                onClick={() => reviewSelection(true)}
              >
                追加コピーを確認
              </button>
            )}
            <button type="button" disabled={locked} onClick={confirm}>
              {importing
                ? review.additionalCopy
                  ? "追加コピーを確定"
                  : review.existing
                    ? "受入結果を表示"
                    : "取り込みを確定"
                : "ZIP に保存"}
            </button>
          </>
        ) : preview ? (
          <>
            <p>ワールドセット v{preview.version}</p>
            {preview.items.length === 0 && <p>選べる定義がありません。</p>}
            <SelectionFields
              items={preview.items}
              selection={selection}
              change={setSelection}
              locked={locked}
            />
            {sample && (
              <button type="button" disabled={locked} onClick={clear}>
                サンプル一覧へ戻る
              </button>
            )}
            <button
              type="button"
              disabled={locked || !selection.definitions.length}
              onClick={() => reviewSelection()}
            >
              選択内容を確認
            </button>
          </>
        ) : sample ? (
          samples.map((entry) => (
            <section key={entry.sampleId}>
              <h3>{entry.name}</h3>
              <p>{entry.summary}</p>
              <button
                type="button"
                disabled={locked}
                onClick={() => start(entry.sampleId)}
              >
                「{entry.name}」の内容を確認
              </button>
            </section>
          ))
        ) : importing ? (
          <button type="button" disabled={locked} onClick={() => start()}>
            ファイルを選ぶ
          </button>
        ) : (
          <button type="button" disabled={locked} onClick={() => start()}>
            定義一覧を読み込む
          </button>
        )}
      </ActionDialog>
      {!fromPreparation && accepted}
    </>
  );
}
