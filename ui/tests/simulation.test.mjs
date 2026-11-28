import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { SimulationPanel } from "../../.test-build/SimulationPanel.js";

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
  assert.match(html, /モック/);
  assert.match(html, /本物のAI/);
  assert.match(html, /残り98リクエスト/);
  assert.match(html, /不明1リクエスト/);
  assert.match(html, /沈黙/);
  assert.match(html, /<button[^>]*disabled=""[^>]*>開始<\/button>/);
  assert.match(html, /1ターン進める（モック）/);
  assert.match(html, /次のターンで公開/);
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
