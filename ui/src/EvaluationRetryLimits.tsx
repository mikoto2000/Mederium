import type { EvaluationRetryPolicy } from "./resourceApplication.js";

const purposes = [
  ["Stamina", "持続力"],
  ["MemoryTraits", "記憶特性"],
  ["Decision", "判断"],
  ["Utterance", "発話"],
  ["Summary", "記憶整理"],
] as const;

export function EvaluationRetryLimits({
  policy,
}: {
  policy: EvaluationRetryPolicy;
}) {
  return (
    <>
      <dt>用途別の一次枠・累計上限</dt>
      <dd>
        {purposes
          .map(([purpose, label]) => {
            const limit = policy.purposes[purpose];
            return `${label} ${limit.primaryLimit} / ${limit.requestLimit}`;
          })
          .join(" · ")}
        {" 件"}
      </dd>
      <dt>再試行の待機</dt>
      <dd>
        最大{policy.maxRetries}回 · {policy.waitSeconds.join(" / ")}秒
      </dd>
    </>
  );
}
