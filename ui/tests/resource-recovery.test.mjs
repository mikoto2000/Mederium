import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import {
  ResourceRecovery,
  ResourceRecoveryLimit,
  ResourceOverrunDetails,
} from "../../.test-build/ResourceRecovery.js";
test("known pending settlement offers free receipt repair without a quantity input", () => {
  const html = renderToStaticMarkup(
    React.createElement(ResourceRecovery, {
      snapshot: {
        catalog: { agents: [], profiles: [], connections: [] },
        residents: [],
        memoryNotices: [],
        settings: { clockReview: null },
        realInferenceEnabled: false,
        runIntent: false,
        lifecycle: "Paused",
        accountingExecutions: [
          {
            executionId: "known",
            connectionName: "接続先",
            modelId: "model",
            modelName: "モデル",
            scope: "World",
            status: "PendingSettlement",
            input: "10",
            output: "5",
            total: "15",
            held: "100",
            reservation: "100",
            usageRevision: 1,
          },
        ],
      },
      service: {},
      busy: false,
      command: () => {
        throw Error("render must not execute");
      },
    }),
  );
  assert.match(html, /保存済み実績で精算/);
  assert.match(html, /外部送信はありません/);
  assert.doesNotMatch(html, /<input|プロバイダーの明細|value="0"/);
});
test("finite recovery confirmation displays native limits and keeps the original hold", () => {
  const calls = [];
  const html = renderToStaticMarkup(
    React.createElement(ResourceRecoveryLimit, {
      quote: {
        maxTokens: "9007199254740993",
        maxMetadataRequests: 3,
        maxGenerations: 1,
        retainedHolds: "549",
      },
      busy: false,
      execute: () => calls.push("execute"),
    }),
  );
  assert.match(html, /9007199254740993/);
  assert.match(html, /549/);
  assert.match(html, /元の保留/);
  assert.match(html, /API利用料金/);
  assert.deepEqual(calls, []);
});
test("unknown usage stays blank and recovery does not call services while rendering", () => {
  const calls = [];
  const snapshot = {
    catalog: { agents: [], profiles: [], connections: [] },
    residents: [],
    memoryNotices: [],
    settings: { clockReview: null },
    realInferenceEnabled: false,
    accountingExecutions: [
      {
        executionId: "e",
        connectionName: "固定した接続名",
        modelId: "fixed-2026-01-01",
        modelName: "固定モデル",
        scope: "World",
        status: "Unknown",
        input: null,
        output: null,
        total: null,
        held: "549",
        reservation: "600",
        usageRevision: 1,
      },
    ],
  };
  const html = renderToStaticMarkup(
    React.createElement(ResourceRecovery, {
      snapshot,
      service: new Proxy(
        {},
        {
          get:
            (_, name) =>
            (...args) =>
              calls.push([name, args]),
        },
      ),
      busy: false,
      command: () => {},
    }),
  );
  assert.match(html, /固定した接続名/);
  assert.match(html, /未確定/);
  assert.match(html, /549/);
  assert.doesNotMatch(
    html,
    /value="0"|ナノドル|Requests|capacity|activityKind/,
  );
  assert.deepEqual(calls, []);
});

test("pending overrun offers a free explicit confirmation with no editable bound or automatic execution", () => {
  const calls = [];
  const html = renderToStaticMarkup(
    React.createElement(ResourceRecovery, {
      snapshot: {
        catalog: { agents: [], profiles: [], connections: [] },
        residents: [],
        memoryNotices: [],
        settings: { clockReview: null },
        realInferenceEnabled: true,
        runIntent: false,
        lifecycle: "Paused",
        accountingExecutions: [
          {
            executionId: "old",
            connectionName: "接続",
            modelId: "fixed-2026-01-01",
            modelName: "固定モデル",
            scope: "World",
            status: "Known",
            input: "1",
            output: "40",
            total: "41",
            held: "0",
            reservation: "40",
            usageRevision: 1,
            overrunReviewRequired: true,
          },
        ],
      },
      service: new Proxy({}, { get: (_, name) => () => calls.push(name) }),
      busy: false,
      command: () => calls.push("command"),
    }),
  );
  assert.match(html, /利用量の超過を確認/);
  assert.match(html, /この確認・承認では外部送信しません/);
  assert.doesNotMatch(html, /<input|承認して実行/);
  assert.deepEqual(calls, []);
});

test("native overrun confirmation keeps integer text and escapes names without exposing extra native fields", () => {
  const calls = [];
  const html = renderToStaticMarkup(
    React.createElement(ResourceOverrunDetails, {
      review: {
        reviewId: "review",
        executionId: "old",
        connectionName: "<script>name</script>",
        modelId: "fixed-2026-01-01",
        modelName: "モデル",
        actual: "9007199254740993",
        correctedReservation: "9007199254741993",
        connectionTestRequired: true,
        reason: "private-reason-marker",
        identity: { safetySha256: "private-native-marker" },
      },
      busy: false,
      approve: () => calls.push("approve"),
    }),
  );
  assert.match(html, /9007199254740993/);
  assert.match(html, /9007199254741993/);
  assert.match(html, /&lt;script&gt;/);
  assert.match(html, /接続確認は別の操作/);
  assert.match(html, /API利用料金/);
  assert.doesNotMatch(
    html,
    /<input|<script>|private-reason-marker|private-native-marker|承認して実行/,
  );
  assert.deepEqual(calls, []);
});
