import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { AgentAvatar, importAvatar } from "../../.test-build/AgentAvatar.js";
import { ResourceResidentEditor } from "../../.test-build/ResourceEditors.js";
import { ResourceObserver } from "../../.test-build/ResourceObserver.js";
import { ResourceManagement } from "../../.test-build/ResourceManagement.js";
const h = React.createElement;
const icon = "data:image/png;base64,iVBORw0KGgo=";
const agent = {
  id: "a",
  worldId: "w",
  name: "アリス",
  markdown: "",
  revision: 1,
  modelProfileId: null,
  iconDataUrl: icon,
};
test("oversized PNG and JPEG headers are rejected before browser decoding", async () => {
  const png = new Uint8Array(24);
  png.set([137, 80, 78, 71, 13, 10, 26, 10]);
  new DataView(png.buffer).setUint32(16, 100000);
  new DataView(png.buffer).setUint32(20, 1);
  const jpeg = new Uint8Array([
    255, 216, 255, 192, 0, 17, 8, 255, 255, 255, 255, 3, 1, 0, 0, 2, 0, 0, 3, 0,
    0,
  ]);
  for (const bytes of [png, jpeg]) {
    await assert.rejects(
      () => importAvatar(new File([bytes], "fixture")),
      /4,096ピクセル以内/,
    );
  }
});
test("avatars stay local, have initials without an image and can be registered or removed", () => {
  for (const input of [
    null,
    "https://example.invalid/a",
    "data:image/svg+xml,<svg/>",
  ]) {
    const html = renderToStaticMarkup(
      h(AgentAvatar, { name: "アリス", iconDataUrl: input }),
    );
    assert.match(html, /ア/);
    assert.doesNotMatch(html, /<img|https:|<svg/);
  }
  const editor = renderToStaticMarkup(
    h(ResourceResidentEditor, {
      value: agent,
      worldId: "w",
      profiles: [],
      connections: [],
      busy: false,
      save: () => {},
    }),
  );
  assert.match(editor, /type="file"[^>]*accept="image\/png,image\/jpeg"/);
  assert.match(editor, /アイコンを削除/);
  assert.match(editor, /5MB以内/);
});
test("a resident portrait appears in management, the lounge and left of their message by identity", () => {
  const simulation = {
    lifecycle: "Stopped",
    runIntent: false,
    turnNumber: 1,
    waitingMillis: null,
    allowedControls: ["start"],
    agents: [{ ...agent, energy: 100 }],
    settings: { worldTokens: null },
    catalog: { agents: [agent] },
    memberships: [{ agentId: "a", present: true }],
    residents: [
      { id: "a", activity: null, gauge: { ratio: 1, label: "普段どおり" } },
    ],
    themes: [],
    timeline: [
      {
        sequence: 1,
        sequenceKey: "1",
        turnNumber: 1,
        kind: "UtterancePublished",
        speakerId: "a",
        speaker: agent.name,
        text: "花が咲いたね",
      },
    ],
  };
  const html = renderToStaticMarkup(
    h(ResourceObserver, {
      snapshot: simulation,
      residents: [agent],
      busy: false,
      onControl: async () => true,
      onTheme: async () => true,
    }),
  );
  assert.equal((html.match(/<img /g) ?? []).length, 2);
  assert.match(html, /class="utterance"><span class="resident-avatar"/);
  const card = renderToStaticMarkup(
    h(ResourceManagement, {
      page: "residents",
      snapshot: {
        memberships: [],
        catalog: {
          world: null,
          place: null,
          agents: [agent],
          connections: [],
          profiles: [],
        },
        editingCatalog: {
          world: { id: "w", name: "世界", revision: 1 },
          place: null,
          agents: [agent],
          connections: [],
          profiles: [],
        },
        editingMemberships: [],
        residents: [],
        pending: [],
        credentialStates: [],
        memoryNotices: [],
        accountingExecutions: [],
        settings: { worldTokens: null, nativeMode: false },
      },
      busy: false,
      onNavigate: () => {},
      onMember: () => {},
      service: {},
      command: async () => true,
    }),
  );
  assert.match(card, /<img /);
});
