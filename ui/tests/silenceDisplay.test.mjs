import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { ResourceObserver } from "../../.test-build/ResourceObserver.js";

const event = (
  sequence,
  turnNumber,
  kind = "SilenceRecorded",
  text = "場は静かだった。",
) => ({
  sequence,
  sequenceKey: String(sequence),
  turnNumber,
  kind,
  text,
  speaker: null,
});
const render = (timeline, extra = {}) =>
  renderToStaticMarkup(
    React.createElement(ResourceObserver, {
      snapshot: {
        lifecycle: "Stopped",
        runIntent: false,
        turnNumber: 10,
        waitingMillis: null,
        allowedControls: ["start"],
        agents: [],
        timeline,
        settings: { worldTokens: null },
        catalog: { agents: [] },
        residents: [],
        memberships: [],
        themes: [],
        ...extra,
      },
      busy: false,
      onControl: async () => true,
      onTheme: async () => true,
    }),
  );

test("normal silence extends one display row and reloads deterministically without mutating events", () => {
  const timeline = [event(1, 1), event(5, 2), event(9, 3)];
  const original = structuredClone(timeline);
  const html = render(timeline);
  assert.equal((html.match(/場は静かだった。/g) ?? []).length, 1);
  assert.match(html, /ターン 1〜3/);
  assert.match(render(timeline.slice(0, 2)), /ターン 1〜2/);
  assert.equal(render(structuredClone(timeline)), html);
  assert.deepEqual(timeline, original);
});

test("every displayed public event including activity keeps its position and ends the silence run", () => {
  for (const kind of [
    "UtterancePublished",
    "ThemeIntroduced",
    "AgentJoined",
    "AgentLeft",
    "ActivityChanged",
    "FuturePublicEvent",
  ]) {
    const html = render([
      event(1, 1),
      event(2, 2),
      event(3, 3, kind, "PUBLIC-MARKER"),
      event(4, 3),
      event(5, 4),
    ]);
    assert.equal((html.match(/場は静かだった。/g) ?? []).length, 2, kind);
    assert.match(html, /ターン 1〜2/);
    assert.match(html, /ターン 3〜4/);
    assert.ok(html.indexOf("PUBLIC-MARKER") > html.indexOf("ターン 1〜2"));
    assert.ok(html.indexOf("PUBLIC-MARKER") < html.indexOf("ターン 3〜4"));
  }
});

test("gaps, failure events and waiting notices never become normal silence", () => {
  const html = render(
    [
      event(1, 1),
      event(3, 3),
      event(4, 4, "ConnectionError", "通信エラー"),
      event(5, 5),
    ],
    { lifecycle: "Dormant" },
  );
  assert.equal((html.match(/場は静かだった。/g) ?? []).length, 3);
  assert.match(html, /通信エラー/);
  assert.match(html, /休眠/);
  assert.match(html, /利用実績と接続の状態/);
  assert.doesNotMatch(html, /世界の予算/);
  assert.doesNotMatch(html, /ターン 1〜/);
});

test("silence-looking prose is not aggregated and pending themes stay separate and escaped", () => {
  const html = render(
    [event(1, 1), event(2, 2, "UtterancePublished"), event(3, 3)],
    { themes: [{ id: "theme", text: "<b>花</b>" }] },
  );
  assert.equal((html.match(/場は静かだった。/g) ?? []).length, 3);
  assert.match(html, /テーマを届けました/);
  assert.match(html, /&lt;b&gt;花&lt;\/b&gt;/);
});
