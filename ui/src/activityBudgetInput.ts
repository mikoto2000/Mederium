import type { ActivityBudget } from "./application.js";
export function activityBudgetInput(
  id: string,
  previous: ActivityBudget | undefined,
  fields: Pick<ActivityBudget, "unit" | "refill" | "capacity">,
  timezone: string,
  newId: () => string = () => crypto.randomUUID(),
): ActivityBudget {
  const fresh =
    !previous ||
    previous.unit !== fields.unit ||
    previous.refill !== fields.refill;
  return {
    id,
    accountId: fresh ? newId() : previous.accountId,
    ...fields,
    timezone,
    newAccount: fresh,
    revision: previous?.revision ?? 0,
  };
}
