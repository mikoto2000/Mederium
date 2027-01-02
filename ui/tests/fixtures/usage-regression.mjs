export const usageStart = "2026-12-25T00:00";
export const usageEnd = "2026-12-26T00:00";
const startMs = Date.parse(usageStart + "Z");

export const usageWorld = "11111111-1111-4111-8111-111111111111";
export const farUsageWorld = "44444444-4444-4444-8444-444444444444";
export const numberedUsageWorlds = [
  { id: usageWorld, name: "庭の世界" },
  { id: "22222222-2222-4222-8222-222222222227", name: "庭の世界" },
  { id: "22222222-2222-4222-8222-222222222228", name: "庭の世界（1）" },
];

const attribution = {
  kind: "Observation",
  purpose: "Decision",
  profileId: "usage-profile",
  connectionId: "usage-connection",
  connectionName: "合成接続",
};

function usageRecord(id, minute, total, overrides = {}) {
  return {
    id,
    worldId: usageWorld,
    usage: {
      ...attribution,
      modelId: id,
      modelName: id,
      acceptedMs: String(startMs + minute * 60_000),
      placeScope: "World",
      placeId: null,
      placeName: null,
      transmission: "Response",
      settlement: "Settled",
      usageState: total === null ? "Missing" : "Partial",
      total,
      totalSource: total === null ? null : "Reported",
      input: null,
      output: null,
      inputSource: null,
      outputSource: null,
      cachedInput: null,
      reasoningOutput: null,
      ...overrides,
    },
  };
}

const companion = { kind: "Companion", purpose: "Diary" };
const unknown = {
  ...companion,
  transmission: "Unknown",
  settlement: "Unresolved",
  usageState: "Unresolved",
};

function recordedUsage(scenario, readDiary) {
  const chartRows = [
    usageRecord("接続先報告の合成モデル", 1, "250"),
    usageRecord("明細確認の合成モデル", 2, "750", { totalSource: "Statement" }),
    usageRecord("推定の合成モデル", 3, "250", { totalSource: "Estimated" }),
    usageRecord("欠測の合成モデル", 4, null),
  ];
  switch (scenario) {
    case "chart":
      return chartRows;
    case "chart-paging":
      return [
        ...chartRows,
        ...Array.from({ length: 47 }, (_, i) =>
          usageRecord("欠測 " + (i + 5), i + 5, null),
        ),
      ];
    case "legacy-adjustments":
      return [
        usageRecord("通常観察の合成モデル", 1, "1000"),
        usageRecord("観察仲間の合成モデル", 2, "40", companion),
      ];
    case "worlds":
      return numberedUsageWorlds.map(({ id }, index) => ({
        ...usageRecord(
          "世界 " + (index + 1) + " の合成モデル",
          1,
          String(10 + index),
          index === 1 ? companion : attribution,
        ),
        worldId: id,
      }));
    case "diary": {
      const diary = readDiary();
      if (!diary) return [];
      const { operationId, target } = diary;
      return [
        {
          ...usageRecord(operationId, 8, "43", {
            ...companion,
            modelName: "日誌の合成モデル",
            placeScope: "Place",
            placeId: target.placeId,
            placeName: "同名の庭",
          }),
          worldId: target.worldId,
        },
      ];
    }
    case "precision":
      return [
        usageRecord("判明済みの合成モデル", 1, "9007199254740993", {
          ...companion,
          purpose: "Chat",
          settlement: "Pending",
        }),
        usageRecord("訂正済みの合成モデル", 2, "6", {
          ...companion,
          purpose: "Chat",
          totalSource: "Statement",
        }),
      ];
    case "unknown":
      return [
        ...Array.from({ length: 100 }, (_, i) =>
          usageRecord("判明済み " + (i + 1), i + 1, "2", companion),
        ),
        usageRecord("old-model-fixture", 101, null, unknown),
        {
          ...usageRecord("other-world-model", 101, null, unknown),
          worldId: farUsageWorld,
        },
      ];
    default:
      return [];
  }
}

function totals(records) {
  const rows = records.map(({ usage }) => usage);
  const count = (state) =>
    String(rows.filter(({ usageState }) => usageState === state).length);
  const sum = (source) =>
    rows
      .reduce(
        (result, { total, totalSource }) =>
          total !== null && (!source || totalSource === source)
            ? result + BigInt(total)
            : result,
        0n,
      )
      .toString();
  return {
    known: rows.some(({ total }) => total !== null) ? sum() : null,
    reported: sum("Reported"),
    statement: sum("Statement"),
    estimated: sum("Estimated"),
    unrecorded: sum("Unrecorded"),
    requests: String(rows.length),
    metadata: "0",
    missing: count("Missing"),
    partial: count("Partial"),
    unresolved: count("Unresolved"),
    transmissionUnknown: String(
      rows.filter(({ transmission }) => transmission === "Unknown").length,
    ),
  };
}

function points(records, { fromMs, toMs }) {
  // Match the 240 buckets and last acceptance time used by Native usage history.
  const from = BigInt(fromMs);
  const span = BigInt(toMs) - from;
  const buckets = new Map();
  for (const { usage } of records) {
    if (usage.total === null) continue;
    const accepted = BigInt(usage.acceptedMs);
    const index = Number(((accepted - from) * 240n) / span);
    const bucket = buckets.get(index) ?? {
      latest: accepted,
      known: 0n,
      confirmed: 0n,
    };
    if (accepted > bucket.latest) bucket.latest = accepted;
    const value = BigInt(usage.total);
    bucket.known += value;
    if (["Reported", "Statement"].includes(usage.totalSource))
      bucket.confirmed += value;
    buckets.set(index, bucket);
  }
  if (buckets.size === 0) return [];

  let known = 0n;
  let confirmed = 0n;
  const point = (acceptedMs) => ({
    acceptedMs,
    known: String(known),
    confirmed: String(confirmed),
  });
  const marks = [point(fromMs)];
  for (const [, bucket] of [...buckets].sort(([a], [b]) => a - b)) {
    known += bucket.known;
    confirmed += bucket.confirmed;
    marks.push(point(String(bucket.latest)));
  }
  return [...marks, point(toMs)];
}

export function createUsageRegression(scenario, readDiary) {
  const commands = [];
  const exports = [];
  // Historical adjustments are stored separately from execution usage.
  const legacyAdjustments =
    scenario === "legacy-adjustments"
      ? [
          { id: "previous-adjustment", difference: "-200", cancelled: true },
          { id: "active-adjustment", difference: "+200", cancelled: false },
        ]
      : [];
  let failRead = scenario === "chart";
  let holdNextPage = false;
  let finishPage;
  return {
    commands,
    exports,
    legacyAdjustments,
    holdPage() {
      holdNextPage = true;
    },
    pagePending: () => !!finishPage,
    releasePage: () => finishPage?.(),
    async invoke(command, args) {
      if (args.cancelSearchId) return null;
      if (failRead && command === "query_usage_history") {
        failRead = false;
        throw "Storage";
      }
      const filter = args.filter ?? args;
      const records = recordedUsage(scenario, readDiary).filter(
        ({ worldId, usage }) =>
          worldId === filter.worldId &&
          (!filter.kind || usage.kind === filter.kind) &&
          (!filter.modelId || usage.modelId === filter.modelId) &&
          (!filter.connectionId ||
            usage.connectionId === filter.connectionId) &&
          Number(usage.acceptedMs) >= Number(filter.fromMs) &&
          Number(usage.acceptedMs) < Number(filter.toMs),
      );
      if (command === "export_usage_history") {
        exports.push(
          records.map(({ id, usage }) => ({ id, total: usage.total })),
        );
        return false;
      }
      const offset = args.after
        ? records.findIndex(({ id }) => id === args.after.position.id) + 1
        : 0;
      if (
        args.after &&
        (!offset ||
          JSON.stringify(args.after.filter) !== JSON.stringify(filter))
      )
        throw "InvalidInput";
      const page = records.slice(offset, offset + 50);
      const last = page.at(-1);
      const report = {
        companionAvailable: true,
        rowCount: String(records.length),
        totals: totals(records),
        points: points(records, filter),
        groups: [],
        rows: page.map(({ usage }) => usage),
        next:
          offset + page.length < records.length
            ? {
                filter,
                position: {
                  acceptedMs: last.usage.acceptedMs,
                  category: last.usage.kind,
                  id: last.id,
                },
              }
            : null,
      };
      if (args.after && holdNextPage) {
        holdNextPage = false;
        // Finish the old read even if the caller has cancelled it.
        await new Promise((resolve) => {
          finishPage = resolve;
        });
        finishPage = undefined;
      }
      return report;
    },
  };
}
