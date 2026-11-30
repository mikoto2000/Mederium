import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { BudgetPanel } from "../../.test-build/BudgetPanel.js";
test("connection test budget has its own finite request capacity and native stopped gate", () => {
  const html = renderToStaticMarkup(
    React.createElement(BudgetPanel, {
      overview: {
        global: null,
        activities: [],
        connectionTests: [],
        accounts: [],
        canConfigure: false,
        timezone: { id: "w", timezone: "UTC", revision: 1 },
      },
      agents: [],
      worldId: "w",
      busy: false,
      onGlobal: () => {},
      onActivity: () => {},
      onGrant: () => {},
      onConnectionTest: () => {},
    }),
  );
  assert.match(html, /接続確認の活動予算/);
  assert.match(html, /value="10"/);
  assert.match(html, /disabled=""/);
});

test("shared timezone editor shows native transition plans and respects stopped availability", () => {
  const html = renderToStaticMarkup(
    React.createElement(BudgetPanel, {
      overview: {
        global: null,
        activities: [],
        accounts: [],
        canConfigure: false,
        timezone: { id: "w", timezone: "Asia/Tokyo", revision: 2 },
        timezoneTransitions: [
          { accountId: "a", timezone: "Asia/Tokyo", afterMs: 172800000 },
        ],
      },
      agents: [],
      worldId: "w",
      busy: false,
      onGlobal: () => {},
      onActivity: () => {},
      onGrant: () => {},
      onTimezone: () => {},
    }),
  );
  assert.match(html, /共通タイムゾーンを変更/);
  assert.match(html, /次の境界/);
  assert.match(html, /切替予定/);
  assert.match(html, /Asia\/Tokyo/);
  assert.match(html, /disabled=""/);
});

test("activity has a timezone default independent of optional money limits", () => {
  const html = renderToStaticMarkup(
    React.createElement(BudgetPanel, {
      overview: { global: null, activities: [], accounts: [] },
      agents: [{ id: "a", name: "アリス" }],
      worldId: "w",
      busy: false,
      onGlobal: () => {},
      onActivity: () => {},
      onGrant: () => {},
    }),
  );
  assert.equal((html.match(/name="timezone"/g) ?? []).length, 1);
  assert.match(html, /Asia\/Tokyo/);
  assert.doesNotMatch(html, /先に全体予算/);
  assert.doesNotMatch(html, /<option value="money"/);
});

test("clock review shows finite native grants and disables unapproved confirmation", () => {
  const html = renderToStaticMarkup(
    React.createElement(BudgetPanel, {
      overview: { global: null, activities: [], accounts: [] },
      agents: [],
      worldId: "w",
      busy: false,
      onGlobal: () => {},
      onActivity: () => {},
      onGrant: () => {},
      onConfirmClock: () => {},
      calendar: {
        review: "forward",
        highWaterMs: 0,
        observedUtcMs: 172800000,
        revision: 2,
        canConfirm: false,
        cannotConfirm: "TurnActive",
        grants: [
          {
            accountId: "a",
            scope: "activity",
            agentId: null,
            unit: "requests",
            granted: "9007199254740993",
            previousAvailable: "-1",
            retainedHolds: "3",
            startsMs: 172800000,
            endsMs: 259200000,
          },
        ],
      },
    }),
  );
  assert.match(html, /予算の時計を確認/);
  assert.match(html, /9007199254740993/);
  assert.match(html, /自動再開しません/);
  assert.match(html, /disabled=""/);
  assert.match(html, /処理中のターン/);
});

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
  assert.match(html, /未確定/);
  assert.match(html, /未精算の超過利用/);
  assert.match(html, /別の予算枠/);
  assert.ok(!html.includes("<script>住人"));
  assert.ok(!html.includes('type="number"'));
});
