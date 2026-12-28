import { useId, useLayoutEffect, useRef, useState } from "react";
import type { FormEvent } from "react";
import type {
  ObservationHistoryDestination,
  ObservationPage,
  ObservationScope,
  ObservationSearchCriteria,
  ObservationSearchPage,
  ResourceApplicationService,
} from "./resourceApplication.js";

type HistoryService = Pick<
  ResourceApplicationService,
  "searchObservationHistory" | "observationContext"
>;

type Results = {
  criteria: ObservationSearchCriteria;
  cursors: string[];
  page: ObservationSearchPage;
};

export function ObservationHistorySearch({
  service,
  scope,
  placeName,
  showContext,
  followLatest,
  labelForKind,
}: {
  service: HistoryService;
  scope: ObservationScope;
  placeName: string;
  showContext: (
    destination: ObservationHistoryDestination,
    page: ObservationPage,
  ) => boolean;
  followLatest: () => void;
  labelForKind: (kind: string) => string;
}) {
  const dialogId = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  const keywordInput = useRef<HTMLInputElement>(null);
  const request = useRef(0);
  const optionsRequest = useRef(0);
  const [results, setResults] = useState<Results | null>(null);
  const [residents, setResidents] = useState<
    ObservationSearchPage["residents"]
  >([]);
  const [optionsStatus, setOptionsStatus] = useState<
    "loading" | "ready" | "error"
  >("loading");
  const [pending, setPending] = useState<"search" | "context" | null>(null);
  const [message, setMessage] = useState("");

  useLayoutEffect(
    () => () => {
      request.current++;
      optionsRequest.current++;
    },
    [],
  );

  async function loadResidents() {
    const id = ++optionsRequest.current;
    const current = () => optionsRequest.current === id && dialog.current?.open;
    setOptionsStatus("loading");
    try {
      const page = await service.searchObservationHistory(scope, null);
      if (current()) {
        setResidents(page.residents);
        setOptionsStatus("ready");
      }
    } catch {
      if (current()) setOptionsStatus("error");
    }
  }

  function open() {
    setResults(null);
    setResidents([]);
    setPending(null);
    setMessage("");
    dialog.current?.querySelector("form")?.reset();
    dialog.current?.showModal();
    keywordInput.current?.focus();
    void loadResidents();
  }

  function invalidate() {
    request.current++;
    optionsRequest.current++;
  }

  function close() {
    invalidate();
    dialog.current?.close();
  }

  async function loadPage(
    criteria: ObservationSearchCriteria,
    cursors: string[],
  ) {
    const id = ++request.current;
    const current = () => request.current === id && dialog.current?.open;
    setPending("search");
    setMessage("");
    try {
      const page = await service.searchObservationHistory(
        scope,
        criteria,
        cursors.at(-1),
      );
      if (current()) setResults({ criteria, cursors, page });
    } catch (error) {
      if (current())
        setMessage(
          error === "InvalidInput"
            ? "開始・終了ターンの範囲を確認してください。"
            : "履歴を検索できませんでした。もう一度お試しください。",
        );
    } finally {
      if (current()) setPending(null);
    }
  }

  function search(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const fields = new FormData(event.currentTarget);
    const value = (name: string) =>
      String(fields.get(name) ?? "").trim() || null;
    const criteria = {
      keyword: value("keyword"),
      agentId: value("agentId"),
      firstTurn: value("firstTurn"),
      lastTurn: value("lastTurn"),
    };
    if (Object.values(criteria).every((field) => field === null)) {
      followLatest();
      close();
      return;
    }
    setResults(null);
    void loadPage(criteria, []);
  }

  async function openRecord(sequenceKey: string) {
    const id = ++request.current;
    const current = () => request.current === id && dialog.current?.open;
    const destination = { ...scope, sequenceKey };
    setPending("context");
    setMessage("");
    try {
      const page = await service.observationContext(destination);
      if (!current()) return;
      if (showContext(destination, page)) close();
      else setMessage("この場の記録を表示できませんでした。");
    } catch {
      if (current())
        setMessage(
          "記録を開けませんでした。場所を確認し、もう一度お試しください。",
        );
    } finally {
      if (current()) setPending(null);
    }
  }

  const duplicateNames = new Map<string, number>();
  for (const { name } of residents)
    duplicateNames.set(name, (duplicateNames.get(name) ?? 0) + 1);

  const last = results?.page.events.at(-1);
  return (
    <>
      <button
        type="button"
        aria-haspopup="dialog"
        aria-controls={dialogId}
        onClick={open}
      >
        履歴を検索
      </button>
      <dialog
        id={dialogId}
        ref={dialog}
        aria-labelledby={`${dialogId}-title`}
        className="action-dialog observation-history-search"
        onCancel={(event) => {
          event.preventDefault();
          close();
        }}
      >
        <div className="dialog-heading">
          <h2 id={`${dialogId}-title`}>{placeName}の履歴を検索</h2>
          <button type="button" onClick={close}>
            閉じる
          </button>
        </div>
        <form onSubmit={search}>
          <label>
            キーワード
            <input name="keyword" ref={keywordInput} maxLength={256} />
          </label>
          <label>
            住人
            <select name="agentId" disabled={optionsStatus !== "ready"}>
              <option value="">すべての住人</option>
              {residents.map(({ id, name }) => (
                <option key={id} value={id}>
                  {duplicateNames.get(name)! > 1 ? `${name}（${id}）` : name}
                </option>
              ))}
            </select>
          </label>
          {optionsStatus === "error" && (
            <button type="button" onClick={() => void loadResidents()}>
              住人一覧を再取得
            </button>
          )}
          <div className="observation-search-turns">
            <label>
              開始ターン
              <input
                name="firstTurn"
                inputMode="numeric"
                pattern="[1-9][0-9]*"
                maxLength={19}
              />
            </label>
            <label>
              終了ターン
              <input
                name="lastTurn"
                inputMode="numeric"
                pattern="[1-9][0-9]*"
                maxLength={19}
              />
            </label>
          </div>
          <button type="submit">検索</button>
        </form>
        {message && <p role="alert">{message}</p>}
        <p role="status">
          {pending === "search"
            ? "検索中…"
            : pending === "context"
              ? "前後の記録を読み込み中…"
              : results?.page.events.length === 0
                ? "条件に合う記録はありません。"
                : results
                  ? `${results.page.events.length}件を表示`
                  : ""}
        </p>
        {results && results.page.events.length > 0 && (
          <>
            <ul className="observation-search-results" aria-label="検索結果">
              {results.page.events.map((event) => (
                <li key={event.sequenceKey}>
                  <small>
                    ターン {event.turnNumber} · {labelForKind(event.kind)}
                    {event.speaker && ` · ${event.speaker}`}
                  </small>
                  <p>{event.text}</p>
                  <button
                    type="button"
                    disabled={pending !== null}
                    onClick={() => void openRecord(event.sequenceKey)}
                  >
                    元の記録を開く
                  </button>
                </li>
              ))}
            </ul>
            <div className="observation-search-turns">
              {results.cursors.length > 0 && (
                <button
                  type="button"
                  disabled={pending !== null}
                  onClick={() =>
                    void loadPage(
                      results.criteria,
                      results.cursors.slice(0, -1),
                    )
                  }
                >
                  新しい結果へ
                </button>
              )}
              {results.page.hasOlder && last && (
                <button
                  type="button"
                  disabled={pending !== null}
                  onClick={() =>
                    void loadPage(results.criteria, [
                      ...results.cursors,
                      last.sequenceKey,
                    ])
                  }
                >
                  古い結果へ
                </button>
              )}
            </div>
          </>
        )}
      </dialog>
    </>
  );
}
