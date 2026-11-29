import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { ConnectionTestReviewForm } from "../../.test-build/ConnectionTestPanel.js";
test("connection test review names recipient, fixed sample and one fee without summing constraints", () => {
  const html = renderToStaticMarkup(
    React.createElement(ConnectionTestReviewForm, {
      review: {
        reviewId: "r",
        newExecutionId: "new",
        previousExecutionId: "old",
        connectionId: "c",
        profileId: "p",
        worldId: "w",
        modelId: "<img src=x>",
        url: "http://fixture.local:8888/v1",
        maxOutput: 1024,
        sample: "架空の青い鳥",
        holdRevision: 2,
        expiresAtMs: 86400000,
        additionalMoney: "0.000000003",
        reservations: [
          { scope: "activity", unit: "requests", amount: "1" },
          { scope: "app_daily", unit: "money", amount: "0.000000003" },
        ],
      },
      busy: false,
      canExecute: false,
      onApprove: () => {},
    }),
  );
  assert.match(html, /fixture\.local:8888/);
  assert.match(html, /架空の青い鳥/);
  assert.match(html, /旧実行.*保留/);
  assert.match(html, /0\.000000003/);
  assert.match(html, /name="approveExecution"/);
  assert.match(html, /disabled=""/);
  assert.doesNotMatch(html, /<img|type="password"/);
});

test("counted connection action explains its closed provider gate before collecting consent", async () => {
  const { ConnectionTestPanel } =
    await import("../../.test-build/ConnectionTestPanel.js");
  const html = renderToStaticMarkup(
    React.createElement(ConnectionTestPanel, {
      service: {},
      worldId: "w",
      profile: { id: "p", modelId: "fictional" },
      busy: false,
      canConfigure: true,
      canExecute: false,
      operationActive: false,
      counting: true,
    }),
  );
  assert.match(html, /この環境では/);
  assert.doesNotMatch(html, /実API検証待ち|安全ゲート/);
  assert.match(html, /無課金/);
  assert.match(html, /disabled/);
  assert.doesNotMatch(html, /type="password"/);
});
