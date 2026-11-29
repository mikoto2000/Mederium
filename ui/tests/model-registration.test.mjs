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
