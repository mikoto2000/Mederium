// Trusted developer fixture only, compiled into the optional verification bin.
// The production app has no evaluator/report command. Only fake keys are used.
(async () => {
  const seed = window.__MEDERIUM_SECRET_PROOF;
  const invoke = window.__TAURI_INTERNALS__.invoke;
  const raw = async (command, value) => {
    const bytes = new TextEncoder().encode(JSON.stringify(value));
    try { return await invoke(command, bytes); }
    finally { bytes.fill(0); }
  };
  let passed = false;
  try {
    let snapshot;
    for (let attempt = 0; attempt < 100; attempt++) {
      snapshot = await invoke("snapshot");
      if (snapshot.browserStorageDisabled) break;
      await new Promise(resolve => setTimeout(resolve, 50));
    }
    if (!snapshot.browserStorageDisabled || !snapshot.credentialStorageEnabled || snapshot.realInferenceEnabled) throw 0;
    const envelope = { commandId: seed.setCommand, connectionId: seed.connectionId, connectionRevision: 1, credentialRevision: 0, secret: seed.dummy };
    for (const field of ["commandId", "connectionId", "connectionRevision", "credentialRevision"]) {
      let rejected = false;
      try { await raw("set_credential", { ...envelope, [field]: seed.dummy }); }
      catch (error) { rejected = error === "InvalidInput" && !String(error).includes(seed.dummy); }
      if (!rejected) throw 0;
    }
    for (const invalid of [{ ...envelope, unexpected: seed.dummy }, { ...envelope, secret: [seed.dummy] }]) {
      let rejected = false;
      try { await raw("set_credential", invalid); }
      catch (error) { rejected = error === "InvalidInput"; }
      if (!rejected) throw 0;
    }
    let jsonRejected = false;
    try { await invoke("set_credential", envelope); }
    catch (error) { jsonRejected = error === "InvalidInput"; }
    if (!jsonRejected) throw 0;
    const stored = await raw("set_credential", envelope);
    if (stored.revision !== 1 || stored.replayed) throw 0;
    snapshot = await invoke("snapshot");
    if (JSON.stringify(snapshot).includes(seed.dummy)) throw 0;
    if (snapshot.credentialStates.find(state => state.connectionId === seed.connectionId)?.metadata.state !== "Stored") throw 0;
    const replay = await raw("set_credential", { ...envelope, secret: "DIFFERENT-DUMMY-NOT-A-KEY" });
    if (!replay.replayed || replay.revision !== 1) throw 0;
    let noReader = false;
    try { await invoke("get_credential", { connectionId: seed.connectionId }); }
    catch { noReader = true; }
    if (!noReader) throw 0;
    const removed = await raw("delete_credential", { commandId: seed.deleteCommand, connectionId: seed.connectionId, connectionRevision: 1, credentialRevision: 1 });
    if (removed.revision !== 2 || removed.cleanupPending) throw 0;
    snapshot = await invoke("snapshot");
    const state = snapshot.credentialStates.find(state => state.connectionId === seed.connectionId);
    if (state?.metadata.state !== "Empty" || state.metadata.revision !== 2 || JSON.stringify(snapshot).includes(seed.dummy)) throw 0;
    passed = true;
  } catch {
    // Do not stringify a native/JS exception or a payload into DOM/logs/results.
  }
  const banner = document.createElement("p");
  banner.textContent = passed ? "G1 native WebView checks PASS · dummy key only" : "G1 native WebView checks FAILED · inspect sanitized evidence";
  document.body.prepend(banner);
  document.title = passed ? "MEDERIUM_SECRET_PROOF_PASS" : "MEDERIUM_SECRET_PROOF_FAIL";
})();
