import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { ReconciliationPanel } from "../../.test-build/ReconciliationPanel.js";
test("explicit accounting shows exact held facts, source confirmation and stopped gate", () => {
  const html = renderToStaticMarkup(
    React.createElement(ReconciliationPanel, {
      records: [
        {
          executionId: "e",
          revision: 3,
          resultStatus: "Missing",
          usageStatus: "Partial",
          accounts: [
            {
              scope: "app_daily",
              unit: "money",
              state: "Unknown",
              reserved: "9007199.254740993",
              held: "2",
              accounted: "0",
            },
          ],
        },
      ],
      busy: true,
      canConfigure: false,
      onSave: async () => true,
    }),
  );
  assert.match(html, /9007199\.254740993/);
  assert.match(html, /未入力の口座は変更しません/);
  assert.match(html, /発話は復元しません/);
  assert.match(html, /確認した根拠/);
  assert.match(html, /disabled/);
});
