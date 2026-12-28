import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import type {
  ObservationHistoryDestination,
  ObservationPage,
  ObservationScope,
  ObservationTurnRecord,
  ResourceApplicationService,
} from "./resourceApplication.js";
import { observationKindLabel } from "./observationTimeline.js";

export type BookmarkDialogTarget =
  "list" | { firstTurn: number; lastTurn: number };
export type BookmarkService = Pick<
  ResourceApplicationService,
  | "observationBookmarks"
  | "observationTurnRecords"
  | "setObservationBookmark"
  | "copyObservationText"
  | "observationContext"
>;

export function ObservationBookmarks({
  target,
  scope,
  scopeName,
  service,
  close,
  showContext,
}: {
  target: BookmarkDialogTarget;
  scope: ObservationScope;
  scopeName: string;
  service: BookmarkService;
  close: () => void;
  showContext: (
    destination: ObservationHistoryDestination,
    page: ObservationPage,
  ) => boolean;
}) {
  const id = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  const closeButton = useRef<HTMLButtonElement>(null);
  const copyText = useRef<HTMLTextAreaElement>(null);
  const list = target === "list";
  const [turn, setTurn] = useState(list ? 0 : target.firstTurn);
  const [records, setRecords] = useState<ObservationTurnRecord[]>([]);
  const [nextBefore, setNextBefore] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [loadFailed, setLoadFailed] = useState(false);
  const [retry, setRetry] = useState(0);
  const [working, setWorking] = useState(false);
  const [message, setMessage] = useState("");
  const [copyFallback, setCopyFallback] =
    useState<ObservationTurnRecord | null>(null);
  const { worldId, placeId } = scope;

  useLayoutEffect(() => {
    const element = dialog.current;
    element?.showModal();
    return () => element?.close();
  }, []);
  useLayoutEffect(() => {
    if (copyFallback) {
      copyText.current?.focus();
      copyText.current?.select();
    }
  }, [copyFallback]);

  useEffect(() => {
    let active = true;
    async function load() {
      try {
        const scope = { worldId, placeId };
        const page = list
          ? await service.observationBookmarks(scope, null)
          : {
              records: await service.observationTurnRecords(scope, turn),
              nextBeforeSequence: null,
            };
        if (!active) return;
        setRecords(page.records);
        setNextBefore(page.nextBeforeSequence);
      } catch {
        if (active) setLoadFailed(true);
      } finally {
        if (active) setLoading(false);
      }
    }
    void load();
    return () => {
      active = false;
    };
  }, [list, placeId, retry, service, turn, worldId]);

  function prepareLoad() {
    setLoading(true);
    setRecords([]);
    setNextBefore(null);
    setLoadFailed(false);
    setMessage("");
  }

  function dismiss() {
    dialog.current?.close();
    close();
  }

  async function loadMore() {
    if (nextBefore === null || working) return;
    setWorking(true);
    setMessage("");
    try {
      const page = await service.observationBookmarks(scope, nextBefore);
      setRecords((current) => [...current, ...page.records]);
      setNextBefore(page.nextBeforeSequence);
    } catch {
      setMessage("続きのしおりを読み込めませんでした。");
    } finally {
      setWorking(false);
    }
  }

  async function changeBookmark(record: ObservationTurnRecord) {
    setWorking(true);
    setCopyFallback(null);
    setMessage("");
    const saved = !record.saved;
    try {
      await service.setObservationBookmark(
        { ...scope, sequenceKey: record.sequenceKey },
        saved,
      );
      if (list) closeButton.current?.focus();
      setRecords((current) =>
        list
          ? current.filter(
              ({ sequenceKey }) => sequenceKey !== record.sequenceKey,
            )
          : current.map((entry) =>
              entry.sequenceKey === record.sequenceKey
                ? { ...entry, saved }
                : entry,
            ),
      );
      setMessage(saved ? "しおりに追加しました。" : "しおりを解除しました。");
    } catch {
      setMessage("しおりを更新できませんでした。");
    } finally {
      setWorking(false);
    }
  }

  async function copy(record: ObservationTurnRecord) {
    setWorking(true);
    setCopyFallback(null);
    setMessage("");
    try {
      await service.copyObservationText(record.text);
      setMessage("本文をコピーしました。");
    } catch {
      setCopyFallback(record);
      setMessage("本文を選択しました。コピー操作でコピーできます。");
    } finally {
      setWorking(false);
    }
  }

  async function openOrigin(sequenceKey: string) {
    const current = () => dialog.current?.open === true;
    const destination: ObservationHistoryDestination = {
      ...scope,
      sequenceKey,
    };
    setWorking(true);
    setCopyFallback(null);
    setMessage("");
    try {
      const page = await service.observationContext(destination);
      if (!current()) return;
      if (showContext(destination, page)) dismiss();
      else setMessage("この場の元の記録を表示できませんでした。");
    } catch {
      if (current()) setMessage("元の記録を開けませんでした。");
    } finally {
      if (current()) setWorking(false);
    }
  }

  const title = list ? "しおり" : "ターンの公開記録";
  return (
    <dialog
      ref={dialog}
      className="action-dialog observation-bookmark-dialog"
      aria-labelledby={id}
      onCancel={(event) => {
        event.preventDefault();
        dismiss();
      }}
    >
      <div className="dialog-heading">
        <h2 id={id}>{title}</h2>
        <button type="button" ref={closeButton} onClick={dismiss}>
          閉じる
        </button>
      </div>
      <p>{scopeName}</p>
      {target !== "list" && target.firstTurn !== target.lastTurn && (
        <label>
          ターンを選択
          <select
            disabled={working}
            value={turn}
            onChange={(event) => {
              prepareLoad();
              setTurn(Number(event.currentTarget.value));
            }}
          >
            {Array.from(
              { length: target.lastTurn - target.firstTurn + 1 },
              (_, index) => {
                const value = target.firstTurn + index;
                return <option key={value}>{value}</option>;
              },
            )}
          </select>
        </label>
      )}
      {loading && <p role="status">公開記録を読み込んでいます。</p>}
      {loadFailed && (
        <p role="alert">
          公開記録を読み込めませんでした。{" "}
          <button
            type="button"
            onClick={() => {
              prepareLoad();
              setRetry((current) => current + 1);
            }}
          >
            読み込み直す
          </button>
        </p>
      )}
      {!loading && !loadFailed && records.length === 0 && (
        <p>
          {list
            ? "この場のしおりはありません。"
            : "このターンの確定公開記録はありません。"}
        </p>
      )}
      <p role="status">{message}</p>
      <ul className="observation-bookmark-records">
        {records.map((record) => (
          <li key={record.sequenceKey}>
            <small>
              ターン {record.turnNumber} · {observationKindLabel(record.kind)}
            </small>
            {record.speaker && <div>{record.speaker}</div>}
            <p className="observation-bookmark-body">{record.text}</p>
            <div className="observation-bookmark-actions">
              <button
                type="button"
                disabled={working}
                onClick={() => void changeBookmark(record)}
              >
                {record.saved ? "しおりを解除" : "しおりに追加"}
              </button>
              {list && (
                <>
                  <button
                    type="button"
                    disabled={working}
                    onClick={() => void openOrigin(record.sequenceKey)}
                  >
                    元のターンへ
                  </button>
                  <button
                    type="button"
                    disabled={working}
                    onClick={() => void copy(record)}
                  >
                    本文をコピー
                  </button>
                </>
              )}
            </div>
            {copyFallback?.sequenceKey === record.sequenceKey && (
              <label>
                コピーする本文
                <textarea ref={copyText} readOnly value={copyFallback.text} />
              </label>
            )}
          </li>
        ))}
      </ul>
      {nextBefore !== null && (
        <button
          type="button"
          disabled={working}
          onClick={() => void loadMore()}
        >
          以前のしおりを表示
        </button>
      )}
    </dialog>
  );
}
