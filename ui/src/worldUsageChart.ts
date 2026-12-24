import type { WorldUsagePoint } from "./resourceApplication.js";

export const tokenQuantity = new Intl.NumberFormat("ja-JP");

export function tokenPercent(basisPoints: bigint): string {
  const whole = tokenQuantity.format(basisPoints / 100n);
  const fraction = (basisPoints % 100n).toString().padStart(2, "0");
  return whole + "." + fraction + "%";
}

export function chartScale(
  points: WorldUsagePoint[],
  configuredLimit: string | null,
) {
  const capacity = BigInt(configuredLimit ?? "0");
  const limit = capacity > 0n ? capacity : null;
  let maximum = capacity > 0n ? capacity : 1n;
  for (const point of points) {
    const quantity = BigInt(point.consumed);
    if (quantity > maximum) maximum = quantity;
  }
  return { limit, maximum };
}

export function pointDetails(consumed: string, limit: bigint | null) {
  const quantity = BigInt(consumed);
  return {
    quantity: tokenQuantity.format(quantity),
    rate: limit === null ? null : tokenPercent((quantity * 10000n) / limit),
    overrun:
      limit !== null && quantity > limit
        ? tokenQuantity.format(quantity - limit)
        : null,
  };
}
