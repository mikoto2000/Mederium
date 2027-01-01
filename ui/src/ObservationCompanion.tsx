import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { Profile } from "./resourceApplication.js";
import { CompanionDiaryPreview } from "./CompanionDiaryPreview.js";
import { distinctName } from "./WorldSetFiles.js";
import type {
  CompanionConnectionHold,
  CompanionHoldReason,
  CompanionPreparationFailure,
  CompanionEntry,
  CompanionDiaryMatch,
  CompanionSourceContext,
  CompanionHistory,
  CompanionProfile,
  CompanionRequest,
  CompanionReview,
  CompanionService,
  CompanionSource,
  CompanionTarget,
  CompanionWorld,
} from "./companionApplication.js";
type Panel = "chat" | "diary";
type ChatDraft = { question: string; source: CompanionSource | null };
const emptyDraft: ChatDraft = { question: "", source: null };

function sameTarget(first: CompanionTarget | null, second: CompanionTarget) {
  return first?.worldId === second.worldId && first.placeId === second.placeId;
}

const holdReasons: Record<CompanionHoldReason, string> = {
  Transport: "接続先との通信に問題がありました。",
  ProviderRejected: "接続先がリクエストを受け付けませんでした。",
  RecoveredUnknown: "前回の通信が完了したか確認できません。",
  CredentialUnavailable: "接続先の認証を確認できませんでした。",
  SecurityRejected: "接続先への送信に必要な安全条件を確認できませんでした。",
};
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

function nameById(items: readonly { id: string; name: string }[], id: string) {
  const index = items.findIndex((item) => item.id === id);
  return index < 0 ? id : distinctName(items, index);
}

function scopeLabel(worlds: CompanionWorld[], target: CompanionTarget) {
  const owner = worlds.find((world) => world.id === target.worldId);
  const place = target.placeId
    ? nameById(owner?.places ?? [], target.placeId)
    : "世界全体";
  return [nameById(worlds, target.worldId), place].join(" / ");
}

function companionError(
  error: unknown,
  mode: Panel,
): {
  message: string;
  section?: "usage" | "connections" | "settings";
  hold?: CompanionConnectionHold;
} {
  if (error && typeof error === "object" && "guidance" in error) {
    const { guidance } = error as CompanionPreparationFailure;
    if (!guidance) return companionError(undefined, mode);
    if (guidance.kind === "connectionHold") {
      return {
        message: "この接続先は保留中です",
        hold: guidance,
      };
    }
    if (guidance.kind === "busy") return { message: "別の処理が進行中です。" };
    if (guidance.kind === "conditionsChanged")
      return {
        message: "確認した条件が変わりました。対象や設定を確認してください。",
      };
  }
  switch (error) {
    case "WorldBudgetUnconfigured":
      return {
        message:
          "この世界の観察仲間の予算が未設定です。「利用量」で設定を確認してください。",
        section: "usage",
      };
    case "BudgetInsufficient":
      return {
        message:
          "この世界の観察仲間の予算が足りません。「利用量」で残量を確認してください。",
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
    case "ApprovalRequired":
      return {
        message:
          "「設定」の観察仲間で外部送信を事前承認するか、送信内容を個別に確認してください。",
        section: "settings",
      };
    case "ConnectionResponseCheckRequired":
      return {
        message:
          "選んだ接続は応答確認が必要です。「接続とモデル」で確認してください。",
        section: "connections",
      };
    case "ModelContextExceeded":
      return {
        message:
          mode === "chat"
            ? "質問と資料が登録モデルの入力枠に収まりません。質問を短くして、送信内容を確認し直してください。"
            : "日誌の候補が登録モデルの入力枠に収まりません。設定でモデルの文脈容量を確認してください。",
      };
    case "RequestBodyTooLarge":
      return {
        message:
          mode === "chat"
            ? "返答に使う公開記録がアプリの資料上限を超えています。質問の下書きは残っています。"
            : "日誌の候補になった公開記録がアプリの資料上限を超えています。",
      };
    case "Conflict":
    case "GateClosed":
      return {
        message:
          "処理を進められませんでした。処理の状況と確認内容を見直してください。",
      };
    case "AlreadySent":
      return {
        message: "保存済みの記録と利用実績を確認してください。",
        section: "usage",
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
  profiles,
  canSend,
  visible,
  onSettings,
  onConnectionSettings,
  renderResponseCheck,
  onUsage,
  revision,
  onExecutionFinished,
}: {
  service: CompanionService;
  profiles: Profile[];
  canSend: boolean;
  visible: boolean;
  onSettings: () => void;
  onConnectionSettings: () => void;
  renderResponseCheck: (
    hold: CompanionConnectionHold,
    savedModelId: string | undefined,
    onCompleted: () => void,
  ) => React.ReactNode;
  onUsage: (worldId: string) => void;
  revision: number;
  onExecutionFinished: () => void;
}) {
  const [tree, setTree] = useState(loadingTree);
  const [profile, setProfile] = useState<CompanionProfile | null>(null);
  const modelId = profiles.find(({ id }) => id === profile?.modelProfileId)?.id;
  const [profileReadFailed, setProfileReadFailed] = useState(false);
  const [target, setTarget] = useState<CompanionTarget | null>(null);
  const [panel, setPanel] = useState<Panel>("chat");
  const [heldTarget, setHeldTarget] = useState<CompanionTarget | null>(null);
  const [savedDraft, setSavedDraft] = useState<{
    target: CompanionTarget;
    draft: ChatDraft;
  } | null>(null);
  const draft =
    target && savedDraft && sameTarget(target, savedDraft.target)
      ? savedDraft.draft
      : emptyDraft;
  const heading = useRef<HTMLHeadingElement>(null);
  function chooseTarget(next: CompanionTarget) {
    if (!sameTarget(target, next)) {
      setSavedDraft(null);
      setHeldTarget(null);
    }
    setTarget(next);
  }
  function changeDraft(next: ChatDraft) {
    if (target) setSavedDraft({ target, draft: next });
  }
  const [failure, setFailure] = useState<
    | (ReturnType<typeof companionError> & {
        target: CompanionTarget;
        mode: Panel;
      })
    | null
  >(null);
  const shownFailure =
    failure &&
    (!failure.hold ||
      (sameTarget(target, failure.target) && panel === failure.mode))
      ? failure
      : null;
  const [openReview, setOpenReview] = useState<{
    review: CompanionReview;
    worlds: CompanionWorld[];
  } | null>(null);
  const review = openReview?.review;
  const reviewHeading = useRef<HTMLHeadingElement>(null);
  const [working, setWorking] = useState(false);
  const [running, setRunning] = useState(false);
  const [approvalActive, setApprovalActive] = useState(false);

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
        if (active) {
          setProfile(null);
          setProfileReadFailed(true);
        }
      },
    );
    void service.approval().then(
      (current) => {
        if (active) setApprovalActive(!!current && current.active);
      },
      () => {
        if (active) setApprovalActive(false);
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
            if (
              current &&
              (next.some((w) => w.id === current.worldId) ||
                (heldTarget && sameTarget(current, heldTarget)))
            )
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
  }, [service, revision, visible, heldTarget]);

  const { worlds } = tree;
  const world = worlds.find((node) => node.id === target?.worldId);
  const place = world?.places.find((node) => node.id === target?.placeId);

  const startReview = async (next: CompanionRequest) => {
    if (!target || working || review || !modelId || !canSend) return;
    setWorking(true);
    setFailure(null);
    try {
      if (approvalActive) {
        // Pre-approved: the send button is the approval. Native freezes and runs
        // the request in one action without a per-send confirmation card.
        setRunning(true);
        try {
          await service.send(target, next, modelId);
        } finally {
          setRunning(false);
          onExecutionFinished();
        }
        return;
      }
      const review = await service.review(target, next, modelId);
      setOpenReview({ review, worlds });
    } catch (error) {
      const guidance = companionError(error, next.mode);
      if (guidance.hold) setHeldTarget(target);
      setFailure({ ...guidance, target, mode: next.mode });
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
      setFailure({
        ...companionError(
          typeof error === "string" ? error : undefined,
          review.purpose === "Chat" ? "chat" : "diary",
        ),
        target: review.target,
        mode: review.purpose === "Chat" ? "chat" : "diary",
      });
    } finally {
      setRunning(false);
      setOpenReview(null);
      onExecutionFinished();
    }
  };

  return (
    <section className="companion" aria-label="観察仲間">
      <TargetTree tree={tree} target={target} choose={chooseTarget} />
      <div className="companion-pane">
        <header className="companion-heading">
          <div>
            <h2 ref={heading} tabIndex={-1}>
              {profile?.name ?? "観察仲間"}
            </h2>
            {target && (
              <p aria-label="観察仲間の現在の対象">
                {scopeLabel(worlds, target)}
              </p>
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
        {shownFailure && (
          <section className="settings-card">
            <div role="alert" className="error">
              <p>{shownFailure.message}</p>
              {shownFailure.hold && (
                <p>
                  {shownFailure.hold.reason
                    ? holdReasons[shownFailure.hold.reason]
                    : "保留理由を確認できません。"}
                </p>
              )}
            </div>
            {shownFailure.hold && (
              <>
                {renderResponseCheck(shownFailure.hold, modelId, () => {
                  setFailure((current) =>
                    current === shownFailure ? null : current,
                  );
                  heading.current?.focus();
                })}
                <p>過去の利用実績は「利用量」で別に確認できます。</p>
              </>
            )}
            {(shownFailure.section === "usage" || shownFailure.hold) && (
              <button
                type="button"
                onClick={() => onUsage(shownFailure.target.worldId)}
              >
                観察仲間の利用量
              </button>
            )}
            {(shownFailure.section === "connections" || shownFailure.hold) && (
              <button type="button" onClick={onConnectionSettings}>
                接続とモデルの設定へ
              </button>
            )}
            {shownFailure.section === "settings" && (
              <button type="button" onClick={onSettings}>
                観察仲間の設定へ
              </button>
            )}
          </section>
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
        {openReview && review && (
          <section
            className="settings-card companion-review"
            aria-label="観察仲間の送信確認"
          >
            <h3 tabIndex={-1} ref={reviewHeading}>
              {running ? "観察仲間が処理中" : "送信内容を確認"}
            </h3>
            <p>
              {scopeLabel(openReview.worlds, review.target)} ·{" "}
              {review.purpose === "Chat" ? "チャット" : "観察日誌"}
            </p>
            <dl className="review-details">
              <dt>送信先</dt>
              <dd>
                {review.connectionName}
                <small>{review.destination}</small>
              </dd>
              <dt>モデル</dt>
              <dd>{review.model}</dd>
              <dt>送信回数</dt>
              <dd>最大1回</dd>
              <dt>今回の上限</dt>
              <dd>{review.maximumTokens.toLocaleString()} トークン</dd>
              <dt>最大出力</dt>
              <dd>{review.outputLimit.toLocaleString()} トークン</dd>
              <dt>送信する資料</dt>
              <dd>{review.inputKinds.join("、")}</dd>
            </dl>
            <p>
              接続先で料金が発生する場合があります。この世界の観察仲間の予算を使用し、同じ接続を使う観察と送信枠を共有します。
            </p>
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
                      {scopeLabel(openReview.worlds, source)} · ターン{" "}
                      {source.position}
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
                    if (!running) setOpenReview(null);
                  })
                  .catch((error) => {
                    setFailure({
                      ...companionError(
                        typeof error === "string" ? error : undefined,
                        review.purpose === "Chat" ? "chat" : "diary",
                      ),
                      target: review.target,
                      mode: review.purpose === "Chat" ? "chat" : "diary",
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
          <p>観察仲間の設定で使用するモデルを選んで保存してください。</p>
        )}
        {target && world && (!target.placeId || place) ? (
          <CompanionConversation
            key={JSON.stringify(target)}
            service={service}
            target={target}
            world={world}
            panel={panel}
            setPanel={setPanel}
            visible={visible}
            revision={revision}
            startReview={startReview}
            draft={draft}
            changeDraft={changeDraft}
            approved={approvalActive}
            disabled={!!review || working || !modelId || !canSend}
          />
        ) : (
          <>
            {(worlds.length > 0 || (target && heldTarget)) && (
              <p>観察できる世界・場を選んでください。</p>
            )}
            {target &&
              heldTarget &&
              sameTarget(target, heldTarget) &&
              panel === "chat" &&
              draft.question && (
                <label>
                  元の質問の下書き
                  <textarea readOnly rows={3} value={draft.question} />
                </label>
              )}
          </>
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
  visible,
  revision,
  startReview,
  draft,
  changeDraft,
  approved,
  disabled,
}: {
  service: CompanionService;
  target: CompanionTarget;
  world: CompanionWorld;
  panel: "chat" | "diary";
  setPanel: (panel: Panel) => void;
  visible: boolean;
  revision: number;
  startReview: (request: CompanionRequest) => Promise<void>;
  draft: ChatDraft;
  changeDraft: (draft: ChatDraft) => void;
  approved: boolean;
  disabled: boolean;
}) {
  const [history, setHistory] = useState<{
    panel: Panel;
    entries: CompanionHistory[];
  } | null>(null);
  const [loadingOlder, setLoadingOlder] = useState(false);
  const [canPage, setCanPage] = useState(false);
  const { question, source: linkedSource } = draft;
  const [context, setContext] = useState<{
    source: CompanionSourceContext | null;
  } | null>(null);
  const [error, setError] = useState("");
  const requestSequence = useRef(0);
  const sourceSequence = useRef(0);
  const diary = panel === "diary";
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
  const placeName = (id: string) => nameById(world.places, id);
  const discuss = (entry: CompanionEntry) => {
    changeDraft({
      source: entry.claims.flatMap((claim) => claim.sources)[0] ?? null,
      question:
        "この日誌の出来事について、元の公開記録をもとにもう少し教えて。",
    });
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
        onSubmit={(event) => {
          event.preventDefault();
          void startReview(
            diary
              ? {
                  mode: "diary",
                  from: null,
                  through: null,
                }
              : {
                  mode: "chat",
                  question,
                  search: { keyword: "", from: null, through: null },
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
                onChange={(event) =>
                  changeDraft({ ...draft, question: event.target.value })
                }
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
        {diary && visible && (
          <CompanionDiaryPreview
            service={service}
            target={target}
            world={world}
            revision={revision}
            placeName={placeName}
            approved={approved}
          />
        )}
        <button disabled={disabled}>
          {diary
            ? "経過を報告してもらう"
            : approved
              ? "返答を送信"
              : "返答の送信内容を確認"}
        </button>
      </form>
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
