import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { MoneyPolicyPanel } from "../../.test-build/MoneyPolicyPanel.js";
import { BudgetPanel } from "../../.test-build/BudgetPanel.js";
import { ConnectionTestReviewForm } from "../../.test-build/ConnectionTestPanel.js";
const profile = {
  id: "p",
  connectionId: "c",
  modelId: "garden-model",
  billingClass: "Unknown",
};
test("uncapped confirmation names recipient and scope and hides money inputs", () => {
  const html = renderToStaticMarkup(
    React.createElement(MoneyPolicyPanel, {
      policy: { mode: "Uncapped", revision: 2, approvedProfiles: [] },
      worldId: "w",
      profiles: [profile],
      connections: [{ id: "c", url: "https://example.invalid/v1" }],
      busy: false,
      onSave: () => {},
      children: React.createElement("input", { name: "daily" }),
    }),
  );
  assert.match(html, /この箱庭/);
  assert.match(html, /https:\/\/example.invalid\/v1/);
  assert.match(html, /garden-model/);
  assert.match(html, /料金は、Mederiumから確認できません/);
  assert.match(html, /金額による利用制限は適用されません/);
  assert.match(html, /確認しました/);
  assert.doesNotMatch(html, /name="daily"/);
  assert.match(html, /type="checkbox" required/);
});
test("legacy money activity requests an explicit new method and capacity without conversion", () => {
  const html = renderToStaticMarkup(
    React.createElement(BudgetPanel, {
      overview: {
        global: null,
        activities: [
          {
            id: "a",
            accountId: "old",
            unit: "money",
            capacity: "0.15",
            revision: 1,
          },
        ],
        accounts: [],
      },
      worldId: "w",
      agents: [{ id: "a", name: "アリス" }],
      busy: false,
      onGlobal: () => {},
      onActivity: () => {},
      onGrant: () => {},
    }),
  );
  assert.match(html, /旧金額方式/);
  assert.doesNotMatch(html, /<option value="money"/);
  assert.doesNotMatch(html, /name="capacity" value="0.15"/);
  assert.match(html, /換算は行いません/);
  assert.match(html, /<option value="tokens" disabled/);
});
test("unknown-price test approval does not claim zero cost or monetary protection", () => {
  const html = renderToStaticMarkup(
    React.createElement(ConnectionTestReviewForm, {
      review: {
        url: "https://example.invalid/v1",
        modelId: "garden-model",
        maxOutput: 128,
        sample: "fictional",
        expiresAtMs: 100,
        additionalMoney: null,
        reservations: [{ scope: "activity", unit: "requests", amount: "1" }],
      },
      busy: false,
      canExecute: true,
      onApprove: () => {},
    }),
  );
  assert.match(html, /API利用料金が発生する場合/);
  assert.match(html, /金額による利用制限は適用されません/);
  assert.doesNotMatch(html, /追加金銭予約：0/);
});
