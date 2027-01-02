import { useLayoutEffect, useRef, useState } from "react";
import { ActionDialog } from "./ActionDialog.js";
import type {
  ResourceApplicationService,
  UsageQuery,
  UsageReport,
} from "./resourceApplication.js";

const labels: Record<string, string> = {
  Generation: "生成",
  Decision: "発話判断",
  Utterance: "会話・行動生成",
  Summary: "記憶整理",
  Stamina: "持続力評価",
  MemoryTraits: "記憶特性評価",
  InputCount: "入力計数",
  ModelList: "モデル一覧",
  World: "世界",
  ConnectionTest: "接続確認",
  Metadata: "接続情報",
  Sent: "送信済み",
  Unknown: "未確定",
  Unsent: "未送信確認済み",
  Reserved: "送信準備中",
  Measured: "実測",
  Estimated: "推定",
  Partial: "一部確定",
  NotGenerated: "生成なし",
  Pending: "精算待ち",
  Settled: "精算済み",
  Unresolved: "利用確認待ち",
  NotApplicable: "対象外",
  Reported: "プロバイダー報告",
  Tokenizer: "tokenizer",
  ConservativeEstimate: "保守推定",
};
const decisionFailureLabels: Record<string, string> = {
  BodyTooLarge: "応答のサイズが上限を超えました",
  InvalidJson: "JSONの構文が不正です",
  MissingRequiredField: "必須項目がありません",
  TypeMismatch: "値の型が合いません",
  UnknownKey: "未定義の項目があります",
  DuplicateKey: "同じ項目が複数あります",
  OutOfRange: "値が範囲外です",
  BlankReason: "理由が空欄です",
  ReasonTooLong: "理由の長さが上限を超えました",
  InvalidActivityKind: "行動種別が不正です",
  InvalidActivityText: "行動の説明が条件を満たしていません",
  IncompleteActivityPair: "行動と行動種別の指定が揃っていません",
  ActivityKindOnlyChange: "行動の説明が同じまま種別だけ変更されています",
};

function label(value: string) {
  return Object.hasOwn(labels, value) ? labels[value] : value;
}
export function usageUtc(ms: string) {
  const n = Number(ms);
  return Number.isSafeInteger(n) && n <= 8640000000000000
    ? new Date(n).toISOString()
    : `UTC ms ${ms}`;
}
export function ResourceUsage({
  worlds,
  initialWorldId,
  service,
  busy,
}: {
  worlds: { id: string; name: string }[];
  initialWorldId?: string;
  service: ResourceApplicationService;
  busy: boolean;
}) {
  const [requestedWorld, setRequestedWorld] = useState(
    initialWorldId ?? worlds[0]?.id,
  );
  const world =
    requestedWorld === undefined
      ? worlds[0]
      : worlds.find(({ id }) => id === requestedWorld);
  const worldId = world?.id;
  const [report, setReport] = useState<UsageReport | null>(null);
  const [query, setQuery] = useState<UsageQuery | null>(null);
  const [pageSize, setPageSize] = useState(10);
  const [working, setWorking] = useState(false);
  const [message, setMessage] = useState("");
  const flight = useRef(false);
  const selectionRevision = useRef(0);
  const [dates] = useState(() => {
    const end = new Date();
    end.setUTCSeconds(0, 0);
    end.setUTCMinutes(end.getUTCMinutes() + 1);
    const start = new Date(end);
    start.setUTCDate(start.getUTCDate() - 30);
    return {
      from: start.toISOString().slice(0, 16),
      to: end.toISOString().slice(0, 16),
    };
  });
  useLayoutEffect(() => {
    setReport(null);
    setQuery(null);
    setMessage("");
    return () => {
      selectionRevision.current++;
    };
  }, [worldId]);

  const perform = async (work: (isCurrent: () => boolean) => Promise<void>) => {
    if (flight.current) return;
    flight.current = true;
    setWorking(true);
    setMessage("");
    const revision = selectionRevision.current;
    const isCurrent = () => selectionRevision.current === revision;
    try {
      await work(isCurrent);
    } catch {
      if (isCurrent()) {
        setMessage(
          "利用量を取得・保存できませんでした。期間と接続先ID・モデルIDを確認してください。大きな期間は分けて取得してください。",
        );
      }
    } finally {
      flight.current = false;
      setWorking(false);
    }
  };
  const read = (value: UsageQuery) =>
    perform(async (isCurrent) => {
      setReport(null);
      const result = await service.queryUsage(value);
      if (isCurrent()) {
        setQuery(value);
        setReport(result);
      }
    });
  return (
    <section className="settings-card resource-usage" aria-label="過去の利用量">
      <h3>過去の利用量</h3>
      <p>
        検索期間内の利用量をモデル・用途ごとに比較し、リクエスト記録をCSVへ保存できます。
      </p>
      <p>
        選んだ世界で要求を受け付けた時刻（UTC）を検索します。開始を含み、終了を含みません。期間は集計上の区切りです。
      </p>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          const data = new FormData(event.currentTarget);
          const from = Date.parse(`${String(data.get("from"))}Z`);
          const to = Date.parse(`${String(data.get("to"))}Z`);
          if (
            !Number.isSafeInteger(from) ||
            !Number.isSafeInteger(to) ||
            from < 0 ||
            from >= to
          ) {
            setMessage("開始・終了をUTCで指定してください。");
            return;
          }
          if (!worldId) return;
          const value: UsageQuery = {
            worldId,
            fromMs: String(from),
            toMs: String(to),
            connectionId: String(data.get("connection") ?? "").trim() || null,
            modelId: String(data.get("model") ?? "").trim() || null,
            page: 0,
            pageSize,
          };
          void read(value);
        }}
      >
        <label>
          検索する世界
          <select
            name="world"
            value={worldId ?? ""}
            disabled={working}
            onChange={(event) => setRequestedWorld(event.currentTarget.value)}
          >
            {!worldId && (
              <option value="" disabled>
                世界を選び直す
              </option>
            )}
            {worlds.map(({ id, name }) => (
              <option key={id} value={id}>
                {name}
              </option>
            ))}
          </select>
        </label>
        <label>
          開始 UTC
          <input
            type="datetime-local"
            name="from"
            required
            defaultValue={dates.from}
            disabled={working}
          />
        </label>
        <label>
          終了 UTC
          <input
            type="datetime-local"
            name="to"
            required
            defaultValue={dates.to}
            disabled={working}
          />
        </label>
        <label>
          接続先ID（空欄はすべて）
          <input name="connection" maxLength={36} disabled={working} />
        </label>
        <label>
          モデルID（空欄はすべて）
          <input name="model" maxLength={500} disabled={working} />
        </label>
        <button disabled={working || busy || !worldId}>検索</button>
      </form>
      {message && <p role="status">{message}</p>}
      {!worldId && (
        <p role="status">
          選んだ世界の過去の利用量を表示できません。世界を選び直してください。
        </p>
      )}
      {report && query && world && query.worldId === world.id && (
        <>
          <p>
            {world.name} 検索期間: {usageUtc(query.fromMs)} 〜{" "}
            {usageUtc(query.toMs)}
            （終了を含まず）・記録 {report.rowCount} 件
          </p>
          <p>
            利用合計 {report.knownTotal} / 世界予算への計上{" "}
            {report.budgetCharged} / 計上対象外 {report.budgetExcluded}
            （判明分）
          </p>
          <p>
            トークンは判明分の小計です。世界予算への計上と計上対象外は台帳上の内訳です。未確定を0として扱いません。入力計数・モデル一覧の通信は生成回数と分けています。表示名は要求時のものです。
          </p>
          <button
            disabled={working || busy}
            onClick={() =>
              void perform(async (isCurrent) => {
                const saved = await service.exportUsage(query);
                if (!isCurrent()) return;
                setMessage(
                  saved ? "CSVを保存しました。" : "CSVの保存を取り消しました。",
                );
              })
            }
          >
            検索範囲のCSVを保存
          </button>
          <p>
            CSVは全ページを含みます。保存場所はOSの画面で選びます。32MiBを超える出力は期間を分けてください。
          </p>
          {report.groups.length > 0 && (
            <div
              className="usage-table-scroll"
              role="region"
              aria-label="接続先・モデル・用途別の利用量"
              tabIndex={0}
            >
              <table>
                <caption>接続先・モデル・用途別の利用量（判明分）</caption>
                <thead>
                  <tr>
                    <th scope="col">接続先／モデル</th>
                    <th scope="col">入力</th>
                    <th scope="col">出力</th>
                    <th scope="col">合計</th>
                    <th scope="col">内訳</th>
                  </tr>
                </thead>
                <tbody>
                  {report.groups.map((g) => (
                    <tr
                      className="usage-group"
                      key={JSON.stringify([
                        g.connectionId,
                        g.modelId,
                        g.category,
                        g.purpose,
                        g.scope,
                        g.connectionName,
                        g.modelName,
                      ])}
                    >
                      <th scope="row">
                        {g.connectionName} / {g.modelName ?? "モデル指定なし"}
                        <small>
                          {label(g.purpose ?? g.category)}・{label(g.scope)}
                        </small>
                      </th>
                      <td>{g.input}</td>
                      <td>{g.output}</td>
                      <td>{g.total}</td>
                      <td>
                        <ActionDialog
                          title={`${g.connectionName} / ${g.modelName ?? "モデル指定なし"}（${label(g.purpose ?? g.category)}）の利用内訳`}
                          buttonLabel="詳細"
                          closeOnSuccess={false}
                        >
                          <p>
                            {label(g.purpose ?? g.category)}・{label(g.scope)}
                          </p>
                          <p>
                            接続先ID: {g.connectionId} ／ モデルID:{" "}
                            {g.modelId ?? "—"}
                          </p>
                          <p>
                            世界予算への計上 {g.budgetCharged} / 計上対象外{" "}
                            {g.budgetExcluded}（判明分）
                          </p>
                          <p>
                            生成 {g.requests} 回 / 計数・一覧取得{" "}
                            {g.metadataRequests} 回 / 送信未確定{" "}
                            {g.transmissionUnknown} 件
                          </p>
                          <p>
                            実測 {g.measured} / 推定 {g.estimated} / 一部確定{" "}
                            {g.partial} / 使用量未確定 {g.usageUnknown} 件
                          </p>
                          {g.category === "Generation" && (
                            <p>
                              キャッシュ入力 {g.cachedInput ?? "未報告"} /
                              推論出力 {g.reasoningOutput ?? "未報告"}
                              （判明分の内数）
                            </p>
                          )}
                        </ActionDialog>
                        {g.usageUnknown !== "0" && (
                          <small>使用量未確定 {g.usageUnknown} 件</small>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
          {report.rowCount === "0" && (
            <p>条件に一致する利用実績はありません。</p>
          )}
          <ol className="usage-requests">
            {report.rows.map((r) => (
              <li key={`${r.category}:${r.requestId}`}>
                <p>
                  {usageUtc(r.acceptedMs)} — {r.connectionName} /{" "}
                  {r.modelName ?? "—"}・{label(r.scope)}・
                  {label(r.purpose ?? r.category)}
                </p>
                <p>
                  {label(r.transmission)} / {label(r.usageStatus)} /{" "}
                  {label(r.settlement)}
                </p>
                <p>
                  入力{" "}
                  {r.input ??
                    (r.category === "Generation" ? "未確定" : "対象外")}
                  {r.inputSource ? `（${label(r.inputSource)}）` : ""} / 出力{" "}
                  {r.output ??
                    (r.category === "Generation" ? "未確定" : "対象外")}
                  {r.outputSource ? `（${label(r.outputSource)}）` : ""} / 合計{" "}
                  {r.total ??
                    (r.category === "Generation" ? "未確定" : "対象外")}
                </p>
                {typeof r.countTowardsWorldBudget === "boolean" && (
                  <p>
                    世界予算 {r.countTowardsWorldBudget ? "計上対象" : "対象外"}{" "}
                    / 計上 {r.budgetCharged ?? "未確定"}
                  </p>
                )}
                {(r.cachedInput !== null || r.reasoningOutput !== null) && (
                  <p>
                    キャッシュ入力 {r.cachedInput ?? "未報告"} / 推論出力{" "}
                    {r.reasoningOutput ?? "未報告"}（内数）
                  </p>
                )}
                {r.generationTimeoutMs != null && (
                  <p>
                    生成の全体上限 {r.generationTimeoutMs / 1000} 秒
                    {r.generationElapsedMs != null
                      ? ` ／ 実測 ${r.generationElapsedMs} ms`
                      : ""}
                    {r.generationTransportFailure
                      ? ` ／ 通信分類 ${r.generationTransportFailure}`
                      : ""}
                  </p>
                )}
                {r.decisionFailure &&
                  Object.hasOwn(
                    decisionFailureLabels,
                    r.decisionFailure.code,
                  ) && (
                    <p className="break-text">
                      発話判断の応答を採用できませんでした。
                      {decisionFailureLabels[r.decisionFailure.code]}
                      {r.decisionFailure.field
                        ? `（${r.decisionFailure.field}）`
                        : ""}
                      。
                      {r.decisionTurnId ? ` ターンID: ${r.decisionTurnId}` : ""}
                    </p>
                  )}
                <p className="break-text">
                  要求ID: {r.requestId} ／ 期間ID: {r.periodId ?? "—"}
                </p>
              </li>
            ))}
          </ol>
          <nav aria-label="利用量のページ">
            <label>
              1ページの表示件数
              <select
                value={pageSize}
                disabled={working || busy}
                onChange={(event) => {
                  const size = Number(event.currentTarget.value);
                  setPageSize(size);
                  void read({ ...query, page: 0, pageSize: size });
                }}
              >
                {[5, 10, 20].map((size) => (
                  <option key={size} value={size}>
                    {size}件
                  </option>
                ))}
              </select>
            </label>
            <button
              disabled={working || busy || query.page === 0}
              onClick={() => void read({ ...query, page: query.page - 1 })}
            >
              前のページ
            </button>
            <span>{query.page + 1} ページ</span>
            <button
              disabled={
                working ||
                busy ||
                BigInt(query.page + 1) * BigInt(query.pageSize) >=
                  BigInt(report.rowCount)
              }
              onClick={() => void read({ ...query, page: query.page + 1 })}
            >
              次のページ
            </button>
          </nav>
        </>
      )}
    </section>
  );
}
