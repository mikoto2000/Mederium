import assert from "node:assert/strict";
import { EventEmitter } from "node:events";
import test from "node:test";
import {
  layoutResult,
  localLayoutPath,
  rejectLayoutConnect,
} from "../../scripts/resource_ui_diagnostics.mjs";

test("a reset while denying a proxy tunnel is recorded locally", () => {
  const socket = new EventEmitter();
  const issues = [];
  socket.end = (response) => {
    assert.match(response, /^HTTP\/1\.1 403 Forbidden/);
    socket.emit("error", Object.assign(new Error(), { code: "ECONNRESET" }));
  };
  rejectLayoutConnect(socket, (issue) => issues.push(issue));
  assert.deepEqual(issues, [{ phase: "proxy-refusal", code: "ECONNRESET" }]);
  const origin = "http://127.0.0.1:12345";
  assert.equal(
    localLayoutPath(origin + "/ui/src/ResourceApp.tsx", origin),
    "/ui/src/ResourceApp.tsx",
  );
  assert.equal(
    localLayoutPath(
      "/ui/tests/fixtures/resource-ui.html?html-proxy&index=0.js",
      origin,
    ),
    "/ui/tests/fixtures/resource-ui.html?html-proxy&index=0.js",
  );
  assert.equal(localLayoutPath("http://example.invalid/", origin), null);
  assert.equal(localLayoutPath("http://127.0.0.1:12346/", origin), null);
});

test("an incomplete browser capture retains the latest fixture stage and error code", () => {
  const result = layoutResult(
    "reasoning",
    '<pre id="resource-ui-result" hidden="" data-stage="reasoning-open-4-reasoning-model-1-current-form"></pre>',
    Object.assign(new Error(), { code: "ECONNRESET" }),
    [],
  );
  assert.deepEqual(result, {
    scene: "reasoning",
    passed: false,
    failure: {
      phase: "browser",
      code: "ECONNRESET",
      stage: "reasoning-open-4-reasoning-model-1-current-form",
    },
  });
});

test("a fixture document interruption cannot report a pass", () => {
  const result = layoutResult(
    "reasoning",
    '<pre id="resource-ui-result">{"scene":"reasoning","passed":true}</pre>',
    null,
    [{ phase: "fixture-document", code: "response-closed" }],
  );
  assert.equal(result.passed, false);
  assert.equal(result.failure.phase, "fixture-document");
});
