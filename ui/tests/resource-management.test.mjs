import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { ResourceManagement } from "../../.test-build/ResourceManagement.js";
const empty = () => ({
  catalog: {
    world: null,
    place: null,
    agents: [],
    profiles: [],
    connections: [],
  },
  editingCatalog: {
    world: null,
    place: null,
    agents: [],
    profiles: [],
    connections: [],
  },
  residents: [],
  editingMemberships: [],
  pending: [],
  credentialStates: [],
  memoryNotices: [],
  accountingExecutions: [],
  settings: { worldTokens: null, nativeMode: false, modeRevision: 0 },
  legacyDataPresent: true,
});
test("resource setup starts with local samples and has no legacy migration action", () => {
  const calls = [];
  const html = renderToStaticMarkup(
    React.createElement(ResourceManagement, {
      page: "garden",
      snapshot: empty(),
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
  assert.match(html, /サンプルを確認/);
  assert.match(html, /ローカル/);
  assert.doesNotMatch(
    html,
    /旧DBを移行|マイグレーション|Requests|住人別予算|MEMORY本文/,
  );
  assert.deepEqual(calls, []);
});
test("resource management presents native balances and current pending state without raw energy", () => {
  const snapshot = empty();
  const world = {
    id: "w",
    revision: 1,
    name: "世界",
    markdown: "確定した背景",
    intervalSeconds: 180,
  };
  const agent = {
    id: "a",
    worldId: "w",
    revision: 1,
    name: "アリス",
    markdown: "確定したSOUL",
  };
  snapshot.catalog = { ...snapshot.catalog, world, agents: [agent] };
  snapshot.editingCatalog = snapshot.catalog;
  snapshot.residents = [
    {
      id: "a",
      gauge: { ratio: null, label: "準備待ち" },
      assessmentState: "Pending",
      canAssess: true,
      assessmentExecutionId: null,
    },
  ];
  snapshot.settings.worldTokens = {
    revision: 2,
    limit: "9007199254740993",
    available: "9007199254740000",
    consumed: "993",
    signedRemaining: "9007199254740000",
    consumptionBasisPoints: "0",
    overspent: "0",
    mode: "Capped",
    cycle: "Manual",
    timezone: "UTC",
    periodId: "period",
  };
  const html = renderToStaticMarkup(
    React.createElement(ResourceManagement, {
      page: "usage",
      snapshot,
      service: {},
      busy: false,
      command: () => {},
    }),
  );
  assert.match(html, /9007199254740000/);
  assert.match(html, /0\.00%/);
  const residents = renderToStaticMarkup(
    React.createElement(ResourceManagement, {
      page: "residents",
      snapshot,
      service: {},
      busy: false,
      command: () => {},
    }),
  );
  assert.match(residents, /準備待ち/);
  assert.match(residents, /場に招く/);
  assert.match(residents, /お手入れ/);
  assert.doesNotMatch(residents, /<dialog[^>]*>(?:(?!<\/dialog>).)*お手入れ/s);

  assert.doesNotMatch(
    residents,
    /capacity|activityKind|staminaLevel|aria-valuenow|ナノドル/,
  );

  Object.assign(snapshot.settings.worldTokens, {
    available: "0",
    consumed: "1250",
    signedRemaining: "-450",
    consumptionBasisPoints: "12500",
    overspent: "250",
  });
  const overrun = renderToStaticMarkup(
    React.createElement(ResourceManagement, {
      page: "usage",
      snapshot,
      service: {},
      busy: false,
      command: () => {},
    }),
  );
  assert.match(overrun, /125\.00%/);
  assert.match(overrun, /確定した超過/);
  assert.doesNotMatch(overrun, /保留による不足/);
  assert.match(overrun, /<dd>250<\/dd>/);
  assert.doesNotMatch(overrun, /<dd>200<\/dd>/);
});
