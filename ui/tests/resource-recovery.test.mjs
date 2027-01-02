import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { GuidedDialogContext } from "../../.test-build/ActionDialog.js";
import {
  ResourceRecovery,
  ResourceRecoveryLimit,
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
            worldId: "world-a",
            worldName: "精算先の世界A",
            status: "PendingSettlement",
            input: "10",
            output: "5",
            total: "15",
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
  assert.match(html, /精算先の世界A/);
  assert.match(html, /world-a/);
  assert.match(html, /外部には送信しません/);
  assert.doesNotMatch(html, /<input|プロバイダーの明細|value="0"/);
});

test("connection-check review and settlement dialogs identify the world-independent owner", () => {
  function renderDialog(status, total) {
    const snapshot = {
      catalog: { agents: [], profiles: [], connections: [] },
      residents: [],
      memoryNotices: [],
      settings: { clockReview: null },
      realInferenceEnabled: false,
      runIntent: false,
      lifecycle: "Paused",
      accountingExecutions: [
        {
          executionId: "connection-check",
          connectionName: "架空の接続先",
          modelId: "model",
          modelName: "確認用モデル",
          scope: "ConnectionTest",
          worldId: null,
          worldName: null,
          status,
          input: total === null ? null : "10",
          output: total === null ? null : "2",
          total,
          usageRevision: 1,
        },
      ],
    };
    return renderToStaticMarkup(
      React.createElement(
        GuidedDialogContext.Provider,
        { value: { target: "usageRecovery:connection-check" } },
        React.createElement(ResourceRecovery, {
          snapshot,
          service: {},
          busy: false,
          command: () => {
            throw Error("render must not execute");
          },
        }),
      ),
    );
  }

  const review = renderDialog("Unknown", null);
  assert.match(review, /確認先の利用 接続確認（世界予算外）/);
  assert.match(review, /不明な値は空欄のままにします/);

  const settlement = renderDialog("PendingSettlement", "12");
  assert.match(settlement, /精算先 接続確認（世界予算外）/);
  assert.match(settlement, /この操作で外部には送信しません/);
});

test("finite recovery confirmation displays native limits", () => {
  const calls = [];
  const html = renderToStaticMarkup(
    React.createElement(ResourceRecoveryLimit, {
      quote: {
        maxTokens: "9007199254740993",
        maxMetadataRequests: 3,
        maxGenerations: 1,
      },
      busy: false,
      execute: () => calls.push("execute"),
    }),
  );
  assert.match(html, /9007199254740993/);
  assert.doesNotMatch(html, /元の保留/);
  assert.match(html, /API利用料金/);
  assert.deepEqual(calls, []);
});
test("stamina retry confirmation without a token reservation displays only its send count", () => {
  const html = renderToStaticMarkup(
    React.createElement(ResourceRecoveryLimit, {
      quote: { maxGenerations: 1 },
      busy: false,
      execute: () => {
        throw new Error("render must not execute");
      },
    }),
  );
  assert.match(html, /生成の上限/);
  assert.doesNotMatch(html, /トークン上限|計数等の通信/);
});

test("unknown usage is available by an explicit route and stays blank before individual confirmation", () => {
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
        worldId: "world-b",
        worldName: "確認先の世界B",
        status: "Unknown",
        input: null,
        output: null,
        total: null,
        usageRevision: 1,
      },
    ],
  };
  const recovery = React.createElement(ResourceRecovery, {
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
  });
  const ordinary = renderToStaticMarkup(recovery);
  assert.match(ordinary, /利用量で未確定の明細を確認/);
  assert.doesNotMatch(ordinary, /固定した接続名|確認先の世界B/);
  const html = renderToStaticMarkup(
    React.createElement(
      GuidedDialogContext.Provider,
      { value: { target: "usageRecovery:e", onReturn: () => {} } },
      recovery,
    ),
  );
  assert.match(html, /固定した接続名/);
  assert.match(html, /確認先の世界B/);
  assert.match(html, /world-b/);
  assert.match(html, /未確定/);
  assert.doesNotMatch(html, /保留/);
  assert.doesNotMatch(
    html,
    /value="0"|ナノドル|Requests|capacity|activityKind/,
  );
  assert.deepEqual(calls, []);
});

test("settled history above its old bound requires no recovery", () => {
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
  assert.match(html, /復旧が必要な処理はありません。/);
  assert.doesNotMatch(html, />41<|固定モデル/);
  assert.doesNotMatch(html, /利用量の超過を確認/);
  assert.doesNotMatch(html, /<input|承認して実行/);
  assert.deepEqual(calls, []);
});

test("a stale memory job offers reevaluation while an unchanged job can continue", () => {
  const renderNotice = (recovery, failure) =>
    renderToStaticMarkup(
      React.createElement(ResourceRecovery, {
        snapshot: {
          catalog: {
            agents: [{ id: "resident", name: "住人A" }],
            profiles: [],
            connections: [],
          },
          residents: [],
          memoryNotices: [
            {
              agentId: "resident",
              jobId: "job",
              status: "ResultMissing",
              recovery,
              failure,
            },
          ],
          settings: { clockReview: null },
          realInferenceEnabled: true,
          lifecycle: "Paused",
          runIntent: false,
          accountingExecutions: [],
        },
        service: {},
        busy: false,
        command: () => {
          throw Error("render must not execute");
        },
      }),
    );
  const stale = renderNotice("SettingsChanged");
  assert.match(stale, /現在の設定で整理方針を確認/);
  assert.match(stale, /確定済みの記憶は保持/);
  assert.doesNotMatch(stale, /前回の続きから記憶を整理/);
  const incomplete = renderNotice("Incomplete");
  assert.match(incomplete, /前回の続きから記憶を整理/);
  assert.match(incomplete, /使える途中結果を引き継ぎ/);
  assert.doesNotMatch(incomplete, /現在の設定で整理方針を確認/);

  const replan = renderNotice("ReplanNeeded");
  assert.match(replan, /現在の設定で整理方針を確認/);
  assert.match(replan, /前回の途中結果は今回の整理には使いません/);
  assert.doesNotMatch(replan, /前回の続きから記憶を整理/);

  const sourceLimit = renderNotice("ReplanNeeded", "MemorySourceRangeLimit");
  assert.match(sourceLimit, /4,096件.*送信前に停止/);
  assert.match(stale, /今回の処理全体で許可する最大値/);
});

test("known usage awaiting settlement appears after resident memory recovery", () => {
  const html = renderToStaticMarkup(
    React.createElement(ResourceRecovery, {
      snapshot: {
        catalog: {
          agents: [
            { id: "a", name: "住人A" },
            { id: "b", name: "住人B" },
          ],
          profiles: [],
          connections: [],
        },
        residents: [],
        memoryNotices: [
          {
            agentId: "a",
            jobId: "one",
            status: "ResultMissing",
            recovery: "Incomplete",
          },
          {
            agentId: "b",
            jobId: "two",
            status: "ResultMissing",
            recovery: "SettingsChanged",
          },
        ],
        settings: { clockReview: null },
        realInferenceEnabled: true,
        lifecycle: "Paused",
        runIntent: false,
        accountingExecutions: [
          {
            executionId: "unsettled",
            status: "PendingSettlement",
            connectionName: "接続先",
            modelName: "モデル",
            modelId: "model",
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
  const regions = html.match(
    /住人Aの記憶整理|住人Bの記憶整理|確認が必要な利用/g,
  );
  assert.deepEqual(regions, [
    "住人Aの記憶整理",
    "住人Bの記憶整理",
    "確認が必要な利用",
  ]);
});
