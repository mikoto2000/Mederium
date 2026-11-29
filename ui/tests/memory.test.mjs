import test from "node:test";
import assert from "node:assert/strict";
import React from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { MemoryPanel } from "../../.test-build/MemoryPanel.js";

test("normal memory operations render metadata and fixed causes without private bodies", () => {
  const html = renderToStaticMarkup(
    React.createElement(MemoryPanel, {
      agents: [{ id: "a", name: "ルナ" }],
      records: [
        {
          agentId: "a",
          headRevision: 2,
          retainedTurns: 80,
          compactedThrough: 20,
          jobId: "job",
          status: "BudgetWaiting",
          startedSteps: 3,
          failure: "MemoryInputCountUnavailable",
          summary: "PRIVATE-MEMORY-SENTINEL",
          prompt: "PRIVATE-PROMPT-SENTINEL",
        },
      ],
    }),
  );
  assert.match(html, /ルナ/);
  assert.match(html, /80/);
  assert.match(html, /入力計数/);
  assert.doesNotMatch(html, /PRIVATE-/);
});
test("an unrecognized failure is not reflected into normal UI", () => {
  const html = renderToStaticMarkup(
    React.createElement(MemoryPanel, {
      agents: [],
      records: [
        {
          agentId: "a",
          headRevision: 0,
          retainedTurns: 100,
          compactedThrough: 0,
          jobId: "job",
          status: "ResultMissing",
          startedSteps: 1,
          failure: "PRIVATE-UNTRUSTED-ERROR",
        },
      ],
    }),
  );
  assert.doesNotMatch(html, /PRIVATE-/);
  assert.match(html, /復旧/);
});
