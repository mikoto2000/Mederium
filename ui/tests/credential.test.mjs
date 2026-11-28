import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import {
  CredentialPanel,
  storeCredentialInput,
} from "../../.test-build/CredentialPanel.js";
test("credential editor never reads or renders a key and retains stopped/native availability gates", () => {
  const html = renderToStaticMarkup(
    React.createElement(CredentialPanel, {
      connection: {
        id: "c",
        revision: 2,
        name: "<img src=x>",
        authMode: "bearer",
      },
      metadata: {
        connectionId: "c",
        connectionRevision: 2,
        revision: 3,
        state: "RequiresRebind",
        cleanupPending: true,
      },
      enabled: false,
      canConfigure: true,
      busy: false,
      onStore: async () => false,
      onDelete: async () => false,
    }),
  );
  assert.match(html, /type="password"/);
  assert.match(html, /autoComplete="new-password"/);
  assert.match(html, /再登録/);
  assert.match(html, /後片付け/);
  assert.match(html, /name="confirmDeleteCredential"/);
  assert.match(html, /disabled=""/);
  assert.doesNotMatch(html, /<img|value="[^\"]+"|キーを表示|キーを取得/);
});
test("credential input is cleared before awaiting native IO and again on failure", async () => {
  const input = { value: "DUMMY-KEY-NEVER-REAL" };
  let calls = 0;
  await assert.rejects(
    storeCredentialInput(input, async (secret) => {
      calls++;
      assert.equal(secret, "DUMMY-KEY-NEVER-REAL");
      assert.equal(input.value, "");
      input.value = "unexpected-autofill";
      throw new Error("opaque native failure");
    }),
  );
  assert.equal(input.value, "");
  assert.equal(calls, 1);
});
