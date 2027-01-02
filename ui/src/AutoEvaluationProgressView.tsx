import type { AutoEvaluationProgress } from "./resourceApplication.js";

export function autoEvaluationKindLabel(kind: string) {
  return kind === "memoryTraits" ? "記憶特性" : "持続力";
}

export function AutoEvaluationProgressView({
  progress,
}: {
  progress: AutoEvaluationProgress;
}) {
  if (!Array.isArray(progress?.items)) return null;
  const total = progress.items.length;
  const stopped = progress.reason;
  return (
    <section className="observer-auto-evaluation" aria-label="観察前の自動評価">
      <p role="status" aria-atomic="true">
        観察前の自動評価 · 評価項目（完了 {progress.completed} / {total} 件）
      </p>
      <ul aria-label="評価項目の状態" tabIndex={0}>
        {progress.items.map((item, index) => {
          const done = index < progress.completed;
          const current = !stopped && progress.current === index;
          const failed = Boolean(stopped) && progress.current === index;
          return (
            <li
              key={`${item.agentId}-${item.kind}`}
              data-state={
                done
                  ? "done"
                  : failed
                    ? "failed"
                    : current
                      ? "current"
                      : "waiting"
              }
            >
              {item.name} — {autoEvaluationKindLabel(item.kind)} ·{" "}
              {done
                ? "完了"
                : failed
                  ? "失敗・要再開"
                  : current
                    ? "実行中"
                    : "未実施"}
            </li>
          );
        })}
      </ul>
      {stopped && (
        <p role="alert">
          評価を中断しました。残りは送信していません。接続と利用実績を確認して、もう一度「
          {progress.state === "completed" ? "再開する" : "観察を始める"}
          」から見直してください。
        </p>
      )}
    </section>
  );
}
