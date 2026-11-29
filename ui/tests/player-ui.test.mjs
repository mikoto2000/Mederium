import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { WorldEditor, AgentEditor } from "../../.test-build/App.js";
import { ManagementHub } from "../../.test-build/ManagementHub.js";
import { EnergyBadge } from "../../.test-build/EnergyBadge.js";
import { ReconciliationPanel } from "../../.test-build/ReconciliationPanel.js";
const render = (component, props) =>
  renderToStaticMarkup(React.createElement(component, props));

test("world and resident editing exclude memory machinery and raw verification enums", () => {
  const world = render(WorldEditor, {
    busy: false,
    save: () => {},
    value: {
      id: "w",
      name: "世界",
      markdown: "背景",
      revision: 1,
      intervalSeconds: 180,
      memoryTurns: 100,
      compressionPercent: 20,
    },
  });
  assert.match(world, /会話の間隔/);
  assert.doesNotMatch(
    world,
    /name="memory"|name="ratio"|圧縮|最大記憶ターン|<details/,
  );
  const agent = render(AgentEditor, {
    busy: false,
    save: () => {},
    worldId: "w",
    profiles: [
      { id: "p", modelId: "fixture", verification: "UnverifiedPrivateCode" },
    ],
  });
  assert.doesNotMatch(agent, /UnverifiedPrivateCode|MEMORY|世代|<details/);
});
test("world-facing energy is native data, including zero, and is visible on resident cards", () => {
  const html = render(ManagementHub, {
    snapshot: {
      catalog: {
        world: null,
        place: null,
        connections: [],
        profiles: [],
        agents: [{ id: "a", name: "アリス" }],
      },
      budgets: {
        accounts: [
          { agentId: "a", scope: "activity", active: true, energy: 42 },
        ],
      },
    },
    busy: false,
    onNavigate: () => {},
    onMember: () => {},
  });
  assert.match(html, /aria-label="アリスの元気"[^>]*value="42"/);
  assert.match(render(EnergyBadge, { name: "アリス", value: 0 }), /value="0"/);
  assert.doesNotMatch(render(EnergyBadge, { name: "アリス" }), /<meter/);
});
test("settled usage stays readable without permanent manual recovery forms", () => {
  const html = render(ReconciliationPanel, {
    records: [
      {
        executionId: "e",
        revision: 1,
        actorName: "アリス",
        purpose: "Summary",
        accounts: [
          {
            scope: "activity",
            unit: "requests",
            state: "Settled",
            reserved: "1",
            held: "0",
            accounted: "1",
          },
        ],
      },
    ],
    busy: false,
    canConfigure: true,
    onSave: async () => true,
  });
  assert.match(html, /利用明細/);
  assert.doesNotMatch(html, /確認した根拠|name="requests"/);
});

test("an ordinary pending reservation does not offer manual reconciliation", () => {
  const html = render(ReconciliationPanel, {
    records: [
      {
        executionId: "e",
        revision: 1,
        resultStatus: "Pending",
        accounts: [
          {
            scope: "activity",
            unit: "requests",
            state: "Held",
            reserved: "1",
            held: "1",
            accounted: "0",
          },
        ],
      },
    ],
    busy: false,
    canConfigure: false,
    onSave: async () => true,
  });
  assert.match(html, /利用明細/);
  assert.doesNotMatch(html, /name="requests"|確認した根拠/);
});
