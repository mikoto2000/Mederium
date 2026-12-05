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
  assert.match(resourceErrorMessage("Conflict"), /現在の状態を確認/);
  for (const error of [
    "PRIVATE_RESPONSE_BODY",
    "DefinitionImmutable",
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

test("model preparation errors name the setting to correct without echoing external text", () => {
  const cases = [
    ["ModelVerificationRequired", /入力計数.*総出力/],
    ["ModelFixedSnapshotRequired", /モデルID.*日付/],
    ["ModelCapabilitiesChanged", /能力.*上限/],
    ["ModelSourceRequired", /根拠/],
    ["ModelApiFormatInvalid", /API形式.*OpenAI互換 Chat Completions/],
    ["SendingDisabled", /外部送信を有効にする/],
    ["RouteApprovalRequired", /送信経路を確認/],
    ["WorldBudgetUnconfigured", /世界の予算設定/],
  ];
  for (const [code, guidance] of cases)
    assert.match(resourceErrorMessage(code), guidance);
});
