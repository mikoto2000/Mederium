import type { BudgetAlertNotice } from "./resourceApplication.js";
import { CommandTarget, InlineCommandFeedback } from "./CommandFeedback.js";
export function ResourceBudgetAlerts({
  alerts,
  busy,
  onDismiss,
  onSettings,
}: {
  alerts: BudgetAlertNotice[];
  busy: boolean;
  onDismiss: (alert: BudgetAlertNotice) => void;
  onSettings: () => void;
}) {
  return (
    <>
      {alerts.map((alert) => (
        <CommandTarget
          as="section"
          role="status"
          className="notice"
          key={`${alert.worldId}:${alert.periodId}:${alert.alertRevision}`}
          revision={JSON.stringify([
            alert.worldId,
            alert.periodId,
            alert.alertRevision,
          ])}
          aria-label="世界の予算の残量通知"
        >
          <p>世界のトークン予算の残量が{alert.threshold}%以下になりました。</p>
          <p>
            通知時の残量: {alert.available} / 上限: {alert.capacity} tokens
          </p>
          <button onClick={onSettings}>世界の予算設定を確認</button>
          <button disabled={busy} onClick={() => onDismiss(alert)}>
            確認しました
          </button>
          <InlineCommandFeedback />
        </CommandTarget>
      ))}
    </>
  );
}
