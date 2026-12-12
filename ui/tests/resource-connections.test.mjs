import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { ResourceConnections } from "../../.test-build/ResourceConnections.js";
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
  assert.match(html, /画面は自動更新されます/);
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
  assert.match(html, /シオン.*あとで設定する/s);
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
