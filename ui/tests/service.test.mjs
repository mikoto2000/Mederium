import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { App } from "../../.test-build/App.js";

test("foundation UI identifies disabled real inference and offers sample setup", () => {
  const snapshot = {
    catalog: {
      world: null,
      place: null,
      agents: [],
      connections: [],
      profiles: [],
    },
    lifecycle: "Stopped",
    runIntent: false,
    realInferenceEnabled: false,
    credentialStorageEnabled: false,
    automaticRunEnabled: false,
  };
  const html = renderToStaticMarkup(
    React.createElement(App, { service: {}, initialSnapshot: snapshot }),
  );
  assert.match(html, /壁になって推しを愛でる/);
  assert.match(html, /サンプル/);
  assert.match(html, /実LLM.*未解放/);
});

test("user markdown is rendered as text and cannot install event handlers", () => {
  const snapshot = {
    catalog: {
      world: {
        id: "w",
        name: "<script>alert(1)</script>",
        markdown: "<img src=x onerror=alert(1)>",
        revision: 1,
        intervalSeconds: 180,
        memoryTurns: 100,
        compressionPercent: 20,
      },
      place: null,
      agents: [],
      connections: [],
      profiles: [],
    },
    lifecycle: "Paused",
    runIntent: false,
    realInferenceEnabled: false,
    credentialStorageEnabled: false,
    automaticRunEnabled: false,
  };
  const html = renderToStaticMarkup(
    React.createElement(App, { service: {}, initialSnapshot: snapshot }),
  );
  assert.ok(!html.includes("<script>alert"));
  assert.ok(!html.includes("<img src=x"));
});
