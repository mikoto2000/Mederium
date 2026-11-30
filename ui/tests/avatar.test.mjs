import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { AgentAvatar } from "../../.test-build/AgentAvatar.js";
import { AgentEditor } from "../../.test-build/App.js";
import { SimulationPanel } from "../../.test-build/SimulationPanel.js";
import { ManagementHub } from "../../.test-build/ManagementHub.js";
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
    h(AgentEditor, {
      value: agent,
      worldId: "w",
      profiles: [],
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
    timeline: [
      {
        sequence: 1,
        turnNumber: 1,
        kind: "UtterancePublished",
        speakerId: "a",
        speaker: agent.name,
        text: "花が咲いたね",
      },
    ],
  };
  const html = renderToStaticMarkup(
    h(SimulationPanel, {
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
    h(ManagementHub, {
      snapshot: {
        memberships: [],
        catalog: {
          world: null,
          place: null,
          agents: [agent],
          connections: [],
          profiles: [],
        },
      },
      busy: false,
      onNavigate: () => {},
      onMember: () => {},
    }),
  );
  assert.match(card, /<img /);
});
