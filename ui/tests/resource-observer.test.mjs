import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import {
  ResourceObserver,
  ResourceGauge,
} from "../../.test-build/ResourceObserver.js";
const render = (component, props) =>
  renderToStaticMarkup(React.createElement(component, props));
test("resource gauge exposes native qualitative labels and reserves ratios for CSS", () => {
  const html = render(ResourceGauge, {
    name: "アリス",
    gauge: { ratio: 0.625, label: "普段どおり" },
  });
  assert.match(html, /アリスの元気: 普段どおり/);
  assert.match(html, /scaleX\(0.625\)/);
  assert.doesNotMatch(
    html,
    /aria-value|value=|data-|%|capacity|staminaLevel|activityKind/,
  );
  const pending = render(ResourceGauge, {
    name: "アリス",
    gauge: { ratio: null, label: "準備待ち" },
  });
  assert.match(pending, /準備待ち/);
  assert.doesNotMatch(pending, /scaleX|<meter|value=/);
});
test("resource observation renders only supplied public events without starting work", () => {
  const calls = [];
  const html = render(ResourceObserver, {
    snapshot: {
      lifecycle: "Dormant",
      settings: { worldTokens: null },
      realInferenceEnabled: false,
      catalog: {
        agents: [
          { id: "a", name: "アリス" },
          { id: "b", name: "待機中の住人" },
        ],
      },
      residents: [
        {
          id: "a",
          gauge: { ratio: 0.5, label: "普段どおり" },
          activity: "庭を眺める",
        },
      ],
      memberships: [
        { agentId: "a", present: true },
        { agentId: "b", present: false },
      ],
      timeline: [
        {
          sequence: 1,
          sequenceKey: "1",
          turnNumber: 2,
          kind: "UtterancePublished",
          text: "こんにちは",
          speaker: "アリス",
          speakerId: "a",
        },
        {
          sequence: 2,
          sequenceKey: "2",
          turnNumber: 2,
          kind: "SceneIntroduced",
          text: "庭に霧が流れこんだ。",
          speaker: null,
          speakerId: null,
        },
      ],
      themes: [{ id: "t", text: "雨上がり" }],
    },
    busy: false,
    onControl: (...a) => calls.push(a),
    onTheme: (...a) => calls.push(a),
  });
  assert.match(html, /庭を眺める/);
  assert.match(html, /こんにちは/);
  assert.match(html, /ターン 2 · 情景/);
  assert.match(html, /庭に霧が流れこんだ。/);
  assert.match(html, /雨上がり/);
  assert.match(html, /envelope-button/);
  assert.doesNotMatch(
    html,
    /待機中の住人|PRIVATE|Requests|ナノドル|activityKind/,
  );
  assert.deepEqual(calls, []);
});

test("resource observation aggregates only consecutive normal silence and offers direct care without budget settings", () => {
  let calls = 0;
  const quiet = (sequence, turnNumber) => ({
    sequence,
    sequenceKey: String(sequence),
    turnNumber,
    kind: "SilenceRecorded",
    text: "場は静かだった。",
    speaker: null,
    speakerId: null,
  });
  const html = render(ResourceObserver, {
    snapshot: {
      lifecycle: "Dormant",
      runIntent: true,
      realInferenceEnabled: false,
      catalog: { world: { id: "world" }, agents: [] },
      residents: [],
      memberships: [],
      themes: [],
      settings: {
        worldTokens: {
          mode: "Capped",
          available: "9007199254740000",
          limit: "9007199254740993",
          consumed: "993",
          held: "0",
          admissionBlocked: false,
        },
      },
      timeline: [
        quiet(1, 1),
        quiet(2, 2),
        quiet(3, 4),
        quiet(4, 5),
        {
          sequence: 5,
          sequenceKey: "5",
          turnNumber: 5,
          kind: "ThemeIntroduced",
          text: "庭の雨",
          speaker: null,
        },
        quiet(6, 6),
      ],
    },
    busy: false,
    onControl: () => {
      calls++;
    },
    onTheme: () => {
      calls++;
    },
    onCare: () => {
      calls++;
    },
    onManage: () => {
      calls++;
    },
  });
  assert.match(html, /ターン 1〜2/);
  assert.match(html, /ターン 4〜5/);
  assert.equal((html.match(/場は静かだった。/g) ?? []).length, 3);
  assert.match(html, /休眠/);
  // Issue #340: the world budget display and settings entry are removed.
  assert.doesNotMatch(html, /世界の予算|9007199254740000|世界の残量/);
  assert.match(html, /お手入れ/);
  assert.doesNotMatch(html, /<dialog[^>]*>(?:(?!<\/dialog>).)*お手入れ/s);
  assert.equal(calls, 0);
});

test("turn timing shows the native wait or active phase in the observation status", () => {
  const snapshot = {
    lifecycle: "Running",
    runIntent: true,
    realInferenceEnabled: true,
    catalog: { agents: [] },
    memberships: [],
    residents: [],
    timeline: [],
    themes: [],
    settings: {},
  };
  const view = (turnTiming) =>
    render(ResourceObserver, { snapshot: { ...snapshot, turnTiming } });
  assert.match(
    view({ kind: "waiting", remainingMs: 133001 }),
    /次のターンまで 02:14/,
  );
  assert.match(
    view({ kind: "waiting", remainingMs: 6001000 }),
    /次のターンまで 100:01/,
  );
  assert.match(view({ kind: "processing" }), /ターン進行中/);
  assert.doesNotMatch(view(null), /次のターンまで|ターン進行中/);
});

test("a turn error exposes the participant model check even when all residents are ready", () => {
  const profiles = [
    { id: "one", connectionId: "a", modelId: "same" },
    { id: "two", connectionId: "b", modelId: "same" },
    { id: "unused", connectionId: "b", modelId: "unused" },
  ];
  const snapshot = {
    lifecycle: "Paused",
    runIntent: false,
    realInferenceEnabled: true,
    lastError: "GateClosed",
    catalog: {
      agents: [
        { id: "first", name: "First", modelProfileId: "one" },
        { id: "second", name: "Second", modelProfileId: "one" },
        { id: "third", name: "Third", modelProfileId: "two" },
        { id: "away", name: "Away", modelProfileId: "unused" },
      ],
      profiles,
      connections: [
        { id: "a", name: "Local A" },
        { id: "b", name: "Local B" },
      ],
    },
    settings: {
      tokenModels: profiles.map((profile) => ({ profileId: profile.id })),
    },
    startPreparation: [],
    residentPreparation: [],
    memberships: ["first", "second", "third", "away"].map((agentId) => ({
      agentId,
      present: agentId !== "away",
    })),
    residents: [],
    timeline: [],
    themes: [],
  };
  const view = (changes = {}) =>
    render(ResourceObserver, {
      snapshot: { ...snapshot, ...changes },
      renderResponseCheck: (profile) =>
        React.createElement("span", null, "check:" + profile.id),
    });
  const multiple = view();
  assert.match(multiple, /check:one/);
  assert.equal(multiple.match(/check:one/g)?.length, 1);
  assert.match(multiple, /check:two/);
  assert.match(multiple, /Local A \/ same/);
  assert.match(multiple, /Local B \/ same/);
  assert.doesNotMatch(multiple, /check:unused/);

  const single = view({ memberships: snapshot.memberships.slice(0, 2) });
  assert.match(single, /check:one/);
  assert.doesNotMatch(single, /check:two/);
  for (const changes of [
    { lastError: null },
    { runIntent: true },
    { lifecycle: "Running" },
    { realInferenceEnabled: false },
  ]) {
    assert.doesNotMatch(view(changes), /check:/);
  }
});

test("paused observation explains stale memory recovery for participating residents", () => {
  const html = render(ResourceObserver, {
    snapshot: {
      lifecycle: "Paused",
      runIntent: false,
      lastError: "Conflict",
      realInferenceEnabled: true,
      settings: { worldTokens: null },
      catalog: { agents: [{ id: "a", name: "アリス" }], profiles: [] },
      residents: [],
      memberships: [{ agentId: "a", present: true }],
      memoryNotices: [
        {
          agentId: "a",
          jobId: "private-job-id",
          status: "ResultMissing",
          recovery: "SettingsChanged",
        },
        {
          agentId: "other",
          jobId: "not-present",
          status: "ResultMissing",
          recovery: "SettingsChanged",
        },
      ],
      timeline: [],
      themes: [],
    },
    busy: false,
  });
  assert.match(html, /アリスの記憶整理の復旧が必要です/);
  assert.match(html, /現在の設定で整理方針を確認/);
  assert.match(html, /記憶整理の復旧へ/);
  assert.match(html, /play-button" disabled=""/);
  assert.doesNotMatch(html, /private-job-id|not-present/);
});
