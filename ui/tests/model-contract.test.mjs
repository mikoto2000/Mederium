import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { ModelContractForm } from "../../.test-build/ModelContractPanel.js";

const profile = {
  id: "profile",
  connectionId: "connection",
  modelId: "fixture",
  revision: 3,
  billingClass: "VerifiedNoCharge",
  source: "manual",
  confirmedAt: "2026-11-28T00:00:00Z",
};
test("unknown or mismatching billing classifications explain the required model edit before save", () => {
  for (const billingClass of ["Unknown", "Paid"]) {
    const evidence = {
      source: "fictional self-managed server",
      confirmedAtMs: 0,
      expiresAtMs: 86400000,
    };
    const html = renderToStaticMarkup(
      React.createElement(ModelContractForm, {
        profile: { ...profile, billingClass },
        connectionRevision: 2,
        busy: false,
        canConfigure: true,
        save: () => {},
        setting: {
          id: "profile",
          profileRevision: 3,
          connectionRevision: 2,
          revision: 1,
          spec: {
            adapter: "CompatibleChatCompletions",
            outputParameter: "max_tokens",
            capabilities: evidence,
            estimation: {
              policy: "UnverifiedUtf8Bytes",
              bytesPerToken: 4,
              fixedOverheadTokens: 128,
              safetyMarginTokens: 256,
              evidence,
            },
            pricing: { kind: "VerifiedNoCharge", evidence },
          },
        },
      }),
    );
    assert.match(html, /モデル設定.*課金特性/);
    assert.match(html, /<button[^>]*type="submit"[^>]*disabled=""/);
  }
});
test("model contract requires explicit pricing and shows the unverified token bound", () => {
  const html = renderToStaticMarkup(
    React.createElement(ModelContractForm, {
      profile,
      connectionRevision: 2,
      busy: false,
      canConfigure: false,
      save: () => {},
    }),
  );
  assert.match(html, /料金を確認できない/);
  assert.match(html, /上限保証が未確認/);
  assert.match(html, /name="source"/);
  assert.match(html, /料金・仕様を確認した資料やメモ（1,000バイト以内）/);
  assert.match(html, /数値ではなく/);
  assert.match(html, /自己管理サーバーの設定を確認/);
  assert.match(html, /公式の料金表・モデル仕様のURL/);
  assert.match(html, /aria-describedby="[^"]+"/);
  assert.doesNotMatch(
    html,
    /name="bytesPerToken"|name="overhead"|name="margin"/,
  );
  assert.match(html, /name="expires"/);
  assert.match(html, /disabled=""/);
  assert.doesNotMatch(html, /type="password"/);
});
test("fixed USD price stays an exact decimal string and source renders as text", () => {
  const evidence = {
    source: "<img src=x onerror=alert(1)>",
    confirmedAtMs: Date.parse(profile.confirmedAt),
    expiresAtMs: Date.parse("2026-12-28T00:00:00Z"),
  };
  const setting = {
    id: profile.id,
    profileRevision: 3,
    connectionRevision: 2,
    revision: 5,
    spec: {
      adapter: "CompatibleChatCompletions",
      outputParameter: "max_tokens",
      capabilities: evidence,
      estimation: {
        policy: "UnverifiedUtf8Bytes",
        bytesPerToken: 4,
        fixedOverheadTokens: 128,
        safetyMarginTokens: 256,
        evidence,
      },
      pricing: {
        kind: "FixedRequest",
        moneyPerRequest: "9007199.254740993",
        evidence,
      },
    },
  };
  const html = renderToStaticMarkup(
    React.createElement(ModelContractForm, {
      profile: { ...profile, billingClass: "Paid" },
      connectionRevision: 2,
      setting,
      busy: false,
      canConfigure: true,
      save: () => {},
    }),
  );
  assert.match(html, /9007199\.254740993/);
  assert.match(
    html,
    /<input(?=[^>]*name="moneyPerRequest")(?=[^>]*inputMode="decimal")[^>]*>/,
  );
  assert.match(html, /&lt;img/);
  assert.doesNotMatch(html, /<img|type="password"/);
});
