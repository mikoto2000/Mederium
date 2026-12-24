import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import type { PointerEvent } from "react";
import type {
  ResourceApplicationService,
  WorldTokens,
  WorldUsageChart,
  WorldUsageSeries,
} from "./resourceApplication.js";
import { usageUtc } from "./ResourceUsage.js";
import { chartScale, pointDetails, tokenQuantity } from "./worldUsageChart.js";

const interval = 10_000;

type ChartSample = { chart: WorldUsageChart | null };

export function WorldUsageHistory({
  tokens,
  service,
}: {
  tokens: WorldTokens;
  service: ResourceApplicationService;
}) {
  const { worldId, periodId, revision } = tokens;
  const [sample, setSample] = useState<ChartSample | null>(null);
  const [retry, setRetry] = useState(0);
  const [wake, setWake] = useState(0);
  const scope = useRef<object | null>(null);
  const inFlight = useRef(false);
  const last = useRef<{
    scope: object;
    retry: number;
    at: number;
    failed: boolean;
    consumed: string;
  } | null>(null);

  useLayoutEffect(() => {
    scope.current = {};
    setSample(null);
    return () => {
      scope.current = null;
    };
  }, [worldId, periodId, revision, service]);

  useEffect(() => {
    const refresh = () => setWake((value) => value + 1);
    document.addEventListener("visibilitychange", refresh);
    return () => document.removeEventListener("visibilitychange", refresh);
  }, []);

  useEffect(() => {
    const issued = scope.current;
    if (!issued || document.hidden || inFlight.current) return;
    const at = performance.now();
    if (
      last.current?.scope === issued &&
      last.current.retry === retry &&
      ((last.current.failed && last.current.consumed === tokens.consumed) ||
        at - last.current.at < interval)
    )
      return;
    inFlight.current = true;
    const request = {
      scope: issued,
      retry,
      at,
      failed: false,
      consumed: tokens.consumed,
    };
    last.current = request;
    void (async () => {
      try {
        const chart = await service.worldUsageChart({ worldId, periodId });
        if (scope.current !== issued) return;
        if (
          chart.worldId !== worldId ||
          chart.periodId !== periodId ||
          chart.revision !== revision
        ) {
          setSample(null);
          return;
        }
        request.failed = chart.series === null;
        setSample({ chart });
      } catch {
        if (scope.current === issued) {
          request.failed = true;
          setSample({ chart: null });
        }
      } finally {
        inFlight.current = false;
        if (scope.current) setWake((value) => value + 1);
      }
    })();
  }, [tokens, worldId, periodId, revision, service, retry, wake]);

  const chart = sample?.chart;
  const matches =
    chart &&
    chart.worldId === worldId &&
    chart.periodId === periodId &&
    chart.revision === revision &&
    chart.limit === tokens.limit &&
    chart.consumed === tokens.consumed;
  const failed =
    sample && (chart === null || (matches && chart.series === null));
  const series = matches ? chart.series : null;
  // Keep the control mounted while waiting for a series matching the summary.
  // A retained series supplies the control's position only.
  const [previous, setPrevious] = useState<{
    worldId: string;
    periodId: string;
    series: WorldUsageSeries;
  } | null>(null);
  useLayoutEffect(() => {
    if (series) setPrevious({ worldId, periodId, series });
  }, [worldId, periodId, series]);
  const controlSeries =
    series ??
    (previous && previous.worldId === worldId && previous.periodId === periodId
      ? previous.series
      : null);
  const heading = useId();
  return (
    <section className="world-usage-history" aria-labelledby={heading}>
      <h4 id={heading}>現在期間の累積消費量</h4>
      {failed ? (
        <>
          <p>グラフを取得できませんでした。</p>
          <button
            type="button"
            onClick={() => {
              setSample(null);
              setRetry((value) => value + 1);
            }}
          >
            グラフを再取得
          </button>
        </>
      ) : !series ? (
        <p>グラフを読み込み中です。</p>
      ) : null}
      {controlSeries && (
        <WorldUsagePlot
          key={JSON.stringify([worldId, periodId])}
          series={controlSeries}
          configuredLimit={tokens.limit}
          unavailableMessage={
            series
              ? null
              : failed
                ? "グラフを取得できませんでした。"
                : "グラフを更新中です。"
          }
        />
      )}
      {matches && chart.pending && (
        <p>未確定・計上待ちの利用は含まれません。</p>
      )}
    </section>
  );
}

const rangeKeys = new Set([
  "ArrowLeft",
  "ArrowRight",
  "ArrowUp",
  "ArrowDown",
  "Home",
  "End",
  "PageUp",
  "PageDown",
]);

const axisTime = new Intl.DateTimeFormat("ja-JP", {
  timeZone: "UTC",
  month: "numeric",
  day: "numeric",
  hour: "2-digit",
  minute: "2-digit",
});

// An identical time can contain the baseline and the first settlement.
function nearestPoint({ points }: WorldUsageSeries, time: number): number {
  let nearest = points.length - 1;
  for (let i = points.length - 2; i >= 0; i--) {
    if (Math.abs(points[i].atMs - time) < Math.abs(points[nearest].atMs - time))
      nearest = i;
  }
  return nearest;
}

function WorldUsagePlot({
  series,
  configuredLimit,
  unavailableMessage,
}: {
  series: WorldUsageSeries;
  configuredLimit: string | null;
  unavailableMessage: string | null;
}) {
  const { points, intervalMs } = series;
  const canvas = useRef<HTMLCanvasElement>(null);
  const help = useId();
  const first = points[0];
  const last = points[points.length - 1];
  const span = last.atMs - first.atMs;
  const { limit, maximum } = chartScale(points, configuredLimit);
  // The index distinguishes the opening zero and an immediate settlement.
  const [cursor, setCursor] = useState<{
    series: WorldUsageSeries;
    index: number;
  } | null>(null);
  const previousPoint = cursor?.series.points[cursor.index];
  const samePoint = previousPoint
    ? points.findIndex(
        (p) =>
          p.atMs === previousPoint.atMs &&
          p.consumed === previousPoint.consumed,
      )
    : -1;
  const selected =
    cursor?.series === series
      ? cursor.index
      : samePoint >= 0
        ? samePoint
        : previousPoint
          ? nearestPoint(series, previousPoint.atMs)
          : points.length - 1;
  const showSeries = unavailableMessage === null;
  const canSelect = showSeries && points.length > 1;
  const point = points[selected];
  const selectedDetails = pointDetails(point.consumed, limit);
  const top = pointDetails(maximum.toString(), limit);
  const onlyZero =
    limit === null && maximum === 1n && points.every((p) => p.consumed === "0");

  function choose(index: number) {
    if (canSelect) setCursor({ series, index });
  }

  function chooseAt(event: PointerEvent<HTMLCanvasElement>) {
    const box = event.currentTarget.getBoundingClientRect();
    const fraction = Math.min(
      1,
      Math.max(0, (event.clientX - box.left - 6) / Math.max(1, box.width - 12)),
    );
    const time = first.atMs + fraction * span;
    choose(nearestPoint(series, time));
  }

  useLayoutEffect(() => {
    const surface = canvas.current;
    const context = surface?.getContext("2d");
    if (!surface || !context) return;
    function draw() {
      if (!surface || !context) return;
      const style = getComputedStyle(surface);
      const bounds = surface.getBoundingClientRect();
      const ratio = window.devicePixelRatio || 1;
      surface.width = Math.max(1, Math.round(bounds.width * ratio));
      surface.height = Math.max(1, Math.round(bounds.height * ratio));
      context.setTransform(ratio, 0, 0, ratio, 0, 0);
      const margin = 6;
      const width = Math.max(1, bounds.width - 2 * margin);
      const height = Math.max(1, bounds.height - 2 * margin);
      const x = (atMs: number) =>
        margin + (span === 0 ? width : ((atMs - first.atMs) / span) * width);
      const y = (quantity: bigint) =>
        margin +
        height -
        Number((quantity * BigInt(Math.round(height * 256))) / maximum) / 256;

      context.strokeStyle = style.color;
      context.fillStyle = style.color;
      context.lineWidth = 1;
      context.beginPath();
      context.moveTo(margin, margin);
      context.lineTo(margin, margin + height);
      context.lineTo(margin + width, margin + height);
      context.stroke();

      if (limit !== null) {
        context.setLineDash([6, 4]);
        context.beginPath();
        context.moveTo(margin, y(limit));
        context.lineTo(margin + width, y(limit));
        context.stroke();
        context.setLineDash([]);
      }
      context.lineWidth = 2.5;
      context.beginPath();
      context.moveTo(margin, y(BigInt(first.consumed)));
      let previous = first;
      for (const value of points) {
        context.lineTo(x(value.atMs), y(BigInt(previous.consumed)));
        context.lineTo(x(value.atMs), y(BigInt(value.consumed)));
        previous = value;
      }
      context.stroke();

      context.beginPath();
      context.arc(x(point.atMs), y(BigInt(point.consumed)), 4, 0, Math.PI * 2);
      context.fill();
    }
    draw();
    const resize = new ResizeObserver(draw);
    resize.observe(surface);
    const contrast = matchMedia("(forced-colors: active)");
    contrast.addEventListener("change", draw);
    const theme = matchMedia("(prefers-color-scheme: dark)");
    theme.addEventListener("change", draw);
    return () => {
      resize.disconnect();
      contrast.removeEventListener("change", draw);
      theme.removeEventListener("change", draw);
    };
  }, [showSeries, points, span, first, point, maximum, limit]);

  return (
    <>
      {showSeries && (
        <>
          <p id={help}>
            {limit !== null
              ? "現在の上限 " +
                tokenQuantity.format(limit) +
                " トークンを 100% として表示します。"
              : configuredLimit === "0"
                ? "上限が 0 のため消費率を表示できません。"
                : "上限なし。確定したトークン量を表示します。"}{" "}
            {intervalMs === null
              ? "確定時刻ごとの値（秒単位）。"
              : tokenQuantity.format(intervalMs / 1000) +
                " 秒ごとの代表点（最初・最後・最小・最大）。"}
            {" 横ばいは確定消費量に変化がない区間です。"}
          </p>
          <ul className="world-usage-legend" aria-label="グラフの凡例">
            <li>実線　確定消費量</li>
            {limit !== null && <li>破線　現在の上限（100%）</li>}
          </ul>
          <figure className="world-usage-figure" aria-describedby={help}>
            <div className="world-usage-axis">
              <span>{limit === null ? "トークン" : "消費率"}</span>
              <span>{onlyZero ? "" : (top.rate ?? top.quantity)}</span>
            </div>
            <canvas
              ref={canvas}
              aria-hidden="true"
              onPointerMove={(event) => {
                if (event.pointerType === "mouse") chooseAt(event);
              }}
              onPointerDown={(event) => {
                if (event.pointerType !== "mouse") chooseAt(event);
              }}
            />
            <div className="world-usage-axis">
              <span>{limit === null ? "0" : "0%"}</span>
            </div>
            <div className="world-usage-axis">
              <time dateTime={usageUtc(String(first.atMs))}>
                {axisTime.format(first.atMs)}
              </time>
              <span>UTC</span>
              <time dateTime={usageUtc(String(last.atMs))}>
                {axisTime.format(last.atMs)}
              </time>
            </div>
          </figure>
        </>
      )}
      <label className="world-usage-selection">
        グラフの時点
        <input
          type="range"
          min={0}
          max={Math.max(1, points.length - 1)}
          value={selected}
          aria-disabled={!canSelect || undefined}
          aria-describedby={showSeries ? help : undefined}
          aria-valuetext={
            unavailableMessage ??
            usageUtc(String(point.atMs)) +
              "、" +
              selectedDetails.quantity +
              " トークン" +
              (selectedDetails.rate ? "、" + selectedDetails.rate : "")
          }
          onChange={(event) => choose(event.currentTarget.valueAsNumber)}
          onPointerDown={(event) => {
            if (!canSelect) event.preventDefault();
          }}
          onKeyDown={(event) => {
            if (!canSelect && rangeKeys.has(event.key)) event.preventDefault();
          }}
        />
      </label>
      {showSeries && (
        <p className="world-usage-point">
          <time dateTime={usageUtc(String(point.atMs))}>
            {usageUtc(String(point.atMs))}
          </time>
          {" · "}
          {selectedDetails.quantity} トークン
          {selectedDetails.rate && " · " + selectedDetails.rate}
          {selectedDetails.overrun &&
            " · 超過 " + selectedDetails.overrun + " トークン"}
        </p>
      )}
    </>
  );
}
