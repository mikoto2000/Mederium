export function evaluationSizeProblem(error: unknown): string | undefined {
  if (typeof error !== "string") return undefined;
  const size =
    /^(EvaluationDefinitionTooLarge|EvaluationPlanTooLarge):([0-9]+):([0-9]+)$/.exec(
      error,
    );
  if (!size) return undefined;
  const [, code, actual, limit] = size;
  const subject =
    code === "EvaluationDefinitionTooLarge"
      ? "評価の定義本文"
      : "評価計画の JSON";
  return `${subject}が上限を超えています（${Number(actual).toLocaleString()} / ${Number(limit).toLocaleString()} バイト）。`;
}
