import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";

test("a native world-budget notice shows exact quantities and never stops work while rendering", async () => {
  const { ResourceBudgetAlerts } =
    await import("../../.test-build/ResourceBudgetAlerts.js");
  let calls = 0;
  const html = renderToStaticMarkup(
    React.createElement(ResourceBudgetAlerts, {
      alerts: [
        {
          worldId: "world",
          periodId: "period",
          alertRevision: 9,
          threshold: 20,
          capacity: "9007199254740993",
          available: "1801439850948198",
        },
      ],
      busy: false,
      onDismiss: () => {
        calls++;
      },
      onSettings: () => {
        calls++;
      },
    }),
  );
  assert.match(html, /世界のトークン予算/);
  assert.match(html, /20%/);
  assert.match(html, /9007199254740993/);
  assert.match(html, /1801439850948198/);
  assert.match(html, /通知時/);
  assert.match(html, /確認しました/);
  assert.match(html, /予算設定/);
  assert.doesNotMatch(html, /<dialog|元気|agentId|purpose|MEMORY|<script/);
  assert.equal(calls, 0);
});
test("no native alert means no synthetic notification", async () => {
  const { ResourceBudgetAlerts } =
    await import("../../.test-build/ResourceBudgetAlerts.js");
  const html = renderToStaticMarkup(
    React.createElement(ResourceBudgetAlerts, {
      alerts: [],
      busy: false,
      onDismiss: () => {},
      onSettings: () => {},
    }),
  );
  assert.equal(html, "");
});
