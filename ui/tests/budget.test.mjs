import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { BudgetPanel } from "../../.test-build/BudgetPanel.js";

test("budget display preserves native negative and exact values and distinguishes archived holds", () => {
  const overview = {
    global: null,
    activities: [],
    accounts: [
      {
        id: "a",
        scope: "activity",
        ownerKind: "agent",
        agentId: "agent",
        worldId: "w",
        unit: "money",
        refill: "manual",
        timezone: "UTC",
        active: false,
        period: 1,
        startsMs: null,
        endsMs: null,
        capacity: "9223372036.854775807",
        granted: "10",
        consumed: "12",
        held: "1",
        carriedHolds: "2",
        unknown: "3",
        absorbedDebt: "0",
        refundedDebt: "0",
        unpaidDebt: "2",
        available: "-5",
        energy: 0,
      },
    ],
  };
  const html = renderToStaticMarkup(
    React.createElement(BudgetPanel, {
      overview,
      agents: [{ id: "agent", name: "<script>住人</script>" }],
      worldId: "w",
      busy: false,
      onGlobal: () => {},
      onActivity: () => {},
      onGrant: () => {},
    }),
  );
  assert.match(html, /9223372036\.854775807/);
  assert.match(html, /-5/);
  assert.match(html, /旧口座/);
  assert.match(html, /Unknown/);
  assert.match(html, /未吸収債務/);
  assert.match(html, /新しい口座/);
  assert.ok(!html.includes("<script>住人"));
  assert.ok(!html.includes('type="number"'));
});
