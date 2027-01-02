export function createUsageHistoryFixture(worldId) {
  const calls = [];
  let hold = false;
  let pending;
  const empty = {
    known: null,
    reported: "0",
    statement: "0",
    estimated: "0",
    unrecorded: "0",
    requests: "0",
    metadata: "0",
    missing: "0",
    partial: "0",
    unresolved: "0",
    transmissionUnknown: "0",
  };
  return {
    calls,
    hold: () => {
      hold = true;
    },
    ready: () => pending !== undefined,
    release: () => pending?.finish(false),
    ignoreCancellation: false,
    async invoke(command, args) {
      calls.push({ command, args });
      if (args.cancelSearchId) {
        if (!this.ignoreCancellation && pending?.id === args.cancelSearchId)
          pending.finish(true);
        return null;
      }
      if (pending) await pending.done;
      if (command === "export_usage_history") return false;
      const { filter, after, searchId } = args;
      if (hold) {
        hold = false;
        let finish;
        const done = new Promise((resolve) => {
          finish = resolve;
        });
        pending = { id: searchId, done, finish };
        const cancelled = await done;
        pending = undefined;
        if (cancelled) throw "GateClosed";
      }
      if (filter.modelId === "read-failed")
        throw new Error("synthetic read failure");
      if (filter.modelId === "history-changed") throw "Conflict";
      const companionAvailable = !filter.worldId?.endsWith("113");
      const rowCount =
        filter.worldId === worldId || filter.worldId === null ? "51" : "0";
      const value =
        filter.modelId === "missing" || rowCount === "0"
          ? null
          : "9007199254740993";
      const at = (acceptedMs, known, confirmed) => ({
        acceptedMs,
        known,
        confirmed,
      });
      const totals =
        value === null
          ? { ...empty, missing: rowCount === "0" ? "0" : "1" }
          : {
              ...empty,
              known: value,
              unrecorded: value,
              requests: "50",
              missing: "1",
              partial: "4",
            };
      const attribution = {
        kind: "Companion",
        purpose: "Diary",
        profileId: "historical-profile",
        modelId: "sample-model",
        modelName: after ? "２ページ目のモデル" : "使ったモデル",
        connectionId: "historical-connection",
        connectionName: "要求時の接続先",
      };
      if (filter.modelId === "transmission-fixture") {
        const generation = {
          ...attribution,
          kind: "Observation",
          purpose: "Decision",
          acceptedMs: filter.fromMs,
          placeId: null,
          placeName: null,
          placeScope: "Unknown",
          total: null,
          totalSource: null,
          input: null,
          output: null,
          inputSource: null,
          outputSource: null,
          cachedInput: null,
          reasoningOutput: null,
        };
        return {
          rowCount: "2",
          totals: {
            ...empty,
            requests: "1",
            unresolved: "1",
            transmissionUnknown: "1",
          },
          companionAvailable,
          next: null,
          points: [],
          groups: [],
          rows: [
            {
              ...generation,
              modelName: "未送信の合成モデル",
              transmission: "Unsent",
              usageState: "NotGenerated",
              settlement: "NotApplicable",
            },
            {
              ...generation,
              modelName: "ヘッダーのみの合成モデル",
              transmission: "Headers",
              usageState: "Unresolved",
              settlement: "Unresolved",
            },
          ],
        };
      }
      return {
        rowCount,
        totals,
        companionAvailable,
        private: "PRIVATE_HISTORY",
        next:
          after || rowCount === "0"
            ? null
            : {
                filter,
                position: {
                  acceptedMs: filter.fromMs,
                  category: "Companion",
                  id: "fixture",
                },
              },
        points:
          value === null
            ? []
            : [at(filter.fromMs, "0", "0"), at(filter.toMs, value, "0")],
        groups: rowCount === "0" ? [] : [{ ...attribution, totals }],
        rows:
          rowCount === "0"
            ? []
            : [
                {
                  ...attribution,
                  acceptedMs: filter.fromMs,
                  placeId: null,
                  placeName: null,
                  placeScope: "World",
                  transmission: "Response",
                  settlement: "Pending",
                  usageState: value === null ? "Missing" : "Partial",
                  totalSource: value === null ? null : "Unrecorded",
                  input: null,
                  output: null,
                  total: value,
                  inputSource: null,
                  outputSource: null,
                  cachedInput: null,
                  reasoningOutput: null,
                },
              ],
      };
    },
  };
}
