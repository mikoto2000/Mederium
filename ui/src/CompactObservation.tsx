import type { Ref } from "react";
import { AgentAvatar } from "./AgentAvatar.js";
import {
  observationLifecycleLabels,
  observationMemoryBlockers,
} from "./ResourceObserver.js";
import type { Snapshot } from "./resourceApplication.js";

export function CompactObservation({
  snapshot,
  onReturn,
  returnButton,
  switching,
  stale,
  windowError,
  stopMessage,
}: {
  snapshot: Snapshot;
  onReturn: () => void;
  returnButton?: Ref<HTMLButtonElement>;
  switching?: boolean;
  stale?: boolean;
  windowError?: string;
  stopMessage?: string;
}) {
  const { world, place, agents } = snapshot.catalog;
  const present = new Set(
    snapshot.memberships
      .filter(({ present }) => present)
      .map(({ agentId }) => agentId),
  );
  const participants = agents.filter(({ id }) => present.has(id));
  const activities = new Map(
    snapshot.residents.map(({ id, activity }) => [id, activity]),
  );
  // The snapshot carries the public page in ascending sequence order.
  const latest = [...snapshot.timeline]
    .reverse()
    .find(({ kind }) => kind === "UtterancePublished");
  const recoveryNeeded =
    snapshot.lifecycle === "Error" ||
    snapshot.lastError ||
    snapshot.observationSettlementExecutionId ||
    observationMemoryBlockers(snapshot).length > 0;

  return (
    <main className="compact-observation" aria-label="コンパクト観察">
      <div className="compact-observation-toolbar">
        <strong role="status">
          {observationLifecycleLabels[snapshot.lifecycle] ?? "状態を確認中"}
        </strong>
        <button
          type="button"
          ref={returnButton}
          onClick={onReturn}
          disabled={switching}
        >
          通常表示に戻る
        </button>
      </div>
      <div
        className="compact-observation-content"
        role="region"
        aria-label="観察の内容"
        tabIndex={0}
      >
        {windowError && (
          <p className="error" role="alert">
            {windowError}
          </p>
        )}
        {stale && (
          <p className="error" role="alert">
            最新の観察状態を読み込めませんでした。
          </p>
        )}
        {stopMessage && (
          <p className="error" role="alert">
            <strong>停止した理由</strong>
            {" · "}
            {stopMessage}
          </p>
        )}
        {recoveryNeeded && (
          <p className="error">通常表示で復旧の案内を確認してください。</p>
        )}
        <h1>{world?.name ?? "世界未選択"}</h1>
        {place && <p>{place.name}</p>}
        {participants.length > 0 ? (
          <ul
            className="compact-observation-residents"
            aria-label="在席している住人"
          >
            {participants.map(({ id, name, iconDataUrl }) => (
              <li key={id}>
                <AgentAvatar name={name} iconDataUrl={iconDataUrl} />
                <div>
                  <strong>{name}</strong>
                  {activities.get(id) && <p>{activities.get(id)}</p>}
                </div>
              </li>
            ))}
          </ul>
        ) : (
          <p>在席している住人はいません。</p>
        )}
        <section
          className="compact-observation-speech"
          aria-labelledby="compact-observation-latest"
        >
          <h2 id="compact-observation-latest">直近の発話</h2>
          {latest ? (
            <>
              {latest.speaker && <strong>{latest.speaker}</strong>}
              <p>{latest.text}</p>
            </>
          ) : (
            <p>直近の記録に発話はありません。</p>
          )}
        </section>
      </div>
    </main>
  );
}
