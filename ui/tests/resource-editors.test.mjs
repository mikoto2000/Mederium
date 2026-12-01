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
