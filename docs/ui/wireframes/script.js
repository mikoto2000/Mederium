// Design demo only: transient sample state, no transport, storage, or product imports.
const one = (q) => document.querySelector(q);
const all = (q) => [...document.querySelectorAll(q)];
let current = "O01";
let acceptedTheme = "";
let opener;
function show(id) {
  const target = document.getElementById(id);
  if (!target || target.tagName !== "MAIN") return;
  current = id;
  one(".shell").dataset.view = id;
  one(".mock-index").open = false;
  if (id !== "O01" && dialog.open) dialog.close();
  all("main").forEach((el) => (el.hidden = el.id !== id));
  all("nav [data-go]").forEach((el) =>
    el.classList.toggle("active", el.dataset.go === id),
  );
  location.hash = id;
  target.focus({ preventScroll: true });
  window.scrollTo(0, 0);
}
function newResident() {
  one("#M04 h1").lastChild.textContent = " 新しい住人を迎える";
  one(".individual-settings").open = false;
  one("#M04 form").reset();
  one("[data-initial-memory]").hidden = false;
  one("[data-existing-note]").hidden = true;
  one("[data-custom-llm]").hidden = true;
  one("[data-custom-budget]").hidden = true;
  all("[data-create-tab]").forEach((el) =>
    el.setAttribute("aria-pressed", String(el.dataset.createTab === "new")),
  );
  all("[data-create-panel]").forEach((el) => (el.hidden = true));
  one("[data-file-status]").textContent =
    "読み込み後に人格を確認し、明示保存してください。";
}
const dialog = one("[data-theme-dialog]");
dialog.addEventListener("keydown", (event) => {
  if (event.key === "Escape") {
    event.preventDefault();
    dialog.close();
  }
});
function openTheme(origin) {
  opener = origin;
  dialog.show();
  one("[data-theme-input]").focus();
  dialog.scrollIntoView({ block: "nearest", behavior: "instant" });
}
dialog.addEventListener("close", () => opener?.focus());
one("[data-theme-form]").addEventListener("submit", (e) => {
  e.preventDefault();
  const text = one("[data-theme-input]").value.trim();
  if (
    !text ||
    [...text].length > 2000 ||
    new TextEncoder().encode(text).length > 8192
  ) {
    one("[data-theme-error]").textContent =
      "1〜2000文字、UTF-8 8KiB以内で入力してください。";
    return;
  }
  acceptedTheme = text;
  one("[data-theme-status]").textContent =
    "受付済み（模擬） · 次の実ターンで公開します。まだ住人には届いていません。";
  one("[data-theme-error]").textContent = "";
  one("[data-theme-input]").value = "";
  dialog.close();
});
document.addEventListener("click", (e) => {
  const b = e.target.closest("button");
  if (!b) return;
  if (b.dataset.go) {
    if (b.dataset.go === "M04") newResident();
    show(b.dataset.go);
  }
  if (b.hasAttribute("data-theme-open")) openTheme(b);
  if (b.hasAttribute("data-theme-cancel")) dialog.close();
  if (b.hasAttribute("data-demo-turn") && acceptedTheme) {
    const event = document.createElement("p");
    event.className = "public-event";
    event.dataset.publicTheme = "";
    event.textContent =
      "公開された話題（次の実ターンの例示）: " + acceptedTheme;
    one("[data-timeline]").append(event);
    acceptedTheme = "";
    one("[data-theme-status]").textContent =
      "公開済み（模擬） · 会話の方向は住人に委ねます。";
  }
  if (b.dataset.play)
    one("[data-play-status]").textContent =
      "模擬表示 · " + b.dataset.play + "を選択しました（推論は行いません）";
  if (b.dataset.createTab) {
    all("[data-create-tab]").forEach((el) =>
      el.setAttribute("aria-pressed", String(el === b)),
    );
    all("[data-create-panel]").forEach(
      (el) => (el.hidden = el.dataset.createPanel !== b.dataset.createTab),
    );
  }
  if (b.hasAttribute("data-sample")) {
    one("#M04 [name=name]").value = "アンネ";
    one("#M04 [name=soul]").value =
      "本と小さな旅の話が好き。好奇心があり、友人の話をよく聞く。";
  }
  if (b.dataset.edit) {
    newResident();
    one("#M04 h1").lastChild.textContent = b.dataset.edit + "の設定";
    one(".individual-settings").open = true;
    one("#M04 [name=name]").value = b.dataset.edit;
    one("[data-initial-memory]").hidden = true;
    one("[data-existing-note]").hidden = false;
    one("#M04 [name=seed]").value = "";
    show("M04");
  }
  if (b.hasAttribute("data-background-sample"))
    b.closest("form").querySelector("[name=markdown]").value =
      "サンプル: 町の人たちは、週末に本とお茶を持ち寄ります。";
  if (b.hasAttribute("data-metadata"))
    one("[data-metadata-status]").textContent =
      "metadata取得の架空例: 文脈と価格情報は手動補完も可能です。実推論確認済みではありません。";
  if (b.hasAttribute("data-test-demo")) renderTest();
  if (b.dataset.budgetChoice) {
    all("[data-budget-choice]").forEach((el) =>
      el.setAttribute("aria-pressed", String(el === b)),
    );
    one("#M08 [name=capacity]").setAttribute(
      "aria-label",
      "基本容量B（" +
        (b.dataset.budgetChoice === "tokens" ? "トークン" : "回数") +
        "の例示）",
    );
  }
  if (b.hasAttribute("data-impact-confirm"))
    one("#M08 [data-form-status]").textContent =
      "模擬保存しました。製品設定・既存予算は変更されていません。";
});
all("[data-form]").forEach((form) =>
  form.addEventListener("submit", (e) => {
    e.preventDefault();
    if (form.dataset.form === "M08") one("[data-impact]").hidden = false;
    else {
      form.querySelector("[data-form-status]").textContent =
        "模擬保存しました。実データへの書き込み・推論はありません。";
      if (form.dataset.form === "M01")
        one("[data-world-card]").textContent =
          form.querySelector("[name=name]").value;
    }
  }),
);
all("[data-llm-mode]").forEach((input) =>
  input.addEventListener("change", () => {
    one("[data-custom-llm]").hidden =
      one("[data-llm-mode]:checked").value !== "custom";
  }),
);
all("[data-budget-mode]").forEach((input) =>
  input.addEventListener("change", () => {
    one("[data-custom-budget]").hidden =
      one("[data-budget-mode]:checked").value !== "custom";
  }),
);
one("[data-speed]").addEventListener(
  "change",
  (e) =>
    (one("[data-play-status]").textContent =
      "一時速度 " +
      e.target.value +
      "（提案の表示例）。時間当たりの利用量が増える場合も、予算上限を維持します。"),
);
async function readDefinitionText(input, target, status) {
  const file = input.files[0];
  if (!file) return;
  try {
    if (file.size > 64 * 1024) throw new Error("64KiBを超えています。");
    const value = new TextDecoder("utf-8", { fatal: true }).decode(
      await file.arrayBuffer(),
    );
    if (value.includes("\u0000")) throw new Error("NUL文字は使えません。");
    target.value = value;
    if (status)
      status.textContent =
        "読み込み済み（下書き）。人格を確認して明示保存してください。";
  } catch (error) {
    if (status) status.textContent = "読み込み失敗: " + error.message;
    else window.alert("読み込み失敗: " + error.message);
  }
}
one("[data-soul-file]").addEventListener("change", (e) =>
  readDefinitionText(e.target, one("#M04 [name=soul]"), one("[data-file-status]")),
);
all("[data-background-file]").forEach((input) =>
  input.addEventListener("change", (e) =>
    readDefinitionText(
      e.target,
      input.closest("form").querySelector("[name=markdown]"),
      input.closest("form").querySelector("[data-form-status]"),
    ),
  ),
);
function renderTest() {
  const examples = {
    free:["接続テストに成功しました（架空）。API利用料金：無課金確認済み。","トークン: 利用可能","回数: 利用可能"],
    paid:["接続テストに成功しました（架空）。API利用料金：確認した料金から算出。","トークン: 利用可能","回数: 利用可能"],
    missing:["接続テストに成功しました（架空）。使用量を確認できません。","トークン: 利用できません（必要な使用量を確認できません）","回数: 利用可能"],
    bound:["上限なしを明示確認して接続テストに成功（架空）。報告料金だけでは安全な予約上限にはなりません。","トークン: 利用できません（安全な上限を確認できません）","回数: 利用可能"],
    unknown:["上限なしを明示確認して接続テストに成功（架空）。この接続先のAPI利用料金は、Mederiumから確認できません。","トークン: 利用できません（安全な上限を確認できません）","回数: 利用可能"],
    timeout:["接続テストは完了しませんでした（架空）。これまでの利用記録と保留は残ります。","トークン: 利用できません","回数: 利用できません（再送せず新しい承認が必要です）"],
  };
  const scenario = one("[data-scenario]").value;
  const result = one("[data-test-result]");
  result.replaceChildren();
  const heading = document.createElement("h3");
  heading.textContent = "架空の接続テスト結果（未接続）";
  result.append(heading);
  const identity = document.createElement("p");
  identity.textContent = "接続先: ローカルLLM（架空） / example-model";
  result.append(identity);
  const description = document.createElement("p");
  description.textContent = examples[scenario][0];
  result.append(description);
  const facts = document.createElement("dl");
  facts.className = "result-facts";
  const rows =
    scenario === "free"
      ? [
          ["推論結果", "正常（架空）"],
          ["入力トークン", "42 tokens"],
          ["出力トークン", "18 tokens"],
          ["API使用料", "無課金確認済み（架空）"],
          ["事前予約", "安全token上限あり（架空）"],
        ]
      : [
          [
            "推論結果",
            scenario === "bound" || scenario === "unknown"
              ? "正常（明示上限なしの架空例）"
              : scenario === "timeout"
                ? "結果Missing"
                : "正常（架空）",
          ],
          [
            "使用量・費用の根拠",
            scenario === "missing"
              ? "usageなし / 固定1要求料金（架空）"
              : scenario === "paid"
                ? "usage完全 / 単価から計算（架空）"
                : "不明または追加確認が必要",
          ],
        ];
  for (const [name, value] of rows) {
    const term = document.createElement("dt");
    term.textContent = name;
    const detail = document.createElement("dd");
    detail.textContent = value;
    facts.append(term, detail);
  }
  result.append(facts);
  const title = document.createElement("h4");
  title.textContent = "利用可能な活動予算方式";
  result.append(title);
  for (const text of examples[scenario].slice(1)) {
    const row = document.createElement("div");
    row.className = "budget-result-row";
    const split = text.indexOf(":");
    const name = document.createElement("span");
    const state = document.createElement("span");
    name.textContent = text.slice(0, split);
    state.textContent = text.slice(split + 1).trim();
    row.append(name, state);
    result.append(row);
  }
}
window.addEventListener("hashchange", () => {
  const id = location.hash.slice(1);
  if (id !== current) show(id);
});
show(location.hash.slice(1) || "O01");
renderTest();

for (const checkbox of document.querySelectorAll("[data-money-protection]")) {
 checkbox.addEventListener("change",()=>{
   const card=checkbox.closest("section");
   card.querySelector("[data-money-inputs]").hidden=!checkbox.checked;
   card.querySelector("[data-money-notice]").hidden=checkbox.checked;
 });
}
