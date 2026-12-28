export async function verifyObservationBookmarks({
  button,
  check,
  wait,
  calls,
}) {
  const sceneText = "窓辺の情景%_ 霧";
  const sceneKey = "9007199254740999";
  const timeline = () => document.querySelector(".timeline");
  const modal = () => document.querySelector(".observation-bookmark-dialog");
  const inModal = (label) =>
    [...(modal()?.querySelectorAll("button") ?? [])].find(
      (entry) => entry.textContent.trim() === label,
    );
  const writes = [];
  let clipboardDenied = false;
  Object.defineProperty(navigator, "clipboard", {
    value: {
      async writeText(text) {
        if (clipboardDenied) throw new Error("fixture clipboard denied");
        writes.push(text);
      },
    },
  });
  await wait(timeline);
  check(
    !timeline().textContent.includes(sceneText),
    "scene is outside the latest page",
  );
  button("履歴を検索").click();
  const search = document.querySelector(
    ".observation-history-search[open] form",
  );
  search.elements.keyword.value = sceneText;
  search.requestSubmit();
  await wait(() => button("元の記録を開く"));
  button("元の記録を開く").click();
  const selector = `[data-sequence="${sceneKey}"]`;
  await wait(() => timeline().querySelector(selector));
  timeline().querySelector(selector).querySelector("button").click();
  await wait(() => inModal("しおりに追加"));
  check(
    modal().textContent.includes("ターン 3 · 情景"),
    "published scene appears in the turn detail",
  );
  inModal("しおりに追加").click();
  await wait(() => inModal("しおりを解除"));
  inModal("閉じる").click();
  await wait(() => !modal());
  button("最新に戻る").click();
  await wait(() => !timeline().querySelector(selector));

  button("しおり").click();
  await wait(() => inModal("本文をコピー"));
  check(
    writes.length === 0,
    "reading the bookmark does not write to clipboard",
  );
  inModal("本文をコピー").click();
  await wait(() => modal()?.textContent.includes("本文をコピーしました。"));
  check(
    writes[0] === sceneText,
    "clipboard receives the selected scene text only",
  );
  clipboardDenied = true;
  inModal("本文をコピー").click();
  await wait(() => modal()?.querySelector("textarea"));
  const fallback = modal().querySelector("textarea");
  check(
    fallback.value === sceneText &&
      fallback.selectionStart === 0 &&
      fallback.selectionEnd === sceneText.length,
    "clipboard failure selects exactly the public body",
  );
  const jump = inModal("元のターンへ");
  if (!jump) throw new Error("Bookmark does not provide an origin action");
  jump.click();
  await wait(() => !modal() && timeline().querySelector(selector));
  check(
    document.activeElement === timeline().querySelector(selector),
    "bookmarked scene receives focus",
  );
  check(
    timeline().textContent.includes("記録 2 ·"),
    "jump includes the preceding record",
  );
  const contexts = calls.filter(
    ({ command }) => command === "observation_context",
  );
  check(
    contexts.length === 2 &&
      contexts[0].args.sequenceKey === sceneKey &&
      JSON.stringify(contexts[0].args) === JSON.stringify(contexts[1].args),
    "search and bookmarks send the same scoped string destination",
  );
  check(
    !calls.some(
      ({ command }) =>
        command === "observation_history" || command === "simulation_control",
    ),
    "jump does not page through history or change observation state",
  );
  button("最新に戻る").click();
  await wait(() => !timeline().querySelector(selector));
  button("しおり").click();
  await wait(() => inModal("しおりを解除"));
  inModal("しおりを解除").click();
  await wait(() =>
    modal().textContent.includes("この場のしおりはありません。"),
  );
}
