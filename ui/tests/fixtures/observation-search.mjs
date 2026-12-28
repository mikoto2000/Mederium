const SEARCH = "search_observation_history";
const CONTEXT = "observation_context";

export function createObservationSearchFixture() {
  let held;
  let holdNext = false;
  let failNext = false;
  const isRead = (command) => command === SEARCH || command === CONTEXT;

  async function read(command, args, catalog, history) {
    if (args.worldId !== catalog.world.id || args.placeId !== catalog.place.id)
      throw "Conflict";
    if (command === CONTEXT) {
      const index = history.findIndex(
        ({ sequenceKey }) => sequenceKey === args.sequenceKey,
      );
      if (index < 0) throw "Conflict";
      return {
        events: history.slice(Math.max(0, index - 25), index + 26),
        hasOlder: index > 25,
      };
    }
    if (args.criteria === null)
      return {
        residents: [
          { id: catalog.agents[0].id, name: catalog.agents[0].name },
          { id: "former", name: catalog.agents[0].name },
        ],
        events: [],
        hasOlder: false,
      };
    if (failNext) {
      failNext = false;
      throw "Storage";
    }
    const { keyword, agentId, firstTurn, lastTurn } = args.criteria;
    const events = history
      .filter(
        (event) =>
          (!args.beforeSequence ||
            BigInt(event.sequenceKey) < BigInt(args.beforeSequence)) &&
          (!keyword ||
            event.text.includes(keyword) ||
            event.speaker?.includes(keyword)) &&
          (!agentId || event.speakerId === agentId) &&
          (!firstTurn || event.turnNumber >= Number(firstTurn)) &&
          (!lastTurn || event.turnNumber <= Number(lastTurn)),
      )
      .reverse();
    if (holdNext) {
      holdNext = false;
      await new Promise((resolve) => {
        held = resolve;
      });
      held = undefined;
    }
    return {
      events: events.slice(0, 50),
      hasOlder: events.length > 50,
      residents: [],
    };
  }

  async function verify({
    button,
    check,
    wait,
    calls,
    changePlace,
    switchWorld,
  }) {
    const modal = () =>
      document.querySelector(".observation-history-search[open]");
    const results = () =>
      modal()?.querySelectorAll(".observation-search-results li");
    const confirmResults = (test) =>
      wait(() => results()?.length && test(results()));
    const form = () => modal().querySelector("form");
    const log = () => document.querySelector(".timeline");
    async function open() {
      await wait(() => button("履歴を検索"));
      button("履歴を検索").click();
      await new Promise((resolve) => setTimeout(resolve, 20));
      await wait(() => {
        const select = modal() && form().elements.agentId;
        return select && !select.disabled && select.options.length === 3;
      });
    }
    function search(keyword = "", from = "", to = "") {
      form().elements.keyword.value = keyword;
      form().elements.firstTurn.value = from;
      form().elements.lastTurn.value = to;
      form().requestSubmit();
    }

    check(
      !calls.some(({ command }) => isRead(command)),
      "rendering observation does not search",
    );
    await open();
    check(
      document.activeElement === form().elements.keyword,
      "opening search focuses the keyword",
    );
    check(
      form().elements.agentId.options.length === 3 &&
        form().elements.agentId.options[1].text !==
          form().elements.agentId.options[2].text,
      "same-name residents are distinguishable",
    );
    search();
    await wait(() => !modal());
    check(
      !calls.some(({ args }) => args.criteria),
      "empty criteria return to the live log",
    );

    await open();
    failNext = true;
    search("記録");
    await wait(() =>
      modal()
        .querySelector('[role="alert"]')
        ?.textContent.includes("検索できません"),
    );
    search("該当なし");
    await wait(() =>
      modal()
        .querySelector('[role="status"]')
        .textContent.includes("条件に合う記録はありません"),
    );
    search("記録");
    await confirmResults(
      (rows) => rows.length === 50 && rows[0].textContent.includes("記録 2042"),
    );
    button("古い結果へ").click();
    await confirmResults((rows) => !rows[0].textContent.includes("記録 2042"));
    const request = calls
      .filter(({ command }) => command === SEARCH)
      .at(-1).args;
    check(
      BigInt(request.beforeSequence) > BigInt(Number.MAX_SAFE_INTEGER),
      "next page sends exact string cursor",
    );
    button("新しい結果へ").click();
    await confirmResults((rows) => rows[0].textContent.includes("記録 2042"));
    window.observationFixture.setThemes(1);
    window.observationFixture.refresh();
    search("記録", "1", "1");
    await confirmResults(
      (rows) => rows.length === 1 && rows[0].textContent.includes("記録 1 ·"),
    );
    button("元の記録を開く").click();
    await wait(
      () => log().getAttribute("aria-label") === "履歴の前後の記録" && !modal(),
    );
    check(
      log().contains(document.activeElement) &&
        document.activeElement.dataset.sequence === "9007199254740993",
      "an entry outside the latest page opens and receives focus",
    );
    check(
      log().textContent.includes("記録 2 ·"),
      "the original context has neighbouring records",
    );
    check(
      !log().textContent.includes("受領したテーマ") && !!button("最新に戻る"),
      "a previously received theme is outside the context and does not count as new",
    );
    window.observationFixture.setThemes(2);
    window.observationFixture.refresh();
    await wait(() => button("最新に戻る（新着あり）"));
    button("最新に戻る（新着あり）").click();
    await wait(() => log().textContent.includes("記録 2042 ·"));

    await open();
    const residentSelect = form().elements.agentId;
    residentSelect.value = residentSelect.options[1].value;
    residentSelect.dispatchEvent(new Event("change", { bubbles: true }));
    search("窓辺の情景%_", "3", "3");
    check(
      calls.at(-1).args.criteria.agentId === residentSelect.options[1].value,
      "resident filtering sends the selected ID",
    );
    await wait(() =>
      modal()
        .querySelector('[role="status"]')
        .textContent.includes("条件に合う記録はありません"),
    );
    residentSelect.value = "";
    residentSelect.dispatchEvent(new Event("change", { bubbles: true }));
    search("窓辺の情景%_", "3", "3");
    await confirmResults(
      (rows) =>
        rows.length === 1 &&
        rows[0].textContent.includes("ターン 3 · 情景") &&
        rows[0].textContent.includes("窓辺の情景%_ 霧"),
    );
    button("元の記録を開く").click();
    await wait(() => !modal());
    check(
      calls.filter(({ command }) => command === CONTEXT).at(-1).args
        .sequenceKey === "9007199254740999" &&
        document.activeElement.dataset.sequence === "9007199254740999" &&
        document.activeElement.textContent.includes("窓辺の情景%_ 霧"),
      "a published scene uses the shared exact destination and focuses the original row",
    );
    button("最新に戻る").click();

    await open();
    search("同じ鉢に水をやる", "4", "4");
    await confirmResults((rows) => rows.length === 2);
    check(
      [...results()]
        .map((row) => row.querySelector("p").textContent)
        .join("|") ===
        "観察時のユイ: 同じ鉢に水をやる|観察時のミナ: 同じ鉢に水をやる",
      "activity search distinguishes the stored actors for the same action",
    );
    search("観察時のミナ", "4", "4");
    await confirmResults(
      (rows) =>
        rows.length === 1 && rows[0].textContent.includes("観察時のミナ"),
    );
    button("元の記録を開く").click();
    await wait(() => !modal());
    check(
      document.activeElement.textContent.includes(
        "観察時のミナ: 同じ鉢に水をやる",
      ) && log().textContent.includes("観察時のユイ: 同じ鉢に水をやる"),
      "original activity history preserves the names of both actors",
    );
    button("最新に戻る").click();

    await open();
    search("場は静か", "1991", "1991");
    await confirmResults((rows) => rows.length === 1);
    button("元の記録を開く").click();
    await wait(() => !modal());
    check(
      document.activeElement.textContent.includes("ターン 1990〜1995"),
      "a target inside consecutive silence focuses its combined row",
    );
    button("最新に戻る").click();

    await open();
    holdNext = true;
    search("記録", "1", "1");
    await wait(() => !!held);
    const opener = button("履歴を検索");
    changePlace(false);
    await wait(() => !modal() && button("履歴を検索") !== opener);
    const other = button("履歴を検索");
    changePlace(true);
    await wait(() => button("履歴を検索") !== other);
    await open();
    search("記録", "2", "2");
    await confirmResults(
      (rows) => rows.length === 1 && rows[0].textContent.includes("記録 2 ·"),
    );
    held();
    await new Promise((resolve) => setTimeout(resolve, 100));
    check(
      results()[0].textContent.includes("記録 2 ·"),
      "an older response is discarded across A-B-A",
    );
    holdNext = true;
    search("記録", "1", "1");
    await wait(() => !!held);
    const oldWorld = calls.at(-1).args.worldId;
    switchWorld();
    await wait(
      () => !modal() && log().textContent.includes("別世界の公開記録"),
    );
    await open();
    search("公開記録", "1", "1");
    await confirmResults(
      (rows) =>
        rows.length === 1 && rows[0].textContent.includes("別世界の公開記録"),
    );
    check(
      calls.at(-1).args.worldId !== oldWorld,
      "search follows the newly selected world",
    );
    held();
    await new Promise((resolve) => setTimeout(resolve, 100));
    check(
      results()?.length === 1 &&
        results()[0].textContent.includes("別世界の公開記録"),
      "the old world's delayed result cannot replace the new world's result",
    );
    check(
      calls.every(({ command }) => isRead(command)),
      "opening, filtering and navigating make only read calls",
    );
  }

  return { isRead, read, verify };
}
