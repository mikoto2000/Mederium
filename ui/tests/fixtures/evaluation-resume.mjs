import { createElement, useState } from "react";
import { createRoot } from "react-dom/client";
import { EvaluationResumeControls } from "../../src/EvaluationResumeControls.tsx";

const entries = [
  { id: "comparison-1", kind: "comparison", status: "stopped" },
  { id: "single-unknown", kind: "single", status: "unconfirmed" },
  { id: "single-done", kind: "single", status: "completed", generation: 3 },
  { id: "single-publish", kind: "single", status: "interrupted" },
  { id: "single-shortfall", kind: "single", status: "stopped" },
];

const decisions = {
  "comparison-1": { kind: "resume", confirmationId: "review-b1" },
  "single-unknown": { kind: "blocked", reason: "usageUnreported" },
  "single-done": { kind: "blocked", reason: "alreadyComplete" },
  "single-publish": { kind: "publish", confirmationId: "review-publication" },
  "single-shortfall": { kind: "blocked", reason: "capacityInsufficient" },
};

window.resumeCalls = [];

function Fixture() {
  const [page, setPage] = useState(0);
  const [preview, setPreview] = useState(null);
  return createElement(EvaluationResumeControls, {
    entries: page === 0 ? entries.slice(0, 2) : entries.slice(2),
    previousPage: page > 0,
    nextPage: page === 0,
    pending: false,
    preview,
    onPage(direction) {
      window.resumeCalls.push(["page", direction]);
      setPreview(null);
      setPage(direction === "next" ? 1 : 0);
    },
    onPreview(entry) {
      window.resumeCalls.push(["preview", entry.id]);
      setPreview({
        reference: { kind: entry.kind, id: entry.id },
        trialId: entry.kind === "comparison" ? "trial-b1" : entry.id,
        slot: entry.kind === "comparison" ? "B1" : null,
        status: entry.status,
        stopReason: "manual",
        progress: {
          normal: 2,
          remaining: entry.id === "single-publish" ? 0 : 2,
        },
        frozenConditions: "合成 WORLD / PLACE / 住人 / モデル",
        destination: "合成ローカル接続",
        remaining: {
          requests: 12,
          tokens: 2400,
          deadlineUtc: "2026-12-25T05:30:00Z",
        },
        decision: decisions[entry.id],
      });
    },
    onCancel() {
      window.resumeCalls.push(["cancel"]);
      setPreview(null);
    },
    onAction(action) {
      window.resumeCalls.push(["action", action]);
      setPreview(null);
    },
  });
}

createRoot(document.getElementById("root")).render(createElement(Fixture));
