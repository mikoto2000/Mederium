import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { PlaySetupPanel } from "../../.test-build/PlaySetupPanel.js";

test("different models keep separate actionable problems instead of grouping into a generic settings link", () => {
  const html = renderToStaticMarkup(
    React.createElement(PlaySetupPanel, {
      enabled: true,
      onNavigate: () => {},
      issues: [
        {
          code: "ModelConditionsMissing",
          target: "connections",
          targetId: "p1",
          agentName: "アリス",
        },
        {
          code: "ModelConditionsMissing",
          target: "connections",
          targetId: "p2",
          agentName: "ルナ",
        },
      ],
    }),
  );
  assert.equal((html.match(/<li(?: |\>)/g) ?? []).length, 2);
  assert.match(html, /data-setup-target="p1"/);
  assert.match(html, /data-setup-target="p2"/);
  assert.match(html, /料金・能力を設定/);
});

import {
  SetupAnchor,
  SetupFocusContext,
} from "../../.test-build/SetupFocus.js";
test("only the requested model setting is highlighted", () => {
  const html = renderToStaticMarkup(
    React.createElement(
      SetupFocusContext.Provider,
      { value: { code: "ModelConditionsMissing", targetId: "p2" } },
      React.createElement(
        React.Fragment,
        null,
        React.createElement(
          SetupAnchor,
          { code: "ModelConditionsMissing", id: "p1" },
          "first",
        ),
        React.createElement(
          SetupAnchor,
          { code: "ModelConditionsMissing", id: "p2" },
          "second",
        ),
      ),
    ),
  );
  assert.equal((html.match(/ここを確認してください/g) ?? []).length, 1);
  assert.match(html, /setup-attention[\s\S]*second/);
});

test("insufficient input room guides the user to the model output setting", () => {
  const html = renderToStaticMarkup(
    React.createElement(PlaySetupPanel, {
      enabled: true,
      onNavigate: () => {},
      issues: [
        {
          code: "ModelInputCapacityUnavailable",
          target: "connections",
          targetId: "profile",
          agentName: "Alice",
        },
      ],
    }),
  );
  assert.match(html, /会話の入力が入りません/);
  assert.match(html, /モデルの最大出力を変更/);
  assert.doesNotMatch(html, /予算を設定/);
});

test("connection failure names the connection recovery instead of budget setup", () => {
  const html = renderToStaticMarkup(
    React.createElement(PlaySetupPanel, {
      enabled: true,
      onNavigate: () => {},
      issues: [
        {
          code: "ConnectionRecoveryRequired",
          target: "connections",
          targetId: "p",
          agentName: "Alice",
        },
      ],
    }),
  );
  assert.match(html, /接続先のURL/);
  assert.match(html, /ポート番号/);
  assert.match(html, /接続確認で復旧/);
  assert.doesNotMatch(html, /予算を設定/);
});
