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
