import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { distinctName } from "./WorldSetFiles.js";
import type {
  CompanionEntry,
  CompanionDiaryMatch,
  CompanionSourceContext,
  CompanionHistory,
  CompanionProfile,
  CompanionRequest,
  CompanionResults,
  CompanionReview,
  CompanionService,
  CompanionSource,
  CompanionTarget,
  CompanionWorld,
} from "./companionApplication.js";
type Panel = "chat" | "diary";
type TreeState = {
  status: "loading" | "ready" | "error";
  worlds: CompanionWorld[];
};

const loadingTree: TreeState = { status: "loading", worlds: [] };

const labels = {
  Observed: "観測",
  Planned: "表明された予定",
  Inferred: "推測・感想",
  Missing: "欠測・判断不能",
};

function companionError(error: unknown): {
  message: string;
  section?: "usage" | "connections";
} {
  switch (error) {
    case "WorldBudgetUnconfigured":
    case "BudgetInsufficient":
      return {
        message: "「利用量」でこの世界の観察仲間の予算を確認してください。",
        section: "usage",
      };
    case "AccountingReviewRequired":
    case "StaleBudgetSnapshot":
      return {
        message: "観察仲間の利用実績や予算期間を「利用量」で確認してください。",
        section: "usage",
      };
    case "SendingDisabled":
    case "RouteApprovalRequired":
    case "CredentialUnavailable":
    case "ModelContractMissing":
    case "ModelContractChanged":
    case "ModelVerificationRequired":
      return {
        message:
          "「設定」で、外部送信と登録済みの接続・モデルの確認を済ませてください。",
        section: "connections",
      };
    case "ConnectionResponseCheckRequired":
      return {
        message:
          "選んだ接続は応答確認が必要です。「接続とモデル」で確認してください。",
        section: "connections",
      };
    case "ModelContextExceeded":
    case "RequestBodyTooLarge":
      return {
        message:
          "今回の資料が入力枠に収まりません。範囲を絞るか、文脈容量を確認してください。",
      };
    case "Conflict":
    case "GateClosed":
    case "AlreadySent":
      return {
        message:
          "処理枠が使用中か、確認した条件が変わりました。利用実績を確認してから、必要な場合は送信内容を確認し直してください。",
      };
    case "InvalidInput":
      return {
        message:
          "入力と対象範囲を確認してください。日誌には確定した公開記録が必要です。",
      };
    default:
      return {
        message:
          "処理を完了できませんでした。保存済みの記録と利用実績を確認してください。",
      };
  }
}

function TargetTree({
  tree,
  target,
  choose,
}: {
  tree: TreeState;
  target: CompanionTarget | null;
  choose: (target: CompanionTarget) => void;
}) {
  const { status, worlds } = tree;

  function item(
    world: CompanionWorld,
    place: CompanionWorld["places"][number] | null,
    name: string,
  ) {
    const node = place ?? world;
    const current =
      world.id === target?.worldId && (place?.id ?? null) === target.placeId;
    return (
      <button
        type="button"
        aria-pressed={current}
        aria-label={name + "、未確認 " + node.unread + " ターン"}
        onClick={() =>
          choose({ worldId: world.id, placeId: place?.id ?? null })
        }
      >
        <span>{name}</span>
        {node.unread > 0 && (
          <span className="companion-mark" aria-hidden="true">
            ◆ {node.unread}
          </span>
        )}
      </button>
    );
  }
  return (
    <nav aria-label="観察仲間の世界と場">
      {status === "loading" && <p role="status">世界と場を読み込んでいます…</p>}
      {status === "ready" && worlds.length === 0 && (
        <p role="status">
          まだ世界がありません。箱庭画面で世界を登録できます。
        </p>
      )}
      {status === "error" && (
        <p className="error" role="alert">
          世界と場を読み込めませんでした。
        </p>
      )}
      {worlds.length > 0 && (
        <ul className="companion-tree">
          {worlds.map((world, index) => (
            <li key={world.id}>
              {item(world, null, distinctName(worlds, index))}
              {world.places.length > 0 && (
                <ul>
                  {world.places.map((place, placeIndex) => (
                    <li key={place.id}>
                      {item(
                        world,
                        place,
                        distinctName(world.places, placeIndex),
                      )}
                    </li>
                  ))}
                </ul>
              )}
            </li>
          ))}
        </ul>
      )}
    </nav>
  );
}

export function ObservationCompanion({
  service,
  modelId,
  canSend,
  visible,
  onSettings,
  onConnectionSettings,
  onUsage,
  revision,
  onExecutionFinished,
}: {
  service: CompanionService;
  modelId: string;
  canSend: boolean;
  visible: boolean;
  onSettings: () => void;
  onConnectionSettings: () => void;
  onUsage: (worldId: string) => void;
  revision: number;
  onExecutionFinished: () => void;
}) {
  const [tree, setTree] = useState(loadingTree);
  const [profile, setProfile] = useState<CompanionProfile | null>(null);
  const [profileReadFailed, setProfileReadFailed] = useState(false);
  const [target, setTarget] = useState<CompanionTarget | null>(null);
  const [panel, setPanel] = useState<Panel>("chat");
  const [failure, setFailure] = useState<
    (ReturnType<typeof companionError> & { worldId: string }) | null
  >(null);
  const [review, setReview] = useState<CompanionReview | null>(null);
  const reviewHeading = useRef<HTMLHeadingElement>(null);
  const [working, setWorking] = useState(false);
  const [running, setRunning] = useState(false);

  useLayoutEffect(() => {
    if (visible && review) reviewHeading.current?.focus();
  }, [review, visible]);

  useEffect(() => {
    if (!visible) return;
    let active = true;
    void service.profile().then(
      (profile) => {
        if (active) {
          setProfile(profile);
          setProfileReadFailed(false);
        }
      },
      () => {
        if (active) setProfileReadFailed(true);
      },
    );
    return () => {
      active = false;
    };
  }, [service, visible]);

  useEffect(() => {
    if (!visible) {
      setTree((current) => (current.worlds.length ? current : loadingTree));
      return;
    }
    let active = true;
    let pending = false;
    const load = async () => {
      if (pending) return;
      pending = true;
      try {
        const next = await service.tree();
        if (active) {
          setTree({ status: "ready", worlds: next });
          setTarget((current) => {
            if (current && next.some((w) => w.id === current.worldId))
              return current;
            return next[0] ? { worldId: next[0].id, placeId: null } : null;
          });
        }
      } catch {
        if (active)
          setTree((current) =>
            current.status === "error"
              ? current
              : { ...current, status: "error" },
          );
      } finally {
        pending = false;
      }
    };
    void load();
    const timer = window.setInterval(() => void load(), 3_000);
    return () => {
      active = false;
      window.clearInterval(timer);
    };
  }, [service, revision, visible]);

  const { worlds } = tree;
  const world = worlds.find((node) => node.id === target?.worldId);
  const place = world?.places.find((node) => node.id === target?.placeId);
  const scopeLabel = (item: CompanionTarget) => {
    const owner = worlds.find((node) => node.id === item.worldId);
    return [
      owner ? distinctName(worlds, worlds.indexOf(owner)) : item.worldId,
      item.placeId
        ? (owner?.places.find((node) => node.id === item.placeId)?.name ??
          item.placeId)
        : "世界全体",
    ].join(" / ");
  };

  const startReview = async (next: CompanionRequest) => {
    if (!target || working || review || !modelId || !canSend) return;
    setWorking(true);
    setFailure(null);
    try {
      setReview(await service.review(target, next, modelId));
    } catch (error) {
      setFailure({ ...companionError(error), worldId: target.worldId });
    } finally {
      setWorking(false);
    }
  };

  const approve = async () => {
    if (!review || running) return;
    setRunning(true);
    setFailure(null);
    try {
      await service.approve(review.id);
    } catch (error) {
      setFailure({ ...companionError(error), worldId: review.target.worldId });
    } finally {
      setRunning(false);
      setReview(null);
      onExecutionFinished();
    }
  };

  return (
    <section className="companion" aria-label="観察仲間">
      <TargetTree tree={tree} target={target} choose={setTarget} />
      <div className="companion-pane">
        <header className="companion-heading">
          <div>
            <h2>{profile?.name ?? "観察仲間"}</h2>
            {target && (
              <p aria-label="観察仲間の現在の対象">{scopeLabel(target)}</p>
            )}
          </div>
          <button type="button" onClick={onSettings}>
            観察仲間の設定
          </button>
        </header>
        {profileReadFailed && (
          <p className="error" role="alert">
            観察仲間の設定を読み込めませんでした。
          </p>
        )}
        {failure && (
          <>
            <p className="error" role="alert">
              {failure.message}
            </p>
            {failure.section === "usage" && (
              <button type="button" onClick={() => onUsage(failure.worldId)}>
                観察仲間の利用量
              </button>
            )}
            {failure.section === "connections" && (
              <button type="button" onClick={onConnectionSettings}>
                接続とモデルの設定へ
              </button>
            )}
          </>
        )}
        <nav className="companion-tabs" aria-label="観察仲間の表示">
          {(["chat", "diary"] as const).map((id, index) => (
            <button
              type="button"
              key={id}
              aria-pressed={panel === id}
              onClick={() => setPanel(id)}
            >
              {["チャット", "観察日誌"][index]}
            </button>
          ))}
        </nav>
        {review && (
          <section
            className="settings-card companion-review"
            aria-label="観察仲間の送信確認"
          >
            <h3 tabIndex={-1} ref={reviewHeading}>
              {running ? "観察仲間が処理中" : "送信内容を確認"}
            </h3>
            <p>
              {scopeLabel(review.target)} ·{" "}
              {review.purpose === "Chat" ? "チャット" : "観察日誌"}
            </p>
            <p>
              {review.connectionName}（{review.destination}） · {review.model}
            </p>
            <p>
              最大1回 · 使用上限 {review.maximumTokens.toLocaleString()}{" "}
              トークン · 最大出力 {review.outputLimit.toLocaleString()}
            </p>
            <p>
              接続先で料金が発生する場合があります。同じ接続を使う観察と送信枠を共有します。
            </p>
            <p>送信する資料 {review.inputKinds.join("、")}</p>
            <p>
              公開記録 {review.events.length} 件 · 欠測 {review.missingTurns}{" "}
              ターン · 次回以降 {review.remainingTurns} ターン
            </p>
            {review.searchKeyword && review.searchMatches === 0 && (
              <p>
                検索語「{review.searchKeyword}
                」に該当する公開記録・日誌はありません。
              </p>
            )}
            {review.searchLimited && <p>検索または入力が上限に達しました。</p>}
            {review.events.length > 0 && (
              <details>
                <summary>送信する公開記録の範囲</summary>
                <ul>
                  {review.events.map((source) => (
                    <li key={source.eventId}>
                      {scopeLabel(source)} · ターン {source.position}
                    </li>
                  ))}
                </ul>
              </details>
            )}
            {!running && (
              <button type="button" onClick={() => void approve()}>
                承認して送信
              </button>
            )}
            <button
              type="button"
              onClick={() =>
                void service
                  .cancel(review.id)
                  .then(() => {
                    if (!running) setReview(null);
                  })
                  .catch((error) => {
                    setFailure({
                      ...companionError(error),
                      worldId: review.target.worldId,
                    });
                  })
              }
            >
              {running ? "観察仲間の処理を中止" : "送信確認を取り消す"}
            </button>
          </section>
        )}
        {target && world && (place ?? world).publicTurns === 0 && (
          <p>この対象には確定した公開記録がありません。</p>
        )}
        {target && !canSend && (
          <p>外部送信を有効にすると、承認した質問や日誌を生成できます。</p>
        )}
        {target && canSend && !modelId && (
          <p>観察仲間の設定で使用するモデルを選んでください。</p>
        )}
        {worlds.length === 0 ? null : target &&
          world &&
          (!target.placeId || place) ? (
          <CompanionConversation
            key={JSON.stringify(target)}
            service={service}
            target={target}
            world={world}
            panel={panel}
            setPanel={setPanel}
            revision={revision}
            startReview={startReview}
            disabled={!!review || working || !modelId || !canSend}
          />
        ) : (
          <p>観察できる世界・場を選んでください。</p>
        )}
      </div>
    </section>
  );
}

function CompanionConversation({
  service,
  target,
  world,
  panel,
  setPanel,
  revision,
  startReview,
  disabled,
}: {
  service: CompanionService;
  target: CompanionTarget;
  world: CompanionWorld;
  panel: "chat" | "diary";
  setPanel: (panel: Panel) => void;
  revision: number;
  startReview: (request: CompanionRequest) => Promise<void>;
  disabled: boolean;
}) {
  const [history, setHistory] = useState<{
    panel: Panel;
    entries: CompanionHistory[];
  } | null>(null);
  const [loadingOlder, setLoadingOlder] = useState(false);
  const [canPage, setCanPage] = useState(false);
  const [question, setQuestion] = useState("");
  const [keyword, setKeyword] = useState("");
  const [ranges, setRanges] = useState({
    chat: { from: "", through: "" },
    diary: { from: "", through: "" },
  });
  const [linkedSource, setLinkedSource] = useState<CompanionSource | null>(
    null,
  );
  const [context, setContext] = useState<{
    source: CompanionSourceContext | null;
  } | null>(null);
  const [results, setResults] = useState<CompanionResults | null>(null);
  const [error, setError] = useState("");
  const requestSequence = useRef(0);
  const sourceSequence = useRef(0);
  const diary = panel === "diary";
  const { from, through } = ranges[panel];
  const rows = history?.panel === panel ? history.entries : null;

  useEffect(() => {
    const issued = ++requestSequence.current;
    void service.history(target, diary, null).then(
      (entries) => {
        if (issued === requestSequence.current) {
          setHistory({ panel, entries });
          setCanPage(entries.length === 30);
        }
      },
      () => {
        if (issued === requestSequence.current)
          setError("保存済みの履歴を取得できませんでした。");
      },
    );
    return () => {
      requestSequence.current += 1;
    };
  }, [service, target, panel, diary, revision]);

  const searchArgs = {
    keyword,
    from: from ? Number(from) : null,
    through: through ? Number(through) : null,
  };
  const openSource = async (source: CompanionSource) => {
    const issued = ++sourceSequence.current;
    try {
      const result = await service.source(target, source);
      if (issued === sourceSequence.current) setContext({ source: result });
    } catch {
      if (issued === sourceSequence.current)
        setError("元の公開記録を取得できませんでした。");
    }
  };
  const placeName = (id: string) =>
    world.places.find((place) => place.id === id)?.name ?? id;
  const discuss = (entry: CompanionEntry) => {
    setLinkedSource(entry.claims.flatMap((claim) => claim.sources)[0] ?? null);
    setQuestion(
      "この日誌の出来事について、元の公開記録をもとにもう少し教えて。",
    );
    setPanel("chat");
  };
  const entryBody = (entry: CompanionDiaryMatch) => (
    <>
      {entry.question && <p className="companion-question">{entry.question}</p>}
      <h4>
        {entry.speaker} ·{" "}
        <time>{new Date(entry.savedMs).toLocaleString("ja-JP")}</time>
      </h4>
      {entry.coverage.length > 0 && (
        <details>
          <summary>
            報告範囲 {entry.coverage.length} ターン
            {entry.missingTurns != null && entry.remainingTurns != null
              ? ` · 欠測 ${entry.missingTurns} · 残り ${entry.remainingTurns}`
              : " · 検索区間内の抜粋"}
          </summary>
          <ul>
            {entry.coverage.map((p) => (
              <li key={p.placeId + "/" + p.position}>
                {placeName(p.placeId)} · ターン {p.position}
              </li>
            ))}
          </ul>
        </details>
      )}
      {entry.claims.map((claim, i) => (
        <div key={i}>
          <p>
            <strong>{labels[claim.kind]}</strong> {claim.text}
          </p>
          {claim.sources.map((source) => (
            <button
              key={source.eventId}
              type="button"
              onClick={() => void openSource(source)}
            >
              出典 · {placeName(source.placeId)} ターン {source.position}
            </button>
          ))}
        </div>
      ))}
    </>
  );

  const historyContent = (
    <section aria-label={diary ? "保存済み観察日誌" : "対象別チャット履歴"}>
      {rows === null ? (
        <p>履歴を読み込んでいます…</p>
      ) : rows.length === 0 ? (
        <p>
          {diary
            ? "保存された日誌はありません。"
            : "この対象のチャットはまだありません。"}
        </p>
      ) : (
        rows.map(({ entry }) => (
          <article
            className="settings-card companion-entry"
            key={entry.operationId}
          >
            {entryBody(entry)}
            {diary && (
              <button type="button" onClick={() => discuss(entry)}>
                この出来事について話す
              </button>
            )}
          </article>
        ))
      )}
      {canPage && rows && rows.length > 0 && (
        <button
          type="button"
          disabled={loadingOlder}
          onClick={() => {
            const issued = requestSequence.current;
            setLoadingOlder(true);
            void service
              .history(target, diary, rows.at(-1)!.cursor)
              .then((older) => {
                if (issued === requestSequence.current) {
                  setHistory({ panel, entries: [...rows, ...older] });
                  setCanPage(older.length === 30);
                }
              })
              .catch(() => setError("以前の履歴を取得できませんでした。"))
              .finally(() => setLoadingOlder(false));
          }}
        >
          以前の記録を読む
        </button>
      )}
    </section>
  );

  return (
    <div className="companion-conversation">
      {error && (
        <p role="alert" className="error">
          {error}
        </p>
      )}
      {!diary && historyContent}
      <form
        className="settings-card companion-form"
        onInvalidCapture={(event) => {
          const details = (event.target as HTMLElement).closest("details");
          if (details) details.open = true;
        }}
        onSubmit={(event) => {
          event.preventDefault();
          void startReview(
            diary
              ? {
                  mode: "diary",
                  from: searchArgs.from,
                  through: searchArgs.through,
                }
              : {
                  mode: "chat",
                  question,
                  search: searchArgs,
                  source: linkedSource,
                },
          );
        }}
      >
        {!diary && (
          <>
            <label>
              観察仲間に話す
              <textarea
                required
                rows={3}
                value={question}
                onChange={(event) => setQuestion(event.target.value)}
              />
            </label>
            {linkedSource && (
              <p>
                下書きの出典 · {placeName(linkedSource.placeId)} ターン{" "}
                {linkedSource.position}
              </p>
            )}
          </>
        )}
        <details key={panel} className="companion-options">
          <summary>
            {diary ? "観察区間を指定" : "公開記録の検索・範囲指定"}
            {(from || through || (!diary && keyword)) && "（指定あり）"}
          </summary>
          {!diary && (
            <label>
              公開記録の検索語
              <input
                value={keyword}
                onChange={(event) => setKeyword(event.target.value)}
              />
            </label>
          )}
          <fieldset className="companion-range">
            <legend>
              {diary
                ? "観察区間（空欄なら未確認の続き）"
                : "場内ターンの検索範囲"}
            </legend>
            <label>
              開始
              <input
                type="number"
                min="1"
                value={from}
                onChange={(event) =>
                  setRanges({
                    ...ranges,
                    [panel]: { from: event.target.value, through },
                  })
                }
              />
            </label>
            <label>
              終了
              <input
                type="number"
                min={from || "1"}
                value={through}
                onChange={(event) =>
                  setRanges({
                    ...ranges,
                    [panel]: { from, through: event.target.value },
                  })
                }
              />
            </label>
          </fieldset>
          {!diary && (
            <button
              type="button"
              onClick={() => {
                setError("");
                void service
                  .search(target, searchArgs)
                  .then(setResults)
                  .catch(() => setError("公開記録を取得できませんでした。"));
              }}
            >
              公開記録を検索
            </button>
          )}
        </details>
        <button disabled={disabled}>
          {diary ? "経過を報告してもらう" : "返答の送信内容を確認"}
        </button>
      </form>
      {results && !diary && (
        <section className="settings-card" aria-label="公開記録の検索結果">
          {results.limited && (
            <p>検索上限に達しました。語や区間を絞ってください。</p>
          )}
          {results.missingTurns > 0 && (
            <p>公開記録が確認できないターン {results.missingTurns} 件</p>
          )}
          {results.events.length === 0 && results.diaries.length === 0 && (
            <p>該当する公開記録・確定日誌はありません。</p>
          )}
          {results.events.map((event) => (
            <p key={event.source.eventId}>
              <button
                type="button"
                onClick={() => void openSource(event.source)}
              >
                {placeName(event.source.placeId)} ターン {event.source.position}
              </button>{" "}
              {event.text}
            </p>
          ))}
          {results.diaries.map((entry) => (
            <article key={entry.operationId}>{entryBody(entry)}</article>
          ))}
        </section>
      )}
      {context && (
        <section className="settings-card" aria-label="元の公開記録">
          <button
            type="button"
            onClick={() => {
              sourceSequence.current += 1;
              setContext(null);
            }}
          >
            公開記録を閉じる
          </button>
          {context.source ? (
            <>
              <h3>
                {placeName(context.source.event.source.placeId)} · ターン{" "}
                {context.source.event.source.position}
              </h3>
              <p>
                {context.source.event.speaker && (
                  <strong>{context.source.event.speaker} </strong>
                )}
                {context.source.event.text}
              </p>
              {context.source.nearby.length > 0 && (
                <ul aria-label="前後の公開記録">
                  {context.source.nearby.map((related) => (
                    <li key={related.source.eventId}>
                      ターン {related.source.position} · {related.text}
                    </li>
                  ))}
                </ul>
              )}
            </>
          ) : (
            <p>元の公開記録を確認できません。</p>
          )}
        </section>
      )}
      {diary && historyContent}
    </div>
  );
}
