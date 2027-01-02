import assert from "node:assert/strict";
import { test } from "node:test";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { AutoEvaluationProgressView } from "../../.test-build/AutoEvaluationProgressView.js";

const items = [
  { agentId: "fictional-a", name: "架空の住人A", kind: "stamina" },
  { agentId: "fictional-a", name: "架空の住人A", kind: "memoryTraits" },
  { agentId: "fictional-b", name: "架空の住人B", kind: "stamina" },
];

function render(overrides = {}) {
  return renderToStaticMarkup(
    createElement(AutoEvaluationProgressView, {
      progress: {
        state: "prepared",
        items,
        completed: 1,
        current: 1,
        reason: null,
        ...overrides,
      },
    }),
  );
}

test("the short live summary counts evaluation items and leaves the list navigable", () => {
  const html = render();
  const status = html.match(/<p[^>]*role="status"[^>]*>([^<]*)<\/p>/);
  assert.ok(status);
  assert.match(status[0], /aria-atomic="true"/);
  assert.match(status[1], /評価項目（完了 1 \/ 3 件）/);
  assert.match(html, /<ul[^>]*aria-label="評価項目の状態"[^>]*tabindex="0"/);
  assert.match(html, /data-state="done">架空の住人A — 持続力 · 完了/);
  assert.match(html, /data-state="current">架空の住人A — 記憶特性 · 実行中/);
  assert.match(html, /data-state="waiting">架空の住人B — 持続力 · 未実施/);
});

test("interrupted evaluations retain an alert and the existing action names", () => {
  for (const [state, action] of [
    ["prepared", "観察を始める"],
    ["completed", "再開する"],
  ]) {
    const html = render({ reason: "fictional interruption", state });
    assert.match(
      html,
      /data-state="failed">架空の住人A — 記憶特性 · 失敗・要再開/,
    );
    assert.match(html, /data-state="waiting">架空の住人B — 持続力 · 未実施/);
    assert.ok(
      html.includes(
        `<p role="alert">評価を中断しました。残りは送信していません。接続と利用実績を確認して、もう一度「${action}」から見直してください。</p>`,
      ),
    );
  }
});

test("an empty item list shows zero evaluation items without a warning", () => {
  const html = render({ items: [], completed: 0, current: null });
  assert.match(html, /評価項目（完了 0 \/ 0 件）/);
  assert.doesNotMatch(html, /<li|role="alert"/);
});
