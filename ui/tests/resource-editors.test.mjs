import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import {
  ResourceWorldEditor,
  ResourceResidentEditor,
  ResourceTokenSettings,
} from "../../.test-build/ResourceEditors.js";
const render = (component, props) =>
  renderToStaticMarkup(React.createElement(component, props));
test("sample registration lets users edit all draft definitions before one batch confirmation", async () => {
  const { ResourceSampleEditor } =
    await import("../../.test-build/ResourceEditors.js");
  const html = render(ResourceSampleEditor, {
    value: {
      world: { name: "世界案", markdown: "WORLD案" },
      place: { name: "場の案", markdown: "PLACE案" },
      agents: [
        { name: "アリス", markdown: "SOUL一" },
        { name: "ボブ", markdown: "SOUL二" },
        { name: "キャロル", markdown: "SOUL三" },
      ],
    },
    busy: false,
    save: async () => true,
  });
  assert.match(html, /WORLD案/);
  assert.match(html, /SOUL一/);
  assert.equal((html.match(/<textarea/g) ?? []).length, 5);
  assert.doesNotMatch(html, /readOnly|disabled=/);
  assert.match(html, /この内容で登録確定/);
});
test("registered resource definitions remain read-only while names and models remain editable", () => {
  const world = render(ResourceWorldEditor, {
    value: {
      id: "w",
      name: "世界",
      markdown: "固定した世界",
      revision: 1,
      intervalSeconds: 180,
    },
    busy: false,
    save: () => {},
  });
  assert.match(world, /固定した世界/);
  assert.match(world, /readOnly=""/);
  assert.match(world, /name="name"/);
  const resident = render(ResourceResidentEditor, {
    value: { id: "a", name: "アリス", markdown: "固定したSOUL", revision: 1 },
    worldId: "w",
    profiles: [],
    busy: false,
    save: () => {},
  });
  assert.match(resident, /固定したSOUL/);
  assert.match(resident, /readOnly=""/);
  assert.doesNotMatch(
    resident,
    /assessWhenReady|capacity|MEMORY|Requests|課金分類/,
  );
});
test("new resident registration offers both initial evaluations independently and defaults to zero", () => {
  const html = render(ResourceResidentEditor, {
    worldId: "w",
    profiles: [],
    busy: false,
    save: () => {},
  });
  assert.match(html, /name="assessWhenReady"/);
  assert.doesNotMatch(html, /name="assessWhenReady"[^>]*checked/);
  assert.match(html, /name="assessMemoryTraits"/);
  assert.doesNotMatch(html, /name="assessMemoryTraits"[^>]*checked/);
  assert.match(html, /最大0回/);
  assert.match(html, /1回だけ/);
  assert.match(html, /外部送信/);
  assert.match(html, /準備待ち/);
});
test("world budget settings expose notification enable and threshold without implying a money cap", () => {
  const html = render(ResourceTokenSettings, {
    value: {
      mode: "Capped",
      limit: "1000",
      cycle: "Manual",
      timezone: "UTC",
      alertEnabled: false,
      alertThreshold: 33,
    },
    busy: false,
    save: async () => true,
  });
  assert.match(html, /name="alertEnabled"/);
  assert.match(html, /name="alertThreshold"[^>]*value="33"/);
  assert.match(html, /API利用料金そのものの上限ではありません/);
});
test("world token settings preserve exact decimal strings without legacy wallets", () => {
  const html = render(ResourceTokenSettings, {
    value: {
      mode: "Capped",
      limit: "9007199254740993",
      cycle: "Manual",
      timezone: "UTC",
    },
    busy: false,
    save: () => {},
  });
  assert.match(html, /9007199254740993/);
  assert.match(html, /上限なし/);
  assert.match(html, /API利用料金/);
  assert.doesNotMatch(html, /Requests|住人別予算|ナノドル|name="money"/);
});
test("resident model confirmation identifies the current recipient before external sending", () => {
  const html = render(ResourceResidentEditor, {
    value: {
      id: "a",
      worldId: "w",
      name: "アリス",
      markdown: "固定SOUL",
      revision: 1,
      modelProfileId: "p",
    },
    worldId: "w",
    profiles: [{ id: "p", connectionId: "c", modelId: "fixed-2026-01-01" }],
    connections: [
      { id: "c", name: "確認した接続", url: "https://api.openai.com/v1" },
    ],
    busy: false,
    save: () => {},
  });
  assert.match(html, /確認した接続/);
  assert.match(html, /https:\/\/api.openai.com\/v1/);
});

test("world vigor exposes three qualitative choices without energy capacity or rates", async () => {
  const { ResourceVigorSettings } =
    await import("../../.test-build/ResourceEditors.js");
  let calls = 0;
  const html = render(ResourceVigorSettings, {
    value: "Moderate",
    busy: false,
    save: () => {
      calls++;
    },
  });
  assert.match(html, /世界の活気/);
  for (const label of ["のんびり", "ほどほど", "にぎやか"])
    assert.ok(html.includes(label));
  assert.equal((html.match(/<option /g) ?? []).length, 3);
  assert.match(html, /value="Moderate" selected/);
  assert.doesNotMatch(
    html,
    /capacity|recoveryRate|REST|MAINTENANCE|%|最大容量|回復率/,
  );
  assert.equal(calls, 0);
});

test("registration selects the configured model and saved residents keep their own preference", () => {
  const props = {
    worldId: "w",
    defaultModelProfileId: "default",
    profiles: [
      { id: "default", connectionId: "local", modelId: "same-model" },
      { id: "individual", connectionId: "remote", modelId: "same-model" },
    ],
    connections: [
      { id: "local", name: "Local", url: "http://127.0.0.1:8000/v1" },
      { id: "remote", name: "Remote", url: "https://example.invalid/v1" },
    ],
    busy: false,
  };
  const draft = render(ResourceResidentEditor, props);
  assert.match(draft, /value="" selected="">既定のモデルを使う/);
  assert.match(draft, /value="default">Local.*same-model/);
  assert.match(draft, /value="individual">Remote.*same-model/);
  assert.doesNotMatch(
    draft,
    /name="assess(?:WhenReady|MemoryTraits)"[^>]*checked/,
  );
  assert.match(
    draft,
    /既定のモデルの送信先: Local · http:\/\/127\.0\.0\.1:8000\/v1 \/ モデル: same-model（既定のモデルを使う）/,
  );
  assert.match(
    render(ResourceResidentEditor, { ...props, defaultModelProfileId: null }),
    /既定のモデルは未設定です。/,
  );
  const value = { id: "a", name: "A", markdown: "", revision: 1 };
  assert.match(
    render(ResourceResidentEditor, {
      ...props,
      value: { ...value, modelProfileId: "individual" },
    }),
    /value="individual" selected=""/,
  );
  assert.match(
    render(ResourceResidentEditor, { ...props, value }),
    /value="" selected=""/,
  );
  const retired = render(ResourceResidentEditor, {
    ...props,
    profiles: [],
    value: { ...value, modelProfileId: "individual" },
  });
  assert.match(retired, /role="alert">選んだモデルは利用できなくなりました/);
  assert.match(retired, /<button disabled="">住人の設定を保存/);
});
