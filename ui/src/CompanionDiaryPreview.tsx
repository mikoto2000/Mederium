import { useEffect, useState } from "react";
import type {
  CompanionService,
  CompanionTarget,
  CompanionWorld,
  DiaryCandidate,
} from "./companionApplication.js";

export function CompanionDiaryPreview({
  service,
  target: { worldId, placeId },
  world,
  revision,
  placeName,
  approved,
}: {
  service: CompanionService;
  target: CompanionTarget;
  world: CompanionWorld;
  revision: number;
  placeName: (id: string) => string;
  approved: boolean;
}) {
  const [candidate, setCandidate] = useState<DiaryCandidate | "failed">();
  // Compare counts per place so opposite changes within a world are visible.
  const counts = JSON.stringify(
    world.places
      .filter((place) => placeId === null || place.id === placeId)
      .map(({ id, publicTurns, unread }) => [id, publicTurns, unread])
      .sort(),
  );
  useEffect(() => {
    let active = true;
    setCandidate(undefined);
    void service.diaryCandidate({ worldId, placeId }).then(
      (value) => {
        if (active) setCandidate(value);
      },
      () => {
        if (active) setCandidate("failed");
      },
    );
    return () => {
      active = false;
    };
  }, [service, worldId, placeId, revision, counts]);

  if (!candidate) return <p role="status">未確認区間を読み込んでいます…</p>;
  if (candidate === "failed")
    return <p role="status">未確認区間の候補を取得できませんでした。</p>;
  const { confirmedPositions, coverage, missingTurns, remainingTurns } =
    candidate;
  return (
    <>
      <section aria-label="日誌の連続確認位置">
        <h3>日誌の連続確認位置</h3>
        {confirmedPositions.length === 0 ? (
          <p>この世界に対象の場はありません。</p>
        ) : (
          <ul>
            {confirmedPositions.map(
              ({ placeId, through, waitingForPublicTurn }) => (
                <li key={placeId}>
                  {placeName(placeId)} ·{" "}
                  {through === 0
                    ? "連続確認済みなし"
                    : through === 1
                      ? "ターン 1 まで"
                      : "ターン 1〜" + through + " まで"}
                  {waitingForPublicTurn && " · 続きの確認が保留"}
                </li>
              ),
            )}
          </ul>
        )}
      </section>
      <section aria-label="未確認区間の候補">
        {coverage.length === 0 ? (
          <p>
            {remainingTurns > 0
              ? "未確認の公開記録が候補の容量に収まりません。"
              : "報告候補になる未確認の公開記録はありません。"}
          </p>
        ) : (
          <details>
            <summary>未確認区間の候補 {coverage.length} ターン</summary>
            <ul>
              {coverage.map(({ placeId, position }) => (
                <li key={placeId + "/" + position}>
                  {placeName(placeId)} · ターン {position}
                </li>
              ))}
            </ul>
          </details>
        )}
        <p>
          欠測 {missingTurns} ターン · 候補外の未確認 {remainingTurns} ターン
        </p>
        <p>
          {approved
            ? "報告された範囲は保存済みの日誌で確認できます。"
            : "実際に送る範囲は確認画面に表示します。"}
        </p>
      </section>
    </>
  );
}
