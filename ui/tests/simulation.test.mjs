import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { SimulationPanel } from "../../.test-build/SimulationPanel.js";

test("accepted themes appear in the chat as themes before a turn and published themes keep that style", () => {
  const html = renderToStaticMarkup(
    React.createElement(SimulationPanel, {
      snapshot: {
        lifecycle: "Stopped",
        runIntent: false,
        turnNumber: 0,
        waitingMillis: null,
        allowedControls: ["start"],
        agents: [],
        timeline: [],
        themeNotices: [
          { id: "receipt", text: "<img src=x onerror=alert(1)>花の話" },
        ],
      },
      busy: false,
      onControl: async () => true,
      onTheme: async () => true,
    }),
  );
  assert.match(html, /class="theme-message"/);
  assert.match(html, /テーマを届けました/);
  assert.match(html, /&lt;img/);
  assert.doesNotMatch(html, /<img|まだ出来事はありません/);
  const published = renderToStaticMarkup(
    React.createElement(SimulationPanel, {
      snapshot: {
        lifecycle: "Stopped",
        runIntent: false,
        turnNumber: 1,
        waitingMillis: null,
        allowedControls: ["start"],
        agents: [],
        themeNotices: [],
        timeline: [
          {
            sequence: 1,
            turnNumber: 1,
            kind: "ThemeIntroduced",
            text: "テーマ: 花",
            speaker: null,
          },
        ],
      },
      busy: false,
      onControl: async () => true,
      onTheme: async () => true,
    }),
  );
  assert.match(published, /class="theme-message"/);
});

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
  assert.match(html, /すぐにチャット欄へ表示/);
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

test("disabled start explains missing preparation beside the controls and offers settings", () => {
  const html = renderToStaticMarkup(
    React.createElement(SimulationPanel, {
      snapshot: {
        lifecycle: "Stopped",
        turnNumber: 0,
        waitingMillis: null,
        allowedControls: [],
        agents: [],
        timeline: [],
        playBlocker: "PreparationRequired",
      },
      busy: false,
      inferenceEnabled: true,
      setupIssues: [
        { code: "ModelMissing", target: "residents", agentName: "アリス" },
      ],
      onNavigate: () => {},
      onControl: async () => true,
      onTheme: async () => true,
    }),
  );
  const toolbar = html.slice(html.indexOf('class="observer-toolbar"'));
  assert.match(toolbar, /アリス：利用するモデルを住人に選んでください/);
  assert.match(toolbar, /準備を確認/);
  assert.match(toolbar, /住人を設定/);
  assert.match(toolbar, /aria-describedby="[^"]+"/);
});

test("every disabled primary control explains busy, guards and transitional states", () => {
  for (const [blocker, text] of [
    ["AccountingReviewRequired", /予算画面の利用明細/],
    ["Transitioning", /処理が終わるまで/],
    ["ContinuousUnavailable", /このバージョン/],
    [null, /状態を確認できません/],
  ]) {
    const html = renderToStaticMarkup(
      React.createElement(SimulationPanel, {
        snapshot: {
          lifecycle: "Stopped",
          turnNumber: 0,
          waitingMillis: null,
          allowedControls: [],
          agents: [],
          timeline: [],
          playBlocker: blocker,
        },
        busy: false,
        inferenceEnabled: true,
        setupIssues: [],
        onNavigate: () => {},
        onControl: async () => true,
        onTheme: async () => true,
      }),
    );
    assert.match(html.slice(html.indexOf('class="observer-toolbar"')), text);
  }
  const html = renderToStaticMarkup(
    React.createElement(SimulationPanel, {
      snapshot: {
        lifecycle: "Stopped",
        turnNumber: 0,
        waitingMillis: null,
        allowedControls: ["start"],
        agents: [],
        timeline: [],
      },
      busy: true,
      onControl: async () => true,
      onTheme: async () => true,
    }),
  );
  assert.match(html, /操作の完了を待っています/);
});

test("a ready start has no stale warning or preparation dialog", () => {
  const html = renderToStaticMarkup(
    React.createElement(SimulationPanel, {
      snapshot: {
        lifecycle: "Stopped",
        turnNumber: 0,
        waitingMillis: null,
        allowedControls: ["start"],
        agents: [],
        timeline: [],
        playBlocker: null,
      },
      busy: false,
      setupIssues: [],
      onNavigate: () => {},
      onControl: async () => true,
      onTheme: async () => true,
    }),
  );
  assert.doesNotMatch(
    html,
    /control-guidance|準備を確認|開始できる状態を確認できません/,
  );
  assert.match(html, /class="primary play-button"><span/);
});

test("preparation remains actionable when a snapshot has issues without a reason code", () => {
  const html = renderToStaticMarkup(
    React.createElement(SimulationPanel, {
      snapshot: {
        lifecycle: "Stopped",
        turnNumber: 0,
        waitingMillis: null,
        allowedControls: [],
        agents: [],
        timeline: [],
      },
      busy: false,
      setupIssues: [
        {
          code: "ModelConditionsMissing",
          target: "connections",
          agentName: "アリス",
        },
      ],
      onNavigate: () => {},
      onControl: async () => true,
      onTheme: async () => true,
    }),
  );
  const toolbar = html.slice(html.indexOf('class="observer-toolbar"'));
  assert.match(toolbar, /アリス：モデルの料金・能力を設定してください/);
  assert.match(toolbar, /準備を確認/);
  assert.match(toolbar, /料金・能力を設定/);
});

test("committed public activities stay beside the resident and escape markup", () => {
  const html = renderToStaticMarkup(
    React.createElement(SimulationPanel, {
      snapshot: {
        lifecycle: "Paused",
        turnNumber: 1,
        waitingMillis: null,
        allowedControls: [],
        agents: [
          {
            id: "a",
            name: "アリス",
            energy: 90,
            currentActivity: "本を読んでいる <script>",
          },
        ],
        timeline: [],
      },
      busy: false,
      onControl: async () => true,
      onTheme: async () => true,
    }),
  );
  assert.match(html, /class="resident-activity"/);
  assert.match(html, /本を読んでいる &lt;script&gt;/);
  assert.doesNotMatch(html, /<script>/);
});
