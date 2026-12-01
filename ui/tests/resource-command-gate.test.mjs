import test from "node:test";
import assert from "node:assert/strict";
import { ResourceCommandGate } from "../../.test-build/resourceCommandGate.js";
test("interrupting an older read prevents its waiting write from being sent", async () => {
  const gate = new ResourceCommandGate();
  const calls = [];
  let release;
  const read = new Promise((resolve) => {
    release = resolve;
  });
  const command = gate.run(
    () => read,
    async () => {
      calls.push("write");
    },
    async () => {
      calls.push("refresh");
    },
  );
  gate.interrupt();
  release();
  assert.equal(await command, "interrupted");
  assert.deepEqual(calls, []);
});
test("a sent command is not duplicated and its saved result is read after interruption", async () => {
  const gate = new ResourceCommandGate();
  const calls = [];
  let release;
  const sent = new Promise((resolve) => {
    release = resolve;
  });
  const command = gate.run(
    async () => {},
    async () => {
      calls.push("write");
      await sent;
    },
    async () => {
      calls.push("refresh");
    },
  );
  await Promise.resolve();
  assert.equal(
    await gate.run(
      async () => {},
      async () => {
        calls.push("duplicate");
      },
      async () => {},
    ),
    "busy",
  );
  gate.interrupt();
  release();
  assert.equal(await command, "interrupted");
  assert.deepEqual(calls, ["write", "refresh"]);
  await assert.rejects(
    gate.run(
      async () => {},
      async () => {
        calls.push("failed-once");
        throw new Error("failure");
      },
      async () => {},
    ),
  );
  assert.deepEqual(calls, ["write", "refresh", "failed-once"]);
  assert.equal(
    await gate.run(
      async () => {},
      async () => {
        calls.push("new-intent");
      },
      async () => {},
    ),
    "completed",
  );
});
