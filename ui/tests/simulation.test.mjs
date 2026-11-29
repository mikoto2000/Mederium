import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { SimulationPanel } from "../../.test-build/SimulationPanel.js";

test("native observation exposes public participants and transmission, keeping budget details in management", () => {
  const html = renderToStaticMarkup(
    React.createElement(SimulationPanel, {
      snapshot: {
        inferenceMode: { mode: "Native", revision: 1 },
        pauseReason: "NativePreflightUnavailable",
        lifecycle: "Paused",
        runIntent: false,
        turnNumber: 0,
        waitingMillis: null,
        continuousEnabled: false,
        allowedControls: [],
        timeline: [],
        agents: [
          {
            id: "a",
            name: "Alice",
            energy: 70,
            remainingRequests: 0,
            activity: "待機",
            nativeActivity: {
              unit: "money",
              available: "9007199.254740993",
              held: "0.000000003",
              unknown: "0.000000001",
            },
          },
        ],
      },
      busy: false,
      onControl: async () => true,
      onTheme: async () => true,
    }),
  );
  assert.match(html, /入力サイズ/);
  assert.match(html, /入力サイズ/);
  assert.doesNotMatch(html, /9007199\.254740993/);
  assert.doesNotMatch(html, /0\.000000001/);
  assert.doesNotMatch(html, /モック|外部への推論送信は行いません/);
});

test("observation identifies mock responses, finite requests, silence and closed continuous controls", () => {
  const html = renderToStaticMarkup(
    React.createElement(SimulationPanel, {
      snapshot: {
        lifecycle: "Paused",
        runIntent: false,
        turnNumber: 2,
        waitingMillis: null,
        continuousEnabled: false,
        allowedControls: ["step", "stop"],
        agents: [
          {
            id: "a",
            name: "Alice",
            energy: 98,
            remainingRequests: 98,
            grantedRequests: 100,
            consumedRequests: 1,
            heldRequests: 1,
            unknownRequests: 1,
            activity: "待機",
          },
        ],
        timeline: [
          {
            sequence: 1,
            turnNumber: 2,
            kind: "SilenceRecorded",
            text: "場は静かだった。",
            speaker: null,
          },
        ],
      },
      busy: false,
      onControl: async () => true,
      onTheme: async () => true,
    }),
  );
  assert.doesNotMatch(html, /モック/);
  assert.doesNotMatch(html, /本物のAI/);
  assert.doesNotMatch(html, /残り98リクエスト/);
  assert.doesNotMatch(html, /不明1リクエスト/);
  assert.match(html, /沈黙/);
  assert.match(html, /<meter[^>]+aria-label="Aliceの元気"/);
  assert.match(html, /<button[^>]*disabled=""[^>]*>[\s\S]*?再開<\/button>/);
  assert.doesNotMatch(html, /1ターン進める|安全性の確認中/);
  assert.match(html, /次の会話で公開/);
  assert.match(html, /aria-label="話題の種を届ける"/);
  assert.match(html, /<dialog(?=[^>]*aria-labelledby="theme-title")[^>]*>/);
  assert.doesNotMatch(html, /simulation-sidebar/);
});

test("published text is escaped and cannot become a script or image handler", () => {
  const html = renderToStaticMarkup(
    React.createElement(SimulationPanel, {
      snapshot: {
        lifecycle: "Paused",
        runIntent: false,
        turnNumber: 1,
        waitingMillis: null,
        continuousEnabled: false,
        allowedControls: [],
        agents: [],
        timeline: [
          {
            sequence: 1,
            turnNumber: 1,
            kind: "UtterancePublished",
            speaker: "<script>alert(1)</script>",
            text: "<img src=x onerror=alert(1)>",
          },
        ],
      },
      busy: false,
      onControl: async () => true,
      onTheme: async () => true,
    }),
  );
  assert.ok(!html.includes("<script>alert"));
  assert.ok(!html.includes("<img src=x"));
});
