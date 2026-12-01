import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import {
  WorldEditor,
  AgentEditor,
  PlaceEditor,
  SampleEditor,
} from "../../.test-build/App.js";
const h = React.createElement;
const world = {
  id: "w",
  revision: 1,
  name: "世界",
  markdown: "<registered-world>",
  intervalSeconds: 180,
  memoryTurns: 100,
  compressionPercent: 20,
};
const agent = {
  id: "a",
  worldId: "w",
  revision: 1,
  name: "住人",
  markdown: "<registered-soul>",
  modelProfileId: null,
  iconDataUrl: null,
};
const common = { busy: false, save: () => {} };

test("registered WORLD and SOUL are readable with metadata controls but no body editor", () => {
  for (const [component, value, marker] of [
    [WorldEditor, world, "world"],
    [AgentEditor, agent, "soul"],
  ]) {
    const html = renderToStaticMarkup(
      h(component, { ...common, value, worldId: "w", profiles: [] }),
    );
    assert.doesNotMatch(html, /<textarea[^>]*name="markdown"/);
    assert.match(html, new RegExp(`&lt;registered-${marker}&gt;`));
    assert.match(html, /閲覧のみ/);
    assert.match(html, /name="name"/);
    assert.match(html, /設定を保存する/);
    assert.doesNotMatch(html, /登録を確定する/);
  }
});

test("draft definitions stay editable before explicit registration", () => {
  for (const component of [WorldEditor, AgentEditor]) {
    const html = renderToStaticMarkup(
      h(component, { ...common, worldId: "w", profiles: [] }),
    );
    assert.match(html, /<textarea[^>]*name="markdown"/);
    assert.match(html, /登録を確定する/);
    assert.match(html, /登録後は変更できません/);
  }
});

test("PLACE stays editable after registration and resident model and icon remain configurable", () => {
  const place = renderToStaticMarkup(
    h(PlaceEditor, {
      ...common,
      value: {
        id: "p",
        worldId: "w",
        revision: 1,
        name: "庭",
        markdown: "place",
      },
      worldId: "w",
    }),
  );
  assert.match(place, /<textarea[^>]*name="markdown"/);
  const resident = renderToStaticMarkup(
    h(AgentEditor, { ...common, value: agent, worldId: "w", profiles: [] }),
  );
  assert.match(resident, /<select[^>]*name="profile"/);
  assert.match(resident, /type="file"/);
});

test("sample definitions can be reviewed and edited before one explicit registration", () => {
  const definition = { name: "sample", markdown: "<draft>" };
  const html = renderToStaticMarkup(
    h(SampleEditor, {
      draft: {
        world: definition,
        place: definition,
        agents: [definition, definition, definition],
      },
      busy: false,
      save: () => {},
    }),
  );
  assert.equal((html.match(/<textarea/g) ?? []).length, 5);
  assert.match(html, /内容を確認して登録を確定する/);
  assert.match(html, /登録後は変更できません/);
});
