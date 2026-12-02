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
test("new resident registration explains a single optional assessment and can remain pending", () => {
  const html = render(ResourceResidentEditor, {
    worldId: "w",
    profiles: [],
    busy: false,
    save: () => {},
  });
  assert.match(html, /name="assessWhenReady"/);
  assert.doesNotMatch(html, /name="assessWhenReady"[^>]*checked/);
  assert.match(html, /1回だけ/);
  assert.match(html, /外部送信/);
  assert.match(html, /準備待ち/);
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
