export function layoutDocuments(width, scene) {
  const fixture = "/ui/tests/fixtures/resource-ui.html?scene=" + scene;
  if (width >= 500) return { entry: fixture, iframe: null };
  return {
    entry: "/ui/tests/fixtures/resource-ui-narrow.html",
    iframe: fixture + "&viewport=390",
  };
}

export function fixtureDocumentDiagnostics(getActive) {
  return {
    name: "resource-ui-fixture-documents",
    configureServer(vite) {
      vite.middlewares.use((request, response, next) => {
        const active = getActive();
        if (!active) return next();
        const { entry, iframe } = active.documents;
        let document;
        if (request.url === entry) document = iframe ? "wrapper" : "direct";
        else if (request.url === iframe) document = "iframe";
        if (document) {
          response.once("close", () => {
            if (!response.writableFinished) {
              active.issues.push({
                phase: "fixture-document",
                code: "response-closed",
                document,
              });
            }
          });
        }
        next();
      });
    },
  };
}

export function localLayoutPath(target, origin) {
  if (!target || !origin) return null;
  const relative = target.startsWith(origin + "/")
    ? target.slice(origin.length)
    : target;
  return relative.startsWith("/") && !relative.startsWith("//")
    ? relative
    : null;
}

export function rejectLayoutConnect(socket, record) {
  // CONNECT leaves Node's HTTP parser. Handle errors on the handed-off socket.
  socket.once("error", (error) =>
    record({ phase: "proxy-refusal", code: error.code ?? error.name }),
  );
  socket.end("HTTP/1.1 403 Forbidden\r\nConnection: close\r\n\r\n");
}

export function layoutResult(scene, stdout, error, issues) {
  const field = stdout.match(
    /<pre id="resource-ui-result"([^>]*)>([^<]*)<\/pre>/,
  );
  const stage = field?.[1].match(/\bdata-stage="([^"]*)"/)?.[1] ?? null;
  const failed = (phase, code) => ({
    scene,
    passed: false,
    failure: { phase, code, stage },
  });
  if (error)
    return failed(
      "browser",
      error.code ?? (error.killed ? "wall-time-limit" : "launch-or-exit"),
    );
  const interruption = issues.find(({ phase }) => phase === "fixture-document");
  if (interruption) return failed(interruption.phase, interruption.code);
  if (!field?.[2]) return failed("result", "missing-fixture-result");
  try {
    const result = JSON.parse(
      field[2].replaceAll("&quot;", '"').replaceAll("&amp;", "&"),
    );
    if (result?.scene === scene && typeof result.passed === "boolean")
      return result;
  } catch {
    // Keep the same diagnostic shape for a truncated or malformed result.
  }
  return failed("result", "invalid-fixture-result");
}
