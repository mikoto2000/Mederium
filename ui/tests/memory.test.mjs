import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { MemoryPanel } from "../../.test-build/MemoryPanel.js";

test("normal memory faults show only a useful notice, never engine counters or controls", () => {
  const html = renderToStaticMarkup(
    React.createElement(MemoryPanel, {
      agents: [{ id: "a", name: "ルナ" }],
      records: [
        {
          agentId: "a",
          headRevision: 2,
          retainedTurns: 80,
          compactedThrough: 20,
          jobId: "job",
          status: "BudgetWaiting",
          kind: "Budget",
          startedSteps: 3,
          failure: "MemoryInputCountUnavailable",
          summary: "PRIVATE-MEMORY-SENTINEL",
          prompt: "PRIVATE-PROMPT-SENTINEL",
        },
      ],
    }),
  );
  assert.match(html, /ルナ/);
  assert.doesNotMatch(
    html,
    /運用情報|未圧縮|整理済み範囲|生成段階|<select|80|入力計数/,
  );
  assert.match(html, /これまでの記憶は保存/);
  assert.doesNotMatch(html, /PRIVATE-/);
});
test("healthy memory is invisible in the normal application", () => {
  for (const status of ["Ready", "Preparing", "Running"]) {
    const html = renderToStaticMarkup(
      React.createElement(MemoryPanel, {
        agents: [],
        records: [],
      }),
    );
    assert.equal(html, "");
  }
});
test("an unrecognized failure is not reflected into normal UI", () => {
  const html = renderToStaticMarkup(
    React.createElement(MemoryPanel, {
      agents: [],
      records: [
        {
          agentId: "a",
          headRevision: 0,
          retainedTurns: 100,
          compactedThrough: 0,
          jobId: "job",
          status: "ResultMissing",
          startedSteps: 1,
          failure: "PRIVATE-UNTRUSTED-ERROR",
        },
      ],
    }),
  );
  assert.doesNotMatch(html, /PRIVATE-/);
  assert.match(html, /利用状況を確認/);
});

test("finite recovery dialog separates old Unknown from new exact bounds and needs confirmation", async () => {
  const { MemoryRecoveryDialog } =
    await import("../../.test-build/MemoryPanel.js");
  const html = renderToStaticMarkup(
    React.createElement(MemoryRecoveryDialog, {
      review: {
        reviewId: "r",
        jobId: "j",
        agentId: "a",
        action: "Continue",
        generation: 1,
        maxRequests: 8,
        maxDepth: 16,
        maxMeasurements: 1024,
        maxAuxiliaryRequests: 1025,
        worstMoneyNanoUsd: "2000000",
        activityUnit: "tokens",
        activityBound: "4096",
        keptStages: 2,
        sourceTurnCount: 20,
        fromThrough: 10,
        targetThrough: 30,
        oldHolds: [
          {
            executionId: "old",
            accountId: "account",
            amount: "9007199254740993",
            state: "Unknown",
            unit: "money",
          },
        ],
        expiresAtMs: 300000,
        recipient: "https://example.invalid/v1",
        model: "model",
      },
      busy: false,
      onCancel: () => {},
      onApprove: () => {},
    }),
  );
  assert.match(html, /0\.002 USD/);
  assert.match(html, /9007199\.254740993 USD/);
  assert.match(html, /Unknown/);
  assert.match(html, /4096 トークン/);
  assert.match(html, /type="checkbox"/);
  assert.match(html, /disabled=""/);
  assert.doesNotMatch(
    html,
    /深さ|計測の上限|生成の上限|中間要約|経験ターン|世代|old \/ account/,
  );
  assert.doesNotMatch(html, /PRIVATE-/);
});

test("memory faults explain the recorded cause and next action without guessing old failures", () => {
  for (const [reason, message, action] of [
    ["OutputTruncated", "出力上限に達して", "同じ条件での続行を繰り返さず"],
    ["EmptyResponse", "要約本文がありませんでした", "接続先"],
    ["ProcessingLimit", "今回許可された整理の回数", "追加利用"],
    ["ResponseUnknown", "詳細な停止理由が記録されていません", "利用明細"],
    ["RateLimited", "利用制限", "時間を置いて"],
  ]) {
    const html = renderToStaticMarkup(
      React.createElement(MemoryPanel, {
        agents: [{ id: "a", name: "アリス" }],
        records: [{ agentId: "a", jobId: "j", kind: "Connection", reason }],
        onNavigate: () => {},
        canRecover: false,
      }),
    );
    assert.ok(html.includes(message), reason);
    assert.ok(html.includes(action), reason);
    assert.match(html, /まず一時停止または停止/);
    assert.match(html, /予算・利用明細を確認/);
    assert.doesNotMatch(html, /出力上限.*増やせば/);
  }
  const html = renderToStaticMarkup(
    React.createElement(MemoryPanel, {
      agents: [],
      records: [
        {
          agentId: "a",
          jobId: "j",
          kind: "Connection",
          reason: "PRIVATE-SENTINEL",
        },
      ],
    }),
  );
  assert.doesNotMatch(html, /PRIVATE-/);
  assert.match(html, /詳細な停止理由が記録されていません/);
});
