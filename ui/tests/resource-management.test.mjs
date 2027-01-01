import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { GardenDetails } from "../../.test-build/GardenDetails.js";
import { ResourceManagement } from "../../.test-build/ResourceManagement.js";
const expandedGarden = (worldId) => ({
  expanded: true,
  isWorldOpen: (id) => id === worldId,
  toggleExpanded: () => {},
  toggleWorld: () => {},
});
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
      gardenExpansion: expandedGarden(),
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
    /旧DBを移行|マイグレーション|Requests|住人別予算|MEMORY本文|合成評価|設定済みの箱庭で評価/,
  );
  assert.deepEqual(calls, []);
});
test("settings advertises both bundled worlds without reading or importing one", () => {
  const calls = [];
  const html = renderToStaticMarkup(
    React.createElement(ResourceManagement, {
      page: "settings",
      snapshot: {
        ...empty(),
        localEvaluationAvailable: false,
        lifecycle: "Stopped",
        runIntent: false,
      },
      service: { worldSets: { previewImport: (...args) => calls.push(args) } },
      busy: false,
      command: () => {},
    }),
  );
  assert.match(html, /インポート・エクスポート/);
  assert.match(html, /サンプルワールドを選ぶ/);
  assert.match(html, /雨窓の休憩室/);
  assert.match(html, /窓辺の談話室.*初期表示場.*スズ、ナギ.*共同台所.*ツムギ/);
  assert.match(html, /灯籠坂の見回り/);
  assert.match(html, /灯籠小屋.*初期表示場.*コハク、アリ.*霧の石段.*トワ/);
  assert.match(html, /ワールドセットを取り込む/);
  assert.deepEqual(calls, []);
});

test("a settings link selects a resident by ID without opening a file operation", () => {
  const snapshot = empty();
  snapshot.lifecycle = "Stopped";
  snapshot.catalog.world = { id: "world", name: "世界", revision: 2 };
  snapshot.catalog.place = { id: "place", name: "庭", revision: 3 };
  snapshot.catalog.agents = ["first", "second"].map((id) => ({
    id,
    worldId: "world",
    name: "同名",
    revision: 1,
  }));
  const calls = [];
  const html = renderToStaticMarkup(
    React.createElement(ResourceManagement, {
      page: "settings",
      settingsSection: "settings-file-transfer",
      fileTransferDestination: {
        operation: "resident-export",
        worldId: "world",
        residentId: "second",
      },
      snapshot,
      service: {
        residentFiles: { exportResident: (...args) => calls.push(args) },
      },
      busy: false,
      command: (...args) => calls.push(args),
    }),
  );
  assert.match(html, /<option value="second" selected="">一覧番号 2/);
  assert.match(html, /書き出す住人　世界 \/ 一覧番号 2/);
  assert.doesNotMatch(html, /<dialog[^>]*\sopen(?:[\s=>])/);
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
  // Issue #340: the world budget summary, cap settings and period renewal are
  // removed from the usage page; actual recorded usage stays in the history.
  assert.doesNotMatch(
    html,
    /世界のトークン|世界の上限|上限なし|世界の上限設定|新しい期間に更新/,
  );
  assert.doesNotMatch(html, /9007199254740000/);
  assert.doesNotMatch(html, /0\.00%/);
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
  assert.doesNotMatch(overrun, /125\.00%/);
  assert.doesNotMatch(overrun, /確定した超過/);
  assert.doesNotMatch(overrun, /保留による不足/);
  assert.doesNotMatch(overrun, /<dd>250<\/dd>/);
  assert.doesNotMatch(overrun, /<dd>200<\/dd>/);
});

test("a settled memory assessment offers explicit reevaluation and explains extra usage", () => {
  const snapshot = empty();
  const agent = {
    id: "a",
    worldId: "w",
    revision: 1,
    name: "アリス",
    markdown: "確定したSOUL",
    modelProfileId: "p",
  };
  snapshot.catalog.world = {
    id: "w",
    revision: 1,
    name: "世界",
    markdown: "背景",
    intervalSeconds: 180,
  };
  snapshot.catalog.agents = [agent];
  snapshot.catalog.profiles = [{ id: "p", connectionId: "c", modelId: "m" }];
  snapshot.editingCatalog = snapshot.catalog;
  const resident = {
    id: "a",
    gauge: { ratio: 1, label: "元気いっぱい" },
    assessmentState: "Assessed",
    canAssess: false,
    assessmentExecutionId: null,
    memoryAssessmentRevision: "confirmed native state",
    memoryAssessmentState: "SettledUnapplied",
    memoryTraits: {
      origin: "Assessed",
      shortCapacity: 14000,
      longCapacity: 5000,
      shortLevel: 4,
      longLevel: 2,
    },
  };
  snapshot.residents = [resident];
  const render = () =>
    renderToStaticMarkup(
      React.createElement(ResourceManagement, {
        page: "residents",
        snapshot,
        service: {},
        busy: false,
        command: () => {},
      }),
    );
  const html = render();
  assert.match(html, /精算済みです。評価結果は適用されず/);
  assert.match(html, /追加の利用量や料金/);
  assert.match(html, /記憶特性を再評価/);
  assert.doesNotMatch(html, /confirmed native state/);
  resident.memoryAssessmentState = "SettlementRequired";
  const pending = render();
  assert.match(pending, /前回の評価は精算待ち/);
  assert.doesNotMatch(pending, /記憶特性を再評価/);
});

test("garden renders definitions as named text, including literal angle brackets", () => {
  const snapshot = empty();
  const catalog = {
    ...snapshot.catalog,
    world: {
      id: "w",
      revision: 1,
      name: "世界",
      markdown: "会話のある庭 <b>ただの文字</b>",
      intervalSeconds: 180,
    },
    place: {
      id: "p",
      worldId: "w",
      revision: 1,
      name: "庭",
      markdown: "庭の背景",
    },
  };
  const html = renderToStaticMarkup(
    React.createElement(GardenDetails, {
      detail: {
        world: catalog.world,
        place: null,
        placeCount: 1,
        residents: [],
        versions: { acceptedRevision: 1, appliedRevision: 1 },
        vigor: { worldId: "w", value: "Moderate", revision: 0 },
      },
      snapshot: {
        ...snapshot,
        catalog,
        editingCatalog: catalog,
        lifecycle: "Stopped",
      },
      service: {},
      busy: false,
      command: () => {},
    }),
  );
  assert.match(html, /世界の背景<\/h4>/);
  assert.match(html, /&lt;b&gt;ただの文字&lt;\/b&gt;/);
  assert.doesNotMatch(html, /(?:WORLD|PLACE|SOUL)\.md/);
});
