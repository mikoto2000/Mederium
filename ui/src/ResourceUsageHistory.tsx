import { useContext, useId, useLayoutEffect, useRef, useState } from "react";
import type { FormEvent, PointerEvent } from "react";
import { usageUtc } from "./ResourceUsage.js";
import type {
  ResourceApplicationService,
  UsageHistoryAttribution,
  UsageHistoryCursor,
  UsageHistoryFilter,
  UsageHistoryPoint,
  UsageHistoryReport,
  UsageHistoryRow,
  UsageHistoryTotals,
  UsageKind,
} from "./resourceApplication.js";
import { tokenQuantity } from "./worldUsageChart.js";
import { CommandFeedbackContext, useInputFeedback } from "./CommandFeedback.js";

/** Selector sentinel for connection-check usage that belongs to no world. */
const WORLDLESS_WORLD = "world-independent-connection-test";

const kindLabels: Record<UsageKind, string> = {
  Observation: "通常観察",
  Companion: "観察仲間",
  Evaluation: "評価・応答確認",
  Metadata: "接続情報",
  Other: "用途不明",
};

const labels: Record<string, string> = {
  Decision: "発話判断",
  Utterance: "会話・行動生成",
  Summary: "記憶整理",
  Stamina: "持続力評価",
  MemoryTraits: "記憶特性評価",
  ConnectionTest: "応答確認",
  InputCount: "入力計数",
  ModelList: "モデル一覧",
  Chat: "チャット",
  Diary: "日誌",
  Response: "応答あり",
  Headers: "応答ヘッダーあり",
  Unknown: "通信結果が未確定",
  Interrupted: "通信が中断",
  Reserved: "送信準備中",
  Unsent: "未送信確認済み",
  Reported: "接続先報告",
  Statement: "接続先明細で確認",
  Estimated: "推定",
  Unrecorded: "出所の記録なし",
  Tokenizer: "トークン計数による推定",
  ConservativeEstimate: "保守推定",
  Known: "合計・内訳あり",
  Partial: "一部欠測",
  Missing: "欠測",
  Unresolved: "未確定",
  Metadata: "接続情報",
  NotGenerated: "生成なし",
  Settled: "精算済み",
  Pending: "精算待ち",
  NotApplicable: "対象外",
};

function label(value: string | null) {
  if (value === null) return "記録なし";
  return Object.hasOwn(labels, value) ? labels[value] : "区分不明";
}

function count(value: string) {
  return tokenQuantity.format(BigInt(value));
}

function quantity(value: string | null) {
  return value === null ? "記録なし" : count(value) + " トークン";
}

function attribution(value: UsageHistoryAttribution) {
  return [
    kindLabels[value.kind],
    label(value.purpose),
    value.connectionName ?? "接続先名の記録なし",
    value.modelName ?? value.modelId ?? "モデル名の記録なし",
  ].join(" · ");
}

function identifiers(value: UsageHistoryAttribution) {
  return (
    <dl className="reported-usage-values">
      <div>
        <dt>接続先ID</dt>
        <dd>{value.connectionId ?? "記録なし"}</dd>
      </div>
      <div>
        <dt>登録モデルID</dt>
        <dd>{value.profileId ?? "記録なし"}</dd>
      </div>
      <div>
        <dt>要求時のモデルID</dt>
        <dd>{value.modelId ?? "記録なし"}</dd>
      </div>
    </dl>
  );
}

function initialDates() {
  const minute = 60_000;
  const to = (Math.floor(Date.now() / minute) + 1) * minute;
  const utcInput = (ms: number) => new Date(ms).toISOString().slice(0, 16);
  return { from: utcInput(to - 30 * 24 * 60 * minute), to: utcInput(to) };
}

type Result = {
  report: UsageHistoryReport;
  filter: UsageHistoryFilter;
  cursors: (UsageHistoryCursor | null)[];
  received: string;
};

export function ResourceUsageHistory({
  worlds,
  retiredWorldIds,
  initialWorldId,
  fromCompanion,
  service,
}: {
  worlds: { id: string; name: string }[];
  retiredWorldIds: string[];
  initialWorldId?: string;
  fromCompanion: boolean;
  service: ResourceApplicationService;
}) {
  const title = useId();
  const worldLabel = useId();
  const kindLabel = useId();
  const heading = useRef<HTMLHeadingElement>(null);
  const serial = useRef(0);
  const currentSearch = useRef<{
    key: string;
    controller: AbortController;
  } | null>(null);
  const saving = useRef(false);
  const [dates] = useState(initialDates);
  const [requestedWorld, setWorld] = useState(initialWorldId ?? worlds[0]?.id);
  const [kind, setKind] = useState<UsageKind | "">(
    fromCompanion ? "Companion" : "",
  );
  const [searchResult, setResult] = useState<Result | null>(null);
  const [loading, setLoading] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [message, setMessage] = useState("");
  const [exportFeedback, setExportFeedback] = useState<{
    message: string;
    failed?: true;
  }>();
  const { beginSuccess } = useContext(CommandFeedbackContext);
  const validation = useInputFeedback();
  const selectorWorlds = [
    ...worlds,
    { id: WORLDLESS_WORLD, name: "世界に所属しない確認（接続確認）" },
  ];
  const worldId =
    requestedWorld === undefined
      ? (selectorWorlds[0]?.id ?? "")
      : (selectorWorlds.find(({ id }) => id === requestedWorld)?.id ?? "");
  const retired = retiredWorldIds.includes(worldId);
  const worldless = worldId === WORLDLESS_WORLD;
  const filterWorldId = worldless ? null : worldId;
  const effectiveKind =
    (retired || worldless) && kind === "Companion" ? "" : kind;
  const result =
    searchResult?.filter.worldId === filterWorldId &&
    (searchResult.filter.kind ?? "") === effectiveKind
      ? searchResult
      : null;

  useLayoutEffect(() => {
    clearSearch();
    if (retired || worldless) {
      setKind((previous) => (previous === "Companion" ? "" : previous));
    }
  }, [worldId, retired, worldless]);
  useLayoutEffect(() => {
    if (fromCompanion) heading.current?.focus();
    return () => {
      serial.current++;
      currentSearch.current?.controller.abort();
      currentSearch.current = null;
    };
  }, [fromCompanion, service]);

  function clearSearch() {
    serial.current++;
    currentSearch.current?.controller.abort();
    currentSearch.current = null;
    setResult(null);
    setExportFeedback(undefined);
    setLoading(false);
    setMessage("");
  }

  async function read(
    filter: UsageHistoryFilter,
    cursors: Result["cursors"],
    fresh = false,
  ) {
    const query = { filter, after: cursors[cursors.length - 1] };
    const key = JSON.stringify(query);
    if (currentSearch.current?.key === key) return;
    currentSearch.current?.controller.abort();
    const controller = new AbortController();
    currentSearch.current = { key, controller };
    const request = ++serial.current;
    if (fresh) {
      setResult(null);
      setExportFeedback(undefined);
    }
    setLoading(true);
    setMessage("");
    try {
      const report = await service.queryUsageHistory(query, controller.signal);
      if (serial.current === request) {
        setResult({ report, filter, cursors, received: String(Date.now()) });
      }
    } catch (error) {
      if (serial.current === request) {
        setMessage(
          String(error) === "Conflict"
            ? "読取り中に記録が更新されました。もう一度検索してください。"
            : "利用量を取得できませんでした。条件を確かめ、期間を分けて再検索してください。",
        );
      }
    } finally {
      if (serial.current === request) {
        currentSearch.current = null;
        setLoading(false);
      }
    }
  }

  function search(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!worldId) return;
    const data = new FormData(event.currentTarget);
    const from = Date.parse(String(data.get("from")) + "Z");
    const to = Date.parse(String(data.get("to")) + "Z");
    const fromError = !Number.isSafeInteger(from) || from < 0;
    const toError = !Number.isSafeInteger(to) || from >= to;
    if (fromError || toError) {
      clearSearch();
      validation.setErrors({
        from: fromError ? "集計開始日時をUTCで指定してください。" : "",
        to: toError ? "開始より後の終了日時をUTCで指定してください。" : "",
      });
      event.currentTarget
        .querySelector<HTMLInputElement>(
          fromError ? '[name="from"]' : '[name="to"]',
        )
        ?.focus();
      return;
    }
    validation.setErrors({});
    setWorld(worldId);
    void read(
      {
        worldId: filterWorldId,
        fromMs: String(from),
        toMs: String(to),
        connectionId: String(data.get("connection") ?? "").trim() || null,
        modelId: String(data.get("model") ?? "").trim() || null,
        kind: effectiveKind || null,
      },
      [null],
      true,
    );
  }

  async function save(filter: UsageHistoryFilter) {
    if (saving.current) return;
    saving.current = true;
    setExporting(true);
    setExportFeedback(undefined);
    const request = serial.current;
    const notifySuccess = beginSuccess?.();
    try {
      const saved = await service.exportUsageHistory(filter);
      if (serial.current === request) {
        if (saved) notifySuccess?.("CSVを保存しました。");
        else setExportFeedback({ message: "CSVの保存を取り消しました。" });
      }
    } catch (error) {
      if (serial.current === request) {
        setExportFeedback({
          failed: true,
          message:
            error === "Conflict"
              ? "読取り中に記録が更新されました。CSVの保存をもう一度試してください。"
              : "CSVを保存できませんでした。件数が多い場合は期間を分けてください。",
        });
      }
    } finally {
      saving.current = false;
      setExporting(false);
    }
  }

  return (
    <section className="settings-card reported-usage" aria-labelledby={title}>
      <h3 tabIndex={-1} ref={heading} id={title}>
        利用量を振り返る
      </h3>
      <p>
        ここではMederiumに記録されたトークンを表示します。アプリ内のトークン上限は対象となる利用に適用されます。APIの料金と請求明細は接続先で確認してください。
      </p>
      <p>
        通知や利用を止める上限の有無・適用範囲・反映までの時間は接続先によって異なります。通知だけの設定では利用は停止しません。
      </p>
      {selectorWorlds.length === 0 ? (
        <p>検索できる世界がありません。</p>
      ) : (
        <>
          <p>
            集計期間は受付時刻のUTCで指定します。開始を含み、終了を含みません。
          </p>
          <form onSubmit={search} onChange={clearSearch}>
            <label>
              <span id={worldLabel}>利用記録を探す世界</span>
              <select
                aria-labelledby={worldLabel}
                value={worldId}
                onChange={(event) => setWorld(event.currentTarget.value)}
              >
                {!worldId && (
                  <option value="" disabled>
                    世界を選び直す
                  </option>
                )}
                {selectorWorlds.map((world) => (
                  <option key={world.id} value={world.id}>
                    {world.name}
                  </option>
                ))}
              </select>
            </label>
            <label>
              集計開始 UTC
              <input
                name="from"
                {...validation.props("from")}
                onInvalid={(event) =>
                  validation.invalid(
                    event,
                    "集計開始日時をUTCで指定してください。",
                  )
                }
                onChange={() => validation.setErrors({})}
                type="datetime-local"
                required
                defaultValue={dates.from}
              />
            </label>
            {validation.message("from")}
            <label>
              集計終了 UTC
              <input
                name="to"
                {...validation.props("to")}
                onInvalid={(event) =>
                  validation.invalid(
                    event,
                    "集計終了日時をUTCで指定してください。",
                  )
                }
                onChange={() => validation.setErrors({})}
                type="datetime-local"
                required
                defaultValue={dates.to}
              />
            </label>
            {validation.message("to")}
            <label>
              <span id={kindLabel}>用途</span>
              <select
                aria-labelledby={kindLabel}
                value={effectiveKind}
                onChange={(event) =>
                  setKind(event.target.value as UsageKind | "")
                }
              >
                <option value="">すべての用途</option>
                {Object.entries(kindLabels).map(([id, text]) => (
                  <option
                    key={id}
                    value={id}
                    disabled={(retired || worldless) && id === "Companion"}
                  >
                    {text}
                  </option>
                ))}
              </select>
            </label>
            <details>
              <summary>接続先・モデルで絞り込む</summary>
              <label>
                接続先ID
                <input name="connection" maxLength={36} />
              </label>
              <label>
                要求時のモデルID
                <input name="model" maxLength={500} />
              </label>
            </details>
            <div>
              <button disabled={!worldId}>記録を検索</button>
            </div>
          </form>
          {!worldId && (
            <p role="status">
              選んだ世界を利用できません。世界を選び直してください。
            </p>
          )}
          {retired && (
            <p>削除済みの世界では、観察仲間の記録は閲覧対象外です。</p>
          )}
          <p>
            過去の調整値は、実測の利用量とは区別して保存されています。この画面の集計とCSVは実測の記録を対象とします。
          </p>
          <p role="status">{loading && "利用量を読み込んでいます。"}</p>
          {message && (
            <p className="error" role="alert">
              {message}
            </p>
          )}
        </>
      )}
      {result && (
        <div aria-busy={loading}>
          <p>
            {selectorWorlds.find(
              (world) =>
                (world.id === WORLDLESS_WORLD ? null : world.id) ===
                result.filter.worldId,
            )?.name ?? "世界に所属しない確認"}
            {" · "}
            {result.filter.kind
              ? kindLabels[result.filter.kind]
              : "すべての用途"}
            {" · "}
            {usageUtc(result.filter.fromMs)} ～ {usageUtc(result.filter.toMs)}
            {" · "}記録 {count(result.report.rowCount)} 件
          </p>
          {(result.filter.connectionId || result.filter.modelId) && (
            <p>
              接続先ID {result.filter.connectionId ?? "すべて"} ·
              要求時のモデルID {result.filter.modelId ?? "すべて"}
            </p>
          )}
          <p>取得時点 {usageUtc(result.received)}</p>
          {result.report.rowCount === "0" ? (
            <p>該当する記録はありません。</p>
          ) : (
            <>
              <h4>記録のあるトークン</h4>
              <p className="reported-usage-total">
                {result.report.totals.known === null
                  ? "合計を確認できません。"
                  : quantity(result.report.totals.known)}
              </p>
              <Totals value={result.report.totals} />
              <HistoryChart points={result.report.points} />
              <details>
                <summary>用途・接続先・モデル別の利用量</summary>
                <ul className="reported-usage-list">
                  {result.report.groups.map((group, index) => (
                    <li key={index}>
                      <details>
                        <summary>
                          {attribution(group)} · {quantity(group.totals.known)}
                        </summary>
                        {identifiers(group)}
                        <Totals value={group.totals} />
                      </details>
                    </li>
                  ))}
                </ul>
              </details>
              <h4>受付順の明細</h4>
              <ul className="reported-usage-list" key={result.cursors.length}>
                {result.report.rows.map((row, index) => (
                  <li key={index}>
                    <Row row={row} />
                  </li>
                ))}
              </ul>
              <nav aria-label="利用記録の明細ページ">
                <button
                  aria-disabled={loading || result.cursors.length === 1}
                  onClick={() => {
                    if (!loading && result.cursors.length > 1)
                      void read(result.filter, result.cursors.slice(0, -1));
                  }}
                >
                  前の明細
                </button>
                <span>{result.cursors.length} ページ</span>
                <button
                  aria-disabled={loading || result.report.next === null}
                  onClick={() => {
                    if (!loading && result.report.next)
                      void read(result.filter, [
                        ...result.cursors,
                        result.report.next,
                      ]);
                  }}
                >
                  次の明細
                </button>
              </nav>
            </>
          )}
          <p>同じ絞り込み条件で、書き出し時点の全件を保存します。</p>
          <button
            type="button"
            disabled={exporting || loading}
            onClick={() => void save(result.filter)}
          >
            全件をCSVに保存
          </button>
          {exportFeedback && (
            <p
              role={exportFeedback.failed ? "alert" : "status"}
              className={exportFeedback.failed ? "error" : undefined}
            >
              {exportFeedback.message}
            </p>
          )}
        </div>
      )}
    </section>
  );
}

function Totals({ value }: { value: UsageHistoryTotals }) {
  const quantities: [string, string][] = [
    ["接続先報告", value.reported],
    ["接続先明細で確認", value.statement],
    ["推定", value.estimated],
    ["出所の記録なし", value.unrecorded],
  ];
  const counts: [string, string][] = [
    ["生成の利用記録", value.requests],
    ["接続情報の通信", value.metadata],
    ["欠測", value.missing],
    ["一部欠測", value.partial],
    ["利用量が未確定", value.unresolved],
    ["通信結果が未確定・中断", value.transmissionUnknown],
  ];
  return (
    <dl className="reported-usage-values">
      {value.known !== null &&
        quantities.map(([name, number]) => (
          <div key={name}>
            <dt>{name}</dt>
            <dd>{quantity(number)}</dd>
          </div>
        ))}
      {counts.map(([name, number]) => (
        <div key={name}>
          <dt>{name}</dt>
          <dd>{count(number)} 件</dd>
        </div>
      ))}
    </dl>
  );
}

function Row({ row }: { row: UsageHistoryRow }) {
  return (
    <details>
      <summary>
        {usageUtc(row.acceptedMs)} · {attribution(row)} ·{" "}
        {row.total === null ? label(row.usageState) : quantity(row.total)}
      </summary>
      {identifiers(row)}
      <dl className="reported-usage-values">
        <div>
          <dt>場</dt>
          <dd>
            {row.placeScope === "World"
              ? "世界全体"
              : row.placeScope === "Unknown"
                ? "場の記録なし"
                : [row.placeName, row.placeId].filter(Boolean).join(" · ")}
          </dd>
        </div>
        <div>
          <dt>通信</dt>
          <dd>{label(row.transmission)}</dd>
        </div>
        <div>
          <dt>利用量の状態</dt>
          <dd>{label(row.usageState)}</dd>
        </div>
        <div>
          <dt>精算</dt>
          <dd>
            {row.settlement === "Unresolved"
              ? "利用確認待ち"
              : label(row.settlement)}
          </dd>
        </div>
        {row.kind !== "Metadata" && (
          <>
            <div>
              <dt>合計の出所</dt>
              <dd>{label(row.totalSource)}</dd>
            </div>
            <div>
              <dt>入力</dt>
              <dd>
                {quantity(row.input)}
                {row.inputSource && " · " + label(row.inputSource)}
              </dd>
            </div>
            <div>
              <dt>出力</dt>
              <dd>
                {quantity(row.output)}
                {row.outputSource && " · " + label(row.outputSource)}
              </dd>
            </div>
            <div>
              <dt>キャッシュ済み入力（内数）</dt>
              <dd>{quantity(row.cachedInput)}</dd>
            </div>
            <div>
              <dt>推論出力（内数）</dt>
              <dd>{quantity(row.reasoningOutput)}</dd>
            </div>
          </>
        )}
      </dl>
    </details>
  );
}

function HistoryChart({ points }: { points: UsageHistoryPoint[] }) {
  const title = useId();
  return (
    <section aria-labelledby={title} className="reported-usage-chart">
      <h4 id={title}>記録トークンの累積</h4>
      {points.length ? (
        <HistoryPlot points={points} />
      ) : (
        <p>グラフに表示できる値がありません。</p>
      )}
    </section>
  );
}

const plotWidth = 640;
const plotHeight = 180;
const margin = 12;

function HistoryPlot({ points }: { points: UsageHistoryPoint[] }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const [selected, select] = useState<number | null>(null);
  const last = points.length - 1;
  const index = Math.min(last, selected ?? last);
  const point = points[index];
  const detail =
    usageUtc(point.acceptedMs) +
    " · 判明分 " +
    quantity(point.known) +
    " · 報告・明細確認分 " +
    quantity(point.confirmed);
  const start = BigInt(points[0].acceptedMs);
  const span = BigInt(points[last].acceptedMs) - start;
  const x = (sample: UsageHistoryPoint) =>
    margin +
    (Number(((BigInt(sample.acceptedMs) - start) * 10000n) / span) / 10000) *
      (plotWidth - 2 * margin);

  useLayoutEffect(() => {
    const drawing = canvas.current;
    const ctx = drawing?.getContext("2d");
    if (!drawing || !ctx) return;
    const colors = window.matchMedia("(forced-colors: active)");
    const draw = () => {
      const ceiling = BigInt(points[last].known) || 1n;
      const y = (value: string) =>
        plotHeight -
        margin -
        (Number((BigInt(value) * 10000n) / ceiling) / 10000) *
          (plotHeight - 2 * margin);
      ctx.clearRect(0, 0, plotWidth, plotHeight);
      ctx.strokeStyle = colors.matches
        ? "CanvasText"
        : getComputedStyle(drawing).color;
      ctx.lineWidth = 1;
      ctx.setLineDash([]);
      ctx.beginPath();
      ctx.moveTo(margin, margin);
      ctx.lineTo(margin, plotHeight - margin);
      ctx.lineTo(plotWidth - margin, plotHeight - margin);
      ctx.stroke();
      for (const series of ["known", "confirmed"] as const) {
        ctx.lineWidth = series === "known" ? 4 : 2;
        ctx.setLineDash(series === "known" ? [] : [7, 5]);
        ctx.beginPath();
        points.forEach((sample, i) => {
          if (i) ctx.lineTo(x(sample), y(sample[series]));
          else ctx.moveTo(x(sample), y(sample[series]));
        });
        ctx.stroke();
      }
      ctx.setLineDash([]);
      ctx.beginPath();
      ctx.arc(x(point), y(point.known), 6, 0, Math.PI * 2);
      ctx.stroke();
    };
    draw();
    colors.addEventListener("change", draw);
    return () => colors.removeEventListener("change", draw);
  }, [points, point, last, span, start]);

  function choose(event: PointerEvent<HTMLCanvasElement>) {
    const bounds = event.currentTarget.getBoundingClientRect();
    const at = ((event.clientX - bounds.left) / bounds.width) * plotWidth;
    const closest = points.reduceRight(
      (best, sample, i) =>
        Math.abs(x(sample) - at) < Math.abs(x(points[best]) - at) ? i : best,
      last,
    );
    select(closest);
  }

  return (
    <>
      <p>
        照会時点の判明分を受付UTC順に表示します。実線は判明分、破線は接続先報告と明細確認分です。欠測と未確定は件数で表示しています。
      </p>
      <canvas
        ref={canvas}
        width={plotWidth}
        height={plotHeight}
        onPointerDown={choose}
        aria-hidden="true"
      />
      <p className="reported-usage-axis">
        <span>{usageUtc(points[0].acceptedMs)}</span>
        <span>{usageUtc(points[last].acceptedMs)}</span>
      </p>
      <label>
        グラフの時点
        <input
          type="range"
          min={0}
          max={last}
          value={index}
          aria-valuetext={detail}
          onChange={(event) => select(event.target.valueAsNumber)}
        />
      </label>
      <p>{detail}</p>
    </>
  );
}
