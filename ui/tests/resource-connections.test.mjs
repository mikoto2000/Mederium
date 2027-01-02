import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { ResourceConnections } from "../../.test-build/ResourceConnections.js";
import { modelPreparation } from "../../.test-build/ResourcePreparation.js";

test("connection settings describe the saved model as an initial form value", () => {
  const catalog = {
    connections: [{ id: "c", name: "合成接続", revision: 1 }],
    profiles: [{ id: "p", modelId: "model", connectionId: "c", revision: 1 }],
    agents: [],
  };
  const html = renderToStaticMarkup(
    React.createElement(ResourceConnections, {
      snapshot: {
        catalog,
        editingCatalog: catalog,
        lifecycle: "Stopped",
        officialResponsesConnectionIds: [],
        credentialStates: [],
        settings: {
          defaultResidentModelProfileId: "p",
          defaultResidentModelRevision: 1,
          nativeMode: true,
          tokenModels: [],
        },
      },
      service: {},
      busy: false,
      command: () => assert.fail("render must not issue a command"),
    }),
  );
  assert.match(html, /既定のモデル/);
  assert.match(html, /現在の既定：合成接続 · model/);
  assert.match(html, /変更後の既定：合成接続 · model/);
  assert.match(html, /既定のモデルを使う住人：0名/);
  assert.match(html, /個別指定の住人：0名（変更しません）/);
});

test("default model settings preview inheriting residents and keep explicit assignments", () => {
  const catalog = {
    connections: [{ id: "c", name: "合成接続", revision: 1 }],
    profiles: [{ id: "p", modelId: "model", connectionId: "c", revision: 1 }],
    agents: [],
  };
  const html = renderToStaticMarkup(
    React.createElement(ResourceConnections, {
      snapshot: {
        catalog,
        editingCatalog: catalog,
        lifecycle: "Stopped",
        officialResponsesConnectionIds: [],
        credentialStates: [],
        managedResidents: [
          {
            definition: {
              id: "a",
              name: "アリス",
              modelProfileId: null,
              worldId: null,
            },
          },
          {
            definition: {
              id: "b",
              name: "ボブ",
              modelProfileId: "p",
              worldId: null,
            },
          },
        ],
        settings: {
          defaultResidentModelProfileId: "p",
          defaultResidentModelRevision: 1,
          nativeMode: true,
          tokenModels: [],
        },
      },
      service: {},
      busy: false,
      command: () => assert.fail("render must not issue a command"),
    }),
  );
  assert.match(html, /既定のモデルを使う住人：1名（アリス）/);
  assert.match(html, /個別指定の住人：1名（変更しません）/);
});

test("model checks do not depend on a registered or selected observation world", () => {
  const catalog = {
    world: null,
    connections: [{ id: "c", name: "接続先", revision: 1 }],
    profiles: [{ id: "p", modelId: "model", connectionId: "c", revision: 1 }],
  };
  for (const [observationWorlds, stale] of [
    [[], false],
    [undefined, false],
    [[], true],
    [[{ places: [] }], false],
    [[{ places: [{}] }], false],
  ]) {
    const snapshot = {
      catalog,
      editingCatalog: catalog,
      observationWorlds,
      realInferenceEnabled: true,
      lifecycle: "Stopped",
      runIntent: false,
      modelPreparation: [{ profileId: "p", status: "CheckResponse" }],
    };
    const response = modelPreparation(snapshot, "p", stale);
    assert.equal(response.detail, "この接続先はモデルの応答確認が必要です。");
    assert.equal(response.action.target, "CheckResponse:p");
    assert.equal(response.action.unavailable, false);
    assert.equal(response.requiresWorld, undefined);
    assert.equal(response.worldNotice, undefined);
    snapshot.modelPreparation[0].status = "ModelContract";
    const format = modelPreparation(snapshot, "p", stale);
    assert.equal(format.detail, "モデルの能力と上限を確認してください。");
    assert.equal(format.action.target, "ModelContract:p");
    assert.equal(format.action.unavailable, false);
  }
});

test("new models use only current evidence for the same connection and model", () => {
  const connection = {
    id: "c",
    revision: 3,
    name: "LAN",
    url: "http://fixture.invalid",
  };
  const other = { ...connection, id: "other", name: "別の接続" };
  const profile = {
    id: "new",
    connectionId: "c",
    modelId: "exact",
    revision: 1,
  };
  const source = { ...profile, id: "source", revision: 2 };
  const reasoning = {
    support: "unknown",
    decision: "high",
    utterance: "low",
    summary: "default",
    confirmed: {
      source: "userConfirmed",
      efforts: ["nonReasoning", "high", "low"],
    },
  };
  const setting = {
    profileId: source.id,
    connectionRevision: 3,
    profileRevision: 2,
    revision: 1,
    adapter: "OpenAIResponses",
    reasoning,
    evidenceSource: "fixture",
  };
  const render = (profiles, tokenModels, connections = [connection]) => {
    const catalog = {
      connections,
      profiles: [profile, ...profiles],
      agents: [],
    };
    const html = renderToStaticMarkup(
      React.createElement(ResourceConnections, {
        snapshot: {
          catalog,
          editingCatalog: catalog,
          officialResponsesConnectionIds: ["c"],
          credentialStates: [],
          settings: { nativeMode: true, tokenModels },
        },
        service: {},
        busy: false,
        command: () => assert.fail("render must not issue a command"),
      }),
    );
    return html.slice(html.indexOf("API形式とモデル情報を確認"));
  };
  const expectDefaults = (html, adapter, summary) => {
    assert.match(html, new RegExp(`<option value="${adapter}" selected=""`));
    for (const [purpose, value] of [
      ["decision", "default"],
      ["utterance", "default"],
      ["summary", summary],
    ]) {
      const select = html.match(
        new RegExp(`<select name="reasoning-${purpose}"[^>]*>(.*?)</select>`),
      );
      assert.match(
        select?.[1] ?? "",
        new RegExp(`<option value="${value}" selected=""`),
      );
    }
  };
  expectDefaults(
    render([source], [setting]),
    "OpenAIResponses",
    "nonReasoning",
  );
  expectDefaults(
    render([source], [{ ...setting, reasoning: undefined }]),
    "OpenAIResponses",
    "default",
  );
  for (const [profiles, settings, connections] of [
    [[], [], [connection]],
    [[{ ...source, modelId: "different" }], [setting], [connection]],
    [[{ ...source, connectionId: "other" }], [setting], [connection, other]],
    [[source], [{ ...setting, profileRevision: 1 }], [connection]],
    [[source], [{ ...setting, connectionRevision: 2 }], [connection]],
  ])
    expectDefaults(
      render(profiles, settings, connections),
      "OpenAIChatCompletions",
      "default",
    );
  const savedChat = {
    ...setting,
    profileId: profile.id,
    profileRevision: 1,
    adapter: "OpenAIChatCompletions",
    reasoning: undefined,
  };
  expectDefaults(
    render([source], [setting, savedChat]),
    "OpenAIChatCompletions",
    "default",
  );
});
test("resource connection preparation is explicit and does not infer model capabilities", () => {
  const calls = [];
  const snapshot = {
    catalog: {
      connections: [
        {
          id: "c",
          revision: 1,
          name: "接続先",
          url: "https://api.openai.com/v1",
          authMode: "bearer",
        },
      ],
      profiles: [],
    },
    credentialStates: [
      {
        connectionId: "c",
        metadata: {
          revision: 0,
          connectionRevision: 1,
          state: "Empty",
          cleanupPending: false,
        },
      },
    ],
    settings: { nativeMode: false, modeRevision: 0, tokenModels: [] },
    credentialStorageEnabled: false,
    realInferenceEnabled: false,
  };
  snapshot.editingCatalog = snapshot.catalog;
  const service = new Proxy(
    {},
    {
      get:
        (_, name) =>
        (...args) =>
          calls.push([name, args]),
    },
  );
  const html = renderToStaticMarkup(
    React.createElement(ResourceConnections, {
      snapshot,
      service,
      busy: false,
      command: () => {},
    }),
  );
  assert.match(html, /https:\/\/api.openai.com\/v1/);
  assert.match(html, /type="password"/);
  assert.match(html, /autoComplete="off"/);
  assert.match(html, /モデル一覧を取得/);
  assert.match(html, /手入力/);
  assert.match(html, /最大出力トークン数/);
  assert.match(html, /出典（任意）/);
  assert.match(html, /API利用料金/);
  assert.doesNotMatch(html, /billingClass|ナノドル|Requests|name="money"|Mock/);
  assert.deepEqual(calls, []);
});
test("accepted connection previews stay visible while network actions wait for application", () => {
  const connection = {
    id: "c",
    revision: 1,
    name: "以前の接続",
    url: "https://api.openai.com/v1",
    authMode: "bearer",
  };
  const snapshot = {
    catalog: { connections: [connection], profiles: [] },
    editingCatalog: {
      connections: [{ ...connection, revision: 2, name: "受理済みの接続" }],
      profiles: [],
    },
    credentialStates: [],
    settings: { nativeMode: false, modeRevision: 0, tokenModels: [] },
    credentialStorageEnabled: true,
    realInferenceEnabled: true,
  };
  const html = renderToStaticMarkup(
    React.createElement(ResourceConnections, {
      snapshot,
      service: {},
      busy: false,
      command: () => {},
    }),
  );
  assert.match(html, /受理済みの接続/);
  assert.match(html, /画面が更新されたら/);
  assert.match(html, /<button disabled="">モデル一覧を取得<\/button>/);
});

test("compatible Responses can keep its saved format and assigned residents block deletion", () => {
  const connection = {
    id: "c",
    name: "LAN",
    url: "http://example.invalid",
    authMode: "none",
    revision: 1,
  };
  const profile = {
    id: "p",
    connectionId: "c",
    modelId: "local-model",
    contextLimit: 4096,
    maxOutput: 256,
    revision: 1,
  };
  const catalog = {
    connections: [connection],
    profiles: [profile],
    agents: [{ name: "シオン", modelProfileId: "p" }],
  };
  const html = renderToStaticMarkup(
    React.createElement(ResourceConnections, {
      snapshot: {
        catalog,
        editingCatalog: catalog,
        officialResponsesConnectionIds: [],
        lifecycle: "Paused",
        runIntent: false,
        credentialStates: [],
        settings: {
          nativeMode: true,
          tokenModels: [
            { profileId: "p", adapter: "OpenAIResponses", revision: 1 },
          ],
        },
      },
      service: {},
      busy: false,
      command: () => {},
    }),
  );
  assert.match(
    html,
    /<option value="OpenAIResponses" selected="">OpenAI互換 Responses/,
  );
  assert.match(html, /<button>API形式とモデル情報を保存/);
  assert.match(html, /シオン.*既定のモデルを使う/s);
  assert.match(html, /disabled="">このモデルの登録を削除する/);
});

test("Responses summary can display a declared low effort without probing", () => {
  const connection = {
    id: "c",
    name: "OpenAI",
    url: "https://api.openai.com/v1",
    revision: 1,
  };
  const profile = {
    id: "p",
    connectionId: "c",
    modelId: "gpt-6.3-astra",
    revision: 1,
  };
  const catalog = {
    connections: [connection],
    profiles: [profile],
    agents: [],
  };
  const html = renderToStaticMarkup(
    React.createElement(ResourceConnections, {
      snapshot: {
        catalog,
        editingCatalog: catalog,
        officialResponsesConnectionIds: ["c"],
        lifecycle: "Paused",
        runIntent: false,
        credentialStates: [],
        settings: {
          nativeMode: true,
          tokenModels: [
            {
              profileId: "p",
              profileRevision: 1,
              connectionRevision: 1,
              adapter: "OpenAIResponses",
              revision: 1,
              evidenceSource: "",
              reasoning: {
                support: "unknown",
                decision: "default",
                utterance: "default",
                summary: "low",
                confirmed: { source: "userConfirmed", efforts: ["low"] },
              },
            },
          ],
        },
      },
      service: {},
      busy: false,
      command: () => {
        throw new Error("render must not dispatch");
      },
    }),
  );
  assert.match(html, /保存済みの根拠は利用者による確認です/);
  assert.match(
    html,
    /aria-label="記憶整理".*?<option value="low" selected="">低/s,
  );
  assert.doesNotMatch(html, /option value="high"/);
});
