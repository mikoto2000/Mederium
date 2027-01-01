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
  assert.match(
    resourceErrorMessage("UnsupportedResidentFile"),
    /元のファイルは変更せず/,
  );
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
    ["ModelApiFormatInvalid", /公式の入力計数.*API形式/],
    ["SendingDisabled", /外部送信を有効にする/],
    ["RouteApprovalRequired", /送信先を承認/],
    ["WorldBudgetUnconfigured", /接続とモデル.*送信先の承認/],
    [
      "MemoryBackgroundExceedsContext",
      /掲載待ち.*出力枠.*コンテキスト上限.*確定済みの記憶は保持/,
    ],
    ["MemoryContextStillTooLarge", /モデル情報.*コンテキスト上限と最大出力/],
  ];
  for (const [code, guidance] of cases)
    assert.match(resourceErrorMessage(code), guidance);
});

test("recovery errors give distinct next actions for a held connection and accounting review", () => {
  const held = resourceErrorMessage("ConnectionResponseCheckRequired");
  assert.match(held, /接続.*保留/);
  assert.match(held, /モデルの応答を確認.*記憶整理の復旧を開き直/);
  assert.doesNotMatch(held, /利用実績を確認/);
  const accounting = resourceErrorMessage("AccountingReviewRequired");
  assert.match(accounting, /期間と時計を確認/);
  assert.match(accounting, /確認が必要な利用/);
  assert.match(accounting, /明細/);
});
test("model deletion points a held companion usage to its current screen", () => {
  const text = resourceErrorMessage("CompanionModelInUse");
  assert.match(text, /このモデルに観察仲間の利用保留/);
  assert.match(text, /「利用量」の「観察仲間の利用量」/);
});
