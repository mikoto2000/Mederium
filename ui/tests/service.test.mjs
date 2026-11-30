import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { App } from "../../.test-build/App.js";

test("accepted themes do not add an upper pending banner but rejected themes retain recovery guidance", () => {
  for (const [status, shown] of [
    ["Accepted", false],
    ["Rejected", true],
  ]) {
    const html = renderToStaticMarkup(
      React.createElement(App, {
        service: {},
        initialSnapshot: {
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
          pending: [{ id: "theme", target: "theme:theme", status }],
        },
      }),
    );
    assert.equal(html.includes("直近の保留・確認が必要な操作"), shown);
  }
});
test("native connection operation reports its exclusive wait and disables editing", () => {
  const html = renderToStaticMarkup(
    React.createElement(App, {
      service: {},
      initialSnapshot: {
        catalog: {
          world: null,
          place: null,
          agents: [],
          connections: [],
          profiles: [],
        },
        lifecycle: "Stopped",
        runIntent: false,
        connectionOperationActive: true,
        realInferenceEnabled: false,
        credentialStorageEnabled: false,
        automaticRunEnabled: false,
      },
    }),
  );
  assert.match(html, /接続設定を処理/);
  assert.match(html, /disabled=""/);
});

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
  assert.match(html, /Mederium/);
  assert.match(html, /サンプル/);
  assert.doesNotMatch(html, /会話を始める準備/);
  assert.doesNotMatch(
    html,
    /開発版|Memory Alpha|ローカル保存 ·|明示的な開始まで推論なし/,
  );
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

test("the application opens the mock observation panel when the native service supplies it", () => {
  const catalog = {
    world: {
      id: "w",
      name: "庭",
      markdown: "world",
      revision: 1,
      intervalSeconds: 180,
      memoryTurns: 100,
      compressionPercent: 20,
    },
    place: null,
    agents: [],
    connections: [],
    profiles: [],
  };
  const snapshot = {
    catalog,
    editingCatalog: catalog,
    lifecycle: "Paused",
    runIntent: false,
    realInferenceEnabled: false,
    credentialStorageEnabled: false,
    automaticRunEnabled: false,
    simulation: {
      lifecycle: "Paused",
      runIntent: false,
      turnNumber: 0,
      waitingMillis: null,
      continuousEnabled: false,
      allowedControls: ["stop"],
      agents: [],
      timeline: [],
    },
    memberships: [],
    editingMemberships: [],
    pending: [],
  };
  const html = renderToStaticMarkup(
    React.createElement(App, { service: {}, initialSnapshot: snapshot }),
  );
  assert.doesNotMatch(html, /1ターン進める|開発版|Memory Alpha/);
  assert.match(html, /箱庭の管理/);
  assert.doesNotMatch(html, /本物のAI|実行モード|実LLM接続を利用できます/);
  assert.ok(!html.includes("この段階では会話は生成されません"));
});
