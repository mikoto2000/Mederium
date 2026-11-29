import test from "node:test";
import assert from "node:assert/strict";
import { activityBudgetInput } from "../../.test-build/activityBudgetInput.js";
import { retainSetupFocus } from "../../.test-build/SetupFocus.js";

test("repeated explicit method changes never reuse the active account even when each revision is one", () => {
  let sequence = 0;
  const newId = () => `new-${++sequence}`;
  const old = {
    id: "alice",
    accountId: "old",
    unit: "requests",
    refill: "manual",
    capacity: "100",
    timezone: "UTC",
    revision: 1,
    newAccount: false,
  };
  const tokens = activityBudgetInput(
    "alice",
    old,
    { unit: "tokens", refill: "manual", capacity: "100" },
    "UTC",
    newId,
  );
  const requests = activityBudgetInput(
    "alice",
    { ...tokens, revision: 1 },
    { unit: "requests", refill: "manual", capacity: "100" },
    "UTC",
    newId,
  );
  assert.notEqual(tokens.accountId, old.accountId);
  assert.notEqual(requests.accountId, tokens.accountId);
  assert.equal(requests.newAccount, true);
  assert.equal(requests.revision, 1);
  assert.equal(old.accountId, "old");
});
test("capacity edits keep the existing account and allocate no replacement", () => {
  const old = {
    id: "alice",
    accountId: "old",
    unit: "requests",
    refill: "manual",
    capacity: "100",
    timezone: "UTC",
    revision: 3,
    newAccount: false,
  };
  const edit = activityBudgetInput(
    "alice",
    old,
    { unit: "requests", refill: "manual", capacity: "200" },
    "UTC",
    () => {
      throw new Error("unnecessary new account");
    },
  );
  assert.equal(edit.accountId, "old");
  assert.equal(edit.newAccount, false);
  assert.equal(edit.capacity, "200");
  assert.equal(edit.revision, 3);
});
test("resolved native problems clear attention while other residents do not replace its identity", () => {
  const issue = {
    code: "BudgetUnavailable",
    target: "budget",
    targetId: "alice",
    agentName: "アリス",
  };
  assert.equal(retainSetupFocus(issue, []), null);
  assert.equal(retainSetupFocus(issue, [{ ...issue, targetId: "luna" }]), null);
  assert.equal(retainSetupFocus(issue, [{ ...issue }]), issue);
});
