import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { TauriResourceAdapter } from "../../.test-build/platform/resourceTauri.js";

test("usage search and export each cross the native port once without a renderer filename", async () => {
  const calls = [];
  const adapter = new TauriResourceAdapter(async (command, args) => {
    calls.push({ command, args });
    return command === "query_usage"
      ? { rows: [], groups: [], rowCount: "0" }
      : false;
  });
  const query = {
    worldId: "world",
    fromMs: "1000",
    toMs: "2000",
    connectionId: null,
    modelId: null,
    page: 0,
    pageSize: 50,
  };
  assert.equal((await adapter.queryUsage(query)).rowCount, "0");
  assert.equal(await adapter.exportUsage(query), false);
  assert.deepEqual(calls, [
    { command: "query_usage", args: query },
    { command: "export_usage", args: query },
  ]);
});
test("usage controls explain historical search separately and never send on render", async () => {
  const { ResourceUsage } = await import("../../.test-build/ResourceUsage.js");
  let calls = 0;
  const html = renderToStaticMarkup(
    React.createElement(ResourceUsage, {
      initialWorldId: "other",
      worlds: [
        { id: "world", name: "庭" },
        { id: "other", name: "別の庭" },
      ],
      service: {
        queryUsage: () => {
          calls++;
        },
        exportUsage: () => {
          calls++;
        },
      },
      busy: false,
    }),
  );
  assert.match(html, /過去の利用量/);
  assert.match(html, /<option value="other" selected="">別の庭<\/option>/);
  assert.match(html, /UTC/);
  assert.match(html, /期間は集計上の区切りです。/);
  assert.doesNotMatch(html, /世界のトークン予算/);
  assert.match(html, /CSV/);
  assert.doesNotMatch(html, /料金表|円グラフ|agentId|purpose|MEMORY/);
  assert.equal(calls, 0);
});

test("the chart requests only the selected world and current period", async () => {
  const calls = [];
  const adapter = new TauriResourceAdapter(async (command, args) => {
    calls.push({ command, args });
    return { consumed: "950" };
  });
  const scope = { worldId: "world", periodId: "current" };
  assert.equal((await adapter.worldUsageChart(scope)).consumed, "950");
  assert.deepEqual(calls, [{ command: "world_usage_chart", args: scope }]);
});

test("chart scales preserve uncapped peaks, finite rates, and exact overrun", async () => {
  const { chartScale, pointDetails } =
    await import("../../.test-build/worldUsageChart.js");
  const points = ["0", "250", "1000", "1250", "950"].map((consumed, atMs) => ({
    consumed,
    atMs,
  }));
  const capped = chartScale(points, "1000");
  assert.deepEqual(capped, { limit: 1000n, maximum: 1250n });
  assert.deepEqual(
    points
      .slice(0, 4)
      .map(({ consumed }) => pointDetails(consumed, capped.limit).rate),
    ["0.00%", "25.00%", "100.00%", "125.00%"],
  );
  assert.equal(pointDetails("1250", capped.limit).overrun, "250");
  assert.equal(pointDetails("1250", 500n).rate, "250.00%");
  assert.equal(chartScale(points, null).maximum, 1250n);
  assert.equal(
    chartScale([...points.slice(0, 4), { atMs: 5, consumed: "0" }], null)
      .maximum,
    1250n,
  );
  assert.equal(chartScale([{ atMs: 0, consumed: "0" }], null).maximum, 1n);
  assert.deepEqual(chartScale(points, "0"), { limit: null, maximum: 1250n });
  const precise = pointDetails("9007199254740994", 9007199254740993n);
  assert.deepEqual(precise, {
    quantity: "9,007,199,254,740,994",
    rate: "100.00%",
    overrun: "1",
  });
});

test("chart requests are serialized across remounts and a failed read releases the next world", async () => {
  let fail;
  let started;
  const firstStarted = new Promise((resolve) => {
    started = resolve;
  });
  const calls = [];
  const adapter = new TauriResourceAdapter(async (_command, { worldId }) => {
    calls.push(worldId);
    if (worldId === "one") {
      started();
      return new Promise((_, reject) => {
        fail = reject;
      });
    }
    return { worldId };
  });
  const first = adapter.worldUsageChart({ worldId: "one", periodId: "p1" });
  const second = adapter.worldUsageChart({ worldId: "two", periodId: "p2" });
  await firstStarted;
  assert.deepEqual(calls, ["one"]);
  fail(new Error("synthetic"));
  await assert.rejects(first, /synthetic/);
  assert.equal((await second).worldId, "two");
  assert.deepEqual(calls, ["one", "two"]);
});
