import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import {
  ResourceApp,
  resourceErrorMessage,
} from "../../.test-build/ResourceApp.js";
test("resource app waits for a native snapshot without fabricating balances or starting work", () => {
  const calls = [];
  const service = new Proxy(
    {},
    {
      get:
        (_, name) =>
        (...args) => {
          calls.push([name, args]);
          return Promise.reject(new Error("unavailable"));
        },
    },
  );
  const html = renderToStaticMarkup(
    React.createElement(ResourceApp, { service }),
  );
  assert.match(html, /読み込んでいます/);
  assert.doesNotMatch(html, /value="0"|Fake|Mock|Requests|上限なし|Running/);
  assert.deepEqual(calls, []);
});
test("resource errors never echo arbitrary native or transport text", () => {
  assert.match(resourceErrorMessage("DefinitionImmutable"), /変更できません/);
  for (const error of [
    "PRIVATE_RESPONSE_BODY",
    "constructor",
    "toString",
    "__proto__",
    new Error("PRIVATE_KEY"),
    { secret: "PRIVATE_KEY" },
  ]) {
    assert.doesNotMatch(resourceErrorMessage(error), /PRIVATE/);
    assert.match(resourceErrorMessage(error), /自動再送はしていません/);
  }
});
