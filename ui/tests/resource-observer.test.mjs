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
          turnNumber: 2,
          kind: "UtterancePublished",
          text: "こんにちは",
          speaker: "アリス",
          speakerId: "a",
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
  assert.match(html, /雨上がり/);
  assert.match(html, /envelope-button/);
  assert.doesNotMatch(
    html,
    /待機中の住人|PRIVATE|Requests|ナノドル|activityKind/,
  );
  assert.deepEqual(calls, []);
});

test("resource observation aggregates only consecutive normal silence and offers direct care and budget settings", () => {
  let calls = 0;
  const quiet = (sequence, turnNumber) => ({
    sequence,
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
  assert.match(html, /世界の予算/);
  assert.match(html, /9007199254740000/);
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
