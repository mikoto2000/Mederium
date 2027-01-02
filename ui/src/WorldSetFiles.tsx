import { useCallback, useLayoutEffect, useRef, useState } from "react";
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

function errorMessage(error: unknown, importing: boolean) {
  switch (String(error)) {
    case "LegacyResidentZip":
      return "旧形式の住人 ZIP はこの版で取り込めません。元ファイルは保持されます。元のストアに住人がいる場合は、住人を選んでワールドセット v3 を直接書き出してください。ZIP しかない場合は、隔離した通常 Debug 版（a9efbf8）で読み込み、別名でワールドセット v3 を書き出してください。詳しい手順は README の「旧住人 ZIP の移行」を参照してください。";
    case "UnsupportedResidentFile":
      return "この版・種別の旧住人ファイルは取り込めません。旧合言葉形式と平文の記憶 v1 は、案内している旧版でも移行できません。元のストアに住人がいれば、ワールドセット v3 を直接書き出せます。";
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
      return importing
        ? "取り込みの操作を完了できませんでした。内容を確認してから再試行してください。"
        : "ファイル操作を完了できませんでした。内容を確認してから再試行してください。";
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
  importing,
}: {
  items: WorldSetItem[];
  selection: WorldSetSelection;
  change: (value: WorldSetSelection) => void;
  locked: boolean;
  importing: boolean;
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
      <p>
        {importing
          ? "場を選ぶと、その場がある世界も選ばれます。"
          : "場を選ぶと親世界も選ばれます。"}
      </p>
      <div className="inline-actions">
        <button
          type="button"
          disabled={locked || !items.length}
          onClick={() => {
            setHint("");
            change({ ...selection, definitions: items.map(({ key }) => key) });
          }}
        >
          {importing ? "取り込み対象を全選択" : "定義を全選択"}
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
        {selected.size} 件の{importing ? "取り込み対象" : "定義"}、
        {selection.memory.length} 人の記憶を選択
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
                        {item.parent &&
                          (importing
                            ? `（${names.get(item.parent)}）`
                            : ` ／ 親世界 ${names.get(item.parent)}`)}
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
  onImportClosed?: () => void;
};

type ImportResult = {
  receipt: WorldSetReceipt;
  numbers: ReadonlyMap<string, number>;
  previous: boolean;
};

const importKinds = Object.keys(kinds) as WorldSetItem["kind"][];

function ImportResults({ receipt, numbers, previous }: ImportResult) {
  const heading = useRef<HTMLHeadingElement>(null);
  useLayoutEffect(() => heading.current?.focus(), []);
  const availableKinds = new Set(
    receipt.items.filter(({ deleted }) => !deleted).map(({ kind }) => kind),
  );
  const worlds = new Map(
    receipt.items
      .filter(({ kind }) => kind === "world")
      .map((world) => [world.id, world]),
  );
  const counts = new Map<string, number>();
  const labelKey = ({ kind, name }: WorldSetReceipt["items"][number]) =>
    JSON.stringify([kind, name]);
  for (const item of receipt.items) {
    const key = labelKey(item);
    counts.set(key, (counts.get(key) ?? 0) + 1);
  }

  function label(item: WorldSetReceipt["items"][number]) {
    const name = item.deleted
      ? `削除済みの${kinds[item.kind]}`
      : `「${item.name}」`;
    const number = numbers.get(item.key);
    return number !== undefined && (counts.get(labelKey(item)) ?? 0) > 1
      ? `一覧番号 ${number}　${name}`
      : name;
  }

  return (
    <section aria-label="取り込み結果">
      <h3 ref={heading} tabIndex={-1}>
        取り込み結果
      </h3>
      <p>
        {previous
          ? "前回取り込んだ内容です。件数には削除済みの項目も含まれます。"
          : "今回取り込んだ内容です。"}
      </p>
      {importKinds.map((kind) => {
        const items = receipt.items.filter((item) => item.kind === kind);
        const deleted = items.filter((item) => item.deleted).length;
        return (
          <div key={kind}>
            <h4>
              {kinds[kind]} {items.length} 件
            </h4>
            {deleted > 0 && <p>うち削除済み {deleted} 件</p>}
            {items.length > 0 && (
              <ul>
                {items.map((item) => {
                  const world = item.worldId
                    ? worlds.get(item.worldId)
                    : undefined;
                  return (
                    <li key={item.key}>
                      {label(item)}
                      {world && `（${label(world)}）`}
                    </li>
                  );
                })}
              </ul>
            )}
          </div>
        );
      })}
      {availableKinds.has("place") ? (
        <p>
          箱庭で世界と場を確認できます。観察する場を選ぶときは、箱庭一覧で場を選んで「この場を観察する」を押してください。
        </p>
      ) : (
        availableKinds.has("world") && (
          <p>
            「箱庭」で取り込んだ世界を確認し、必要に応じて場を追加できます。
          </p>
        )
      )}
      {availableKinds.has("resident") && (
        <p>
          {previous
            ? "住人の現在の所属や配置は「住人」で確認できます。"
            : "住人は世界未所属・場未配置・未参加で取り込みました。「住人」で所属と配置を設定できます。"}
        </p>
      )}
    </section>
  );
}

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
  onImportClosed,
}: Controls & Partial<ImportOptions> & { importing?: boolean }) {
  const returnAfterImport = useRef<(() => void) | undefined>(undefined);
  const cancel = useCallback((id: string) => service.cancel(id), [service]);
  const { preview, update } = useFilePreview<WorldSetPreview>(cancel);
  const [selection, setSelection] = useState(empty);
  const [review, setReview] = useState<WorldSetReview | null>(null);
  const [result, setResult] = useState<ImportResult | null>(null);
  const [fileSelectionCancelled, setFileSelectionCancelled] = useState(false);
  const sample = source === "samples";
  const title = sample
    ? "サンプルワールドを選ぶ"
    : importing
      ? "ワールドセットを取り込む"
      : "ワールドセットを書き出す";
  const exportDone = "ワールドセットを保存しました。";
  const failure = (error: unknown) => errorMessage(error, importing);
  const locked = busy || disabled;

  function clear() {
    update(null);
    setSelection(empty);
    setReview(null);
    setFileSelectionCancelled(false);
  }

  function start(sampleId?: string, source?: Element) {
    clear();
    setResult(null);
    void command(
      async () => {
        const next = importing
          ? await service.previewImport(sampleId)
          : await service.previewExport();
        update(next);
        setFileSelectionCancelled(importing && !sample && next === null);
        if (next?.sample) {
          setSelection({
            definitions: next.items.map(({ key }) => key),
            memory: [],
          });
        }
      },
      "",
      failure,
      false,
      { source },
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
      failure,
      false,
    );
  }

  function confirm(source: Element) {
    if (!review || !preview) return;
    let notice = exportDone;
    void command(
      async () => {
        try {
          if (importing) {
            const numbers = new Map(
              preview.items.map(({ key }, index) => [key, index + 1]),
            );
            const receipt = await service.accept(review.id);
            const previous = receipt.operationId !== review.id;
            notice = previous
              ? "前回の取り込み結果を表示しました。"
              : "ワールドセットを取り込みました。";
            setResult({ receipt, numbers, previous });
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
      failure,
      false,
      { completion: "transfer-world-set", noticeInDialog: importing, source },
    );
  }

  const itemLabels = labels(preview?.items ?? []);
  const selectedKinds = importKinds.filter((kind) =>
    review?.items.some((item) => item.kind === kind),
  );
  const targets = selectedKinds.map((kind) => kinds[kind]).join("・");
  const viewingPrevious =
    importing && !!review?.existing && !review.additionalCopy;
  const closeLabel = result
    ? "取り込み結果を閉じる"
    : sample
      ? "サンプルワールドの選択を閉じる"
      : "ワールドセットの取り込みを閉じる";

  return (
    <ActionDialog
      title={title}
      cancelLabel={importing ? closeLabel : undefined}
      disabled={disabled}
      busy={busy}
      closeOnSuccess={importing ? false : "transfer-world-set"}
      onOpened={(dialog) => {
        if (importing) returnAfterImport.current = onImportClosed;
        else start(undefined, dialog);
      }}
      onClosed={() => {
        clear();
        setResult(null);
        const onReturn = returnAfterImport.current;
        returnAfterImport.current = undefined;
        onReturn?.();
      }}
    >
      {result ? (
        <ImportResults {...result} />
      ) : review ? (
        <>
          <h3>
            {importing
              ? review.additionalCopy
                ? "もう一組取り込む内容の確認"
                : "取り込み内容の確認"
              : "選択内容の確認"}
          </h3>
          <ul>
            {review.items.map((item) => (
              <li key={item.key}>
                {kinds[item.kind]}　{itemLabels.get(item.key)}
                {item.parent &&
                  (importing
                    ? `（${itemLabels.get(item.parent)}）`
                    : ` ／ 親世界 ${itemLabels.get(item.parent)}`)}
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
          {viewingPrevious ? (
            <>
              <p>この内容は以前に取り込み済みです。</p>
              <p>前回の取り込み結果を見るだけなら、{targets}は増えません。</p>
            </>
          ) : (
            importing && (
              <>
                {review.additionalCopy && (
                  <p>
                    「取り込みを確定」を押すと、選んだ{targets}
                    を別の一組として新しく取り込みます。
                  </p>
                )}
                {selectedKinds.includes("world") && (
                  <p>世界は停止中の状態で取り込みます。</p>
                )}
                {selectedKinds.includes("resident") && (
                  <p>
                    住人は世界未所属・場未配置・未参加の状態で取り込みます。
                  </p>
                )}
              </>
            )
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
                failure,
                false,
              );
            }}
          >
            選び直す
          </button>
          <button
            type="button"
            disabled={locked}
            onClick={(event) => confirm(event.currentTarget)}
            className={viewingPrevious ? "primary" : undefined}
          >
            {importing
              ? viewingPrevious
                ? "前回の取り込み結果を見る"
                : "取り込みを確定"
              : "ZIP に保存"}
          </button>
          {viewingPrevious && (
            <div>
              <p>
                もう一組取り込む場合は、次の画面で確認してから{targets}
                を新しく追加します。
              </p>
              <button
                type="button"
                disabled={locked}
                onClick={() => reviewSelection(true)}
              >
                もう一組取り込む
              </button>
            </div>
          )}
        </>
      ) : preview ? (
        <>
          <p>ワールドセット v{preview.version}</p>
          {preview.items.length === 0 && (
            <p>
              {importing
                ? "選べる取り込み対象がありません。"
                : "選べる定義がありません。"}
            </p>
          )}
          <SelectionFields
            items={preview.items}
            selection={selection}
            change={setSelection}
            locked={locked}
            importing={importing}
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
            {importing ? "取り込み内容を確認" : "選択内容を確認"}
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
        <>
          {fileSelectionCancelled && (
            <p role="status">ZIP ファイルの選択を取り消しました。</p>
          )}
          <button type="button" disabled={locked} onClick={() => start()}>
            取り込む ZIP ファイルを選ぶ
          </button>
        </>
      ) : (
        <button type="button" disabled={locked} onClick={() => start()}>
          定義一覧を読み込む
        </button>
      )}
    </ActionDialog>
  );
}
