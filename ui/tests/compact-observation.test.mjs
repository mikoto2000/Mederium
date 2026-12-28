import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { CompactObservation } from "../../.test-build/CompactObservation.js";

const base = {
  lifecycle: "Running",
  runIntent: true,
  catalog: {
    world: { name: "森の世界" },
    place: { name: "広場" },
    agents: [
      {
        id: "present",
        name: "アリス",
        iconDataUrl: "data:image/png;base64,aGVsbG8=",
      },
      { id: "absent", name: "ルイス" },
    ],
  },
  memberships: [
    { agentId: "present", present: true },
    { agentId: "absent", present: false },
  ],
  residents: [
    { id: "present", activity: "<青い花>を摘む" },
    { id: "absent", activity: "別の場所で読書" },
  ],
  timeline: [
    { kind: "UtterancePublished", speaker: "アリス", text: "朝の挨拶" },
    { kind: "UtterancePublished", speaker: "アリス", text: "また会えたね" },
    { kind: "SilenceRecorded", text: "静かな時間が過ぎた" },
    { kind: "ThemeIntroduced", text: "花の手入れ" },
  ],
};

function render(snapshot = base, props = {}) {
  return renderToStaticMarkup(
    React.createElement(CompactObservation, {
      snapshot,
      onReturn: () => assert.fail("rendering changes no window state"),
      ...props,
    }),
  );
}

test("compact observation shows one latest public utterance and the present residents", () => {
  const html = render();
  for (const text of [
    "通常表示に戻る",
    "森の世界",
    "広場",
    "日常を観察中",
    "アリス",
    "data:image/png;base64,aGVsbG8=",
    "&lt;青い花&gt;を摘む",
    "また会えたね",
  ]) {
    assert.ok(html.includes(text), text);
  }
  assert.doesNotMatch(
    html,
    /ルイス|別の場所で読書|朝の挨拶|静かな時間が過ぎた|花の手入れ/,
  );
});

test("compact observation uses the latest scope even when it has no residents or speech", () => {
  const html = render({
    ...base,
    lifecycle: "Dormant",
    runIntent: false,
    catalog: {
      world: { name: "雪の世界" },
      place: { name: "山小屋" },
      agents: [],
    },
    memberships: [],
    residents: [],
    timeline: [{ kind: "ThemeIntroduced", text: "雪景色" }],
  });
  assert.match(html, /雪の世界.*山小屋/);
  assert.match(html, /世界は休眠中/);
  assert.match(html, /在席している住人はいません/);
  assert.match(html, /直近の記録に発話はありません/);
  assert.doesNotMatch(html, /森の世界|広場|アリス|雪景色/);
});

test("compact observation keeps recovery and a failed return visible without exposing native details", () => {
  const html = render(
    {
      ...base,
      lifecycle: "Error",
      runIntent: false,
      lastError: "native-private-error",
    },
    { windowError: "ウィンドウを切り替えられませんでした。" },
  );
  assert.match(html, /通常表示に戻る/);
  assert.match(
    html,
    /role="alert"[^>]*>ウィンドウを切り替えられませんでした。/,
  );
  assert.match(html, /会話を停止しました/);
  assert.match(html, /通常表示で復旧の案内を確認してください/);
  assert.doesNotMatch(html, /native-private-error/);
});
