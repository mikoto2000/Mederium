import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import {
  ModelRegistration,
  profileProblem,
} from "../../.test-build/ModelRegistration.js";
test("model registration explains cross-field bounds and permits empty references", () => {
  const values = {
    modelId: "DeepSeek-V4.1-Flash-1017",
    contextLimit: 1111111,
    maxOutput: 11111111,
    source: "",
  };
  assert.match(profileProblem(values).message, /1,111,110/);
  assert.equal(profileProblem({ ...values, maxOutput: 1024 }), null);
  const html = renderToStaticMarkup(
    React.createElement(ModelRegistration, {
      value: {
        ...values,
        maxOutput: 1024,
        id: "p",
        connectionId: "c",
        revision: 1,
        billingClass: "Unknown",
        verification: "Manual",
        confirmedAt: "",
      },
      connections: [
        {
          id: "c",
          name: "707e",
          url: "http:\/\/example.invalid/v1",
          authMode: "none",
          revision: 1,
        },
      ],
      busy: false,
      listModels: async () => [],
      save: () => {},
    }),
  );
  assert.match(html, /1,111,110/);
  assert.match(html, /任意・1,000バイト/);
  assert.doesNotMatch(html, /<textarea[^>]*required/);
  assert.match(html, /接続先からモデル一覧を取得/);
});

import { recommendedModelOutput } from "../../.test-build/ModelRegistration.js";
test("new registrations start with the requested 512k context and 256k output defaults", () => {
  const html = renderToStaticMarkup(
    React.createElement(ModelRegistration, {
      connections: [{ id: "c", name: "fixture", revision: 1 }],
      busy: false,
      listModels: async () => [],
      save: () => {},
    }),
  );
  assert.match(html, /name="output"[^>]*value="256000"/);
  assert.match(html, /name="context"[^>]*value="512000"/);
  assert.match(html, /512,000/);
  assert.match(html, /256,000/);
  assert.match(html, /推奨値/);
  assert.equal(
    recommendedModelOutput({ maxOutput: 512, contextLimit: 8192 }),
    512,
  );
  assert.equal(
    recommendedModelOutput({ maxOutput: 65536, contextLimit: 131072 }),
    65536,
  );
  assert.equal(
    recommendedModelOutput({ maxOutput: null, contextLimit: null }),
    256000,
  );
  assert.equal(recommendedModelOutput({ contextLimit: 64 }), 63);
  assert.equal(
    recommendedModelOutput({ maxOutput: 1000000, contextLimit: 1000000 }),
    256000,
  );
});
test("existing configured output is retained until the user explicitly applies the recommendation", () => {
  const html = renderToStaticMarkup(
    React.createElement(ModelRegistration, {
      value: {
        id: "p",
        revision: 1,
        connectionId: "c",
        modelId: "m",
        contextLimit: 4294967295,
        maxOutput: 4294967294,
        source: "",
        billingClass: "VerifiedNoCharge",
      },
      connections: [{ id: "c", name: "fixture", revision: 1 }],
      busy: false,
      listModels: async () => [],
      save: () => {},
    }),
  );
  assert.match(html, /name="output"[^>]*value="4294967294"/);
  assert.match(html, /name="context"[^>]*value="4294967295"/);
  assert.match(html, /推奨値/);
});

test("model information names the purpose and describes every editable field", () => {
  const html = renderToStaticMarkup(
    React.createElement(ModelRegistration, {
      value: {
        id: "p",
        connectionId: "c",
        modelId: "garden-model",
        contextLimit: 512000,
        maxOutput: 256000,
        billingClass: "Unknown",
        source: "",
        revision: 1,
      },
      connections: [{ id: "c", name: "fixture" }],
      busy: false,
      listModels: async () => [],
      save: () => {},
    }),
  );
  assert.match(html, /garden-modelの情報入力/);
  for (const tag of html.matchAll(
    /<(?:input|select|textarea)\b[^>]*name="[^"]+"[^>]*>/g,
  )) {
    const described = tag[0].match(/aria-describedby="([^"]+)"/);
    assert.ok(described, tag[0]);
    const hint = described[1].split(" ").find((x) => x.includes("-hint-"));
    assert.ok(hint, tag[0]);
    assert.ok(html.includes(`id="${hint}"`), hint);
  }
  assert.match(html, /接続先で実際に利用できる/);
  assert.match(html, /1回の生成で許す出力量/);
  assert.match(html, /要約を完成できる保証/);
});
