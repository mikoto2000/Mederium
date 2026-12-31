import assert from "node:assert/strict";
import { EventEmitter } from "node:events";
import { readFileSync } from "node:fs";
import test from "node:test";
import {
  fixtureDocumentDiagnostics,
  layoutDocuments,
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

function installDocumentMonitor(getActive) {
  let middleware;
  fixtureDocumentDiagnostics(getActive).configureServer({
    middlewares: {
      use(handler) {
        middleware = handler;
      },
    },
  });
  return (url) => {
    const response = new EventEmitter();
    let forwarded = false;
    middleware({ url }, response, () => {
      forwarded = true;
    });
    assert.equal(forwarded, true);
    return response;
  };
}

test("a direct fixture reports early closure only for its document", () => {
  const scene = "reasoning";
  const documents = layoutDocuments(1182, scene);
  const active = { documents, issues: [] };
  const request = installDocumentMonitor(() => active);
  const finished = request(documents.entry);
  finished.writableFinished = true;
  finished.emit("close");
  request(documents.entry + "&html-proxy&index=0.js").emit("close");
  assert.deepEqual(active.issues, []);

  request(documents.entry).emit("close");
  assert.deepEqual(active.issues, [
    { phase: "fixture-document", code: "response-closed", document: "direct" },
  ]);
  const result = layoutResult(
    scene,
    '<pre id="resource-ui-result">{"scene":"reasoning","passed":true}</pre>',
    null,
    active.issues,
  );
  assert.equal(result.passed, false);
  assert.equal(result.failure.phase, "fixture-document");
});

test("the 390px run detects either wrapper or iframe document interruption", () => {
  const scene = "navigation";
  const documents = layoutDocuments(390, scene);
  const wrapper = readFileSync(
    new URL("./fixtures/resource-ui-narrow.html", import.meta.url),
    "utf8",
  );
  const frameSource = wrapper.match(/frame\.src = "([^"]+)"/)[1];
  const entry = new URL(documents.entry, "http://127.0.0.1");
  const frame = new URL(frameSource, entry);
  assert.equal(entry.pathname, "/ui/tests/fixtures/resource-ui-narrow.html");
  assert.equal(documents.iframe, frame.pathname + frame.search);

  for (const role of ["wrapper", "iframe"]) {
    const active = { documents, issues: [] };
    const request = installDocumentMonitor(() => active);
    request(role === "wrapper" ? documents.entry : documents.iframe).emit(
      "close",
    );
    assert.deepEqual(active.issues, [
      { phase: "fixture-document", code: "response-closed", document: role },
    ]);
    assert.equal(
      layoutResult(
        scene,
        '<pre id="resource-ui-result">{"scene":"navigation","passed":true}</pre>',
        null,
        active.issues,
      ).passed,
      false,
    );
  }
});

test("an interrupted document response stays with the run that requested it", () => {
  const prior = { documents: layoutDocuments(1182, "reasoning"), issues: [] };
  const next = { documents: layoutDocuments(500, "reasoning"), issues: [] };
  let active = prior;
  const request = installDocumentMonitor(() => active);
  const response = request(prior.documents.entry);
  active = next;
  response.emit("close");
  assert.equal(prior.issues.length, 1);
  assert.deepEqual(next.issues, []);
});
