import assert from "node:assert/strict";
import test from "node:test";
import { TauriCompanionAdapter } from "../../.test-build/platform/companionTauri.js";

const target = { worldId: "world", placeId: "place" };
const request = { mode: "diary", from: null, through: null };
const modelProfileId = "66666666-6666-4666-8666-666666666666";
const connectionId = "55555555-5555-4555-8555-555555555555";
const hold = {
  code: "GateClosed",
  guidance: {
    kind: "connectionHold",
    profileId: modelProfileId,
    profileRevision: 2,
    connectionId,
    connectionRevision: 3,
    reason: "Transport",
  },
};

test("companion preparation accepts only scoped, allowlisted hold guidance", async () => {
  let error = { ...hold, raw: "sensitive fixture material" };
  const service = new TauriCompanionAdapter(async () => {
    throw error;
  });
  for (const action of ["review", "send"]) {
    await assert.rejects(
      service[action](target, request, modelProfileId),
      (result) => {
        assert.deepEqual(result, hold);
        return true;
      },
    );
  }
  error = {
    ...hold,
    guidance: { ...hold.guidance, reason: "sensitive fixture material" },
  };
  await assert.rejects(
    service.review(target, request, modelProfileId),
    (result) => {
      assert.deepEqual(result, {
        ...hold,
        guidance: { ...hold.guidance, reason: null },
      });
      return true;
    },
  );
  error = { ...hold, guidance: { ...hold.guidance, profileId: connectionId } };
  await assert.rejects(
    service.review(target, request, modelProfileId),
    (result) => result === "GateClosed",
  );
  error = { code: "BudgetInsufficient", guidance: hold.guidance };
  await assert.rejects(
    service.send(target, request, modelProfileId),
    (result) => result === "BudgetInsufficient",
  );
});

test("individual approval keeps only a confirmed conditions change or expiry", async () => {
  let reply;
  const service = new TauriCompanionAdapter(async () => {
    throw reply;
  });
  const cases = [
    ["Conflict", "conditionsChanged"],
    ["GateClosed", "reviewExpired"],
  ];
  for (const [code, kind] of cases) {
    reply = { code, guidance: { kind, raw: "private fixture text" } };
    await assert.rejects(service.approve("review"), (error) => {
      assert.deepEqual(error, { code, guidance: { kind } });
      return true;
    });
  }
  for (const [raw, expected] of [
    [hold, "GateClosed"],
    [{ code: "Conflict", guidance: { kind: "busy" } }, "Conflict"],
    [{ code: "Conflict", guidance: { kind: "reviewExpired" } }, "Conflict"],
    ["GateClosed", "GateClosed"],
  ]) {
    reply = raw;
    await assert.rejects(
      service.approve("review"),
      (error) => error === expected,
    );
  }
});
