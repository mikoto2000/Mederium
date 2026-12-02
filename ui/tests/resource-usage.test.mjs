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
      worldId: "world",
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
  assert.match(html, /UTC/);
  assert.match(html, /現在の予算期間/);
  assert.match(html, /CSV/);
  assert.doesNotMatch(html, /料金表|円グラフ|agentId|purpose|MEMORY/);
  assert.equal(calls, 0);
});
