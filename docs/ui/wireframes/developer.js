// Separate DEV documentation demo. This file is not imported by the normal mock.
let activeTab = "Agents";
const names = { shion: "リゼリア", alice: "アンネ", luna: "イヌリ" };
function render() {
  const name = names[document.querySelector("[data-dev-agent]").value];
  const values = {
    Agents: {
      soul: "架空の人格定義",
      energy: 70,
      state: "穏やかに話を聞いている（追加候補）",
      binding: "inherit（提案）",
      memory_revision: 3,
    },
    Turns: {
      turn_id: "t3",
      outcome: "silent",
      wantsToSpeak: false,
      speakingDesire: 0,
      reason: "今は話を聞きたい（架空理由）",
      weight: 0,
    },
    LLM: {
      execution_id: "demo-1",
      purpose: "Decision",
      adapter: "generic",
      model: "example-model",
      profile_revision: 2,
      default_revision: 1,
      input_tokens: 42,
      output_tokens: 18,
      cost_source: "VerifiedNoCharge",
      reservation: "settled",
    },
    Memory: {
      initial: "昔、友人と本を読んだ（候補）",
      summary: "次に続きを聞く約束をした（架空）",
      raw: "公開発話の経験例",
      memory_revision: 3,
      coverage: "demo range",
    },
    World: {
      world: "リュミエール王国",
      place: "いつもの談話室",
      scheduler: "Paused",
      trace_complete: true,
    },
  };
  document.querySelector("[data-dev-content]").textContent = JSON.stringify(
    { sample: true, agent: name, tab: activeTab, ...values[activeTab] },
    null,
    2,
  );
  document
    .querySelectorAll("[data-dev-tab]")
    .forEach((b) =>
      b.setAttribute("aria-pressed", String(b.dataset.devTab === activeTab)),
    );
}
document.querySelectorAll("[data-dev-tab]").forEach((b) =>
  b.addEventListener("click", () => {
    activeTab = b.dataset.devTab;
    render();
  }),
);
document.querySelector("[data-dev-agent]").addEventListener("change", render);
render();
