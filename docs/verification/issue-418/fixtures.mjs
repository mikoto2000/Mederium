function navigation(current) {
  function tab(label) {
    const selected =
      label === current ? 'data-check="nav-current" aria-current="page"' : "";
    const unavailable =
      label === "観察" && current === "箱庭"
        ? 'data-check="nav-unavailable" aria-disabled="true" aria-describedby="observe-unavailable"'
        : "";
    return `<button type="button" ${selected} ${unavailable}>${label}</button>`;
  }
  return `
    <nav class="primary-navigation" aria-label="メイン">
      <div class="nav-group">${["観察", "観察仲間"].map(tab).join("")}</div>
      <div class="nav-group nav-admin">${["箱庭", "住人", "利用量", "設定"].map(tab).join("")}</div>
    </nav>`;
}

export const scenes = {
  observation: {
    current: "観察",
    focus: "evaluation",
    html: `
      <main class="observation">
        <h1>観察</h1>
        <section class="timeline" aria-label="公開会話">
          <div class="timeline-history"><button type="button" data-check="quiet">以前の会話を表示</button></div>
          <article class="utterance"><div><small>ミナ</small><p>雨がやんだら、庭に出ようか。</p></div></article>
        </section>
        <div class="observer-toolbar">
          <div class="observer-controls">
            <button type="button" class="primary play-button" data-check="primary">観察を始める</button>
          </div>
          <div class="observer-mail">
            <button type="button" class="envelope-button" data-check="envelope" aria-label="封筒を開く">
              <svg viewBox="0 0 24 24" aria-hidden="true">
                <rect x="2" y="5" width="20" height="14" rx="2"/><path d="m3 7 9 6 9-6"/>
              </svg>
            </button>
          </div>
          <section class="observer-auto-evaluation" aria-label="観察前の自動評価">
            <p role="status" aria-atomic="true">観察前の自動評価 · 評価項目（完了 1 / 3 件）</p>
            <ul data-check="evaluation" aria-label="評価項目の状態" tabindex="0">
              <li data-state="done">ミナ — 持続力 · 完了</li>
              <li data-state="failed">ミナ — 記憶特性 · 失敗・要再開</li>
              <li data-state="waiting">ルカ — 持続力 · 未実施</li>
            </ul>
            <p role="alert" data-check="evaluation-warning">評価を中断しました。残りは送信していません。接続と利用実績を確認して、もう一度「観察を始める」から見直してください。</p>
          </section>
        </div>
        <dialog class="theme-dialog" aria-labelledby="observer-mail-title" data-dialog>
          <h2 id="observer-mail-title">情景を届ける</h2>
          <label class="field"><span>情景</span><textarea data-check="dialog-text" autofocus>雨があがった。</textarea></label>
          <button type="button" data-check="dialog-cancel">閉じる</button>
        </dialog>
      </main>`,
  },
  garden: {
    current: "箱庭",
    focus: "garden-current",
    html: `
      <main><section class="management-hub"><div class="garden-panes">
        <section class="garden-tree" aria-label="箱庭の一覧">
          <div class="garden-tree-heading"><h2>箱庭</h2></div>
          <ul><li><div class="tree-row">
            <button type="button" class="garden-tree-toggle" aria-label="星見の庭を折りたたむ" aria-expanded="true">▾</button>
            <button type="button" class="tree-world-name">星見の庭</button>
          </div><ul><li><button type="button" class="tree-place-name" aria-current="true" data-check="garden-current">雨上がりの中庭</button></li></ul></li></ul>
        </section>
        <section class="garden-detail"><h3>雨上がりの中庭</h3>
          <p id="observe-unavailable" data-check="unavailable-reason">箱庭で場を選んで「この場を観察する」を押してください。</p>
          <div class="management-actions"><button type="button">この場を観察する</button></div>
        </section>
      </div></section></main>`,
  },
  settings: {
    current: "設定",
    focus: "invalid-input",
    html: `
      <main><section class="management-hub"><div class="settings-panes">
        <section class="settings-contents" aria-label="設定の目次">
          <ul><li><button type="button" aria-current="location" data-check="settings-current">接続とモデル</button></li>
          <li><button type="button">インポート・エクスポート</button></li></ul>
        </section>
        <section class="settings-detail">
          <section class="settings-card model-registration"><h3>接続とモデル</h3>
            <fieldset class="connection-card">
              <label class="field"><span>モデル ID</span><input type="text" value="garden-model" data-check="text-input"></label>
              <label class="field"><span>最大出力トークン数</span>
                <input type="number" value="0" aria-invalid="true" aria-describedby="output-error" data-check="invalid-input">
              </label>
              <p class="error input-error" id="output-error" role="alert" data-check="input-error">最大出力トークン数を1以上の整数で入力してください。</p>
              <label class="field"><span>API 形式</span>
                <select data-check="select"><option>Chat Completions</option><option>Responses</option></select>
              </label>
            </fieldset>
            <div class="error" role="alert" data-check="warning">
              <strong>外部送信の確認</strong>
              <p>送信先 https://garden.example.invalid/v1<br>接続先でAPI利用料金が発生する場合があります。</p>
            </div>
          </section>
        </section>
      </div></section></main>`,
  },
  companion: {
    current: "観察仲間",
    focus: "companion-place",
    html: `
      <main><h1>観察仲間</h1><section class="companion">
        <nav aria-label="観察仲間の世界と場"><ul class="companion-tree">
          <li><button type="button" aria-pressed="false"><span>星見の庭</span></button>
            <ul><li><button type="button" aria-pressed="true" data-check="companion-place">
              <span data-check="companion-place-label">中庭</span><span class="companion-mark" aria-hidden="true">◆ 2</span>
            </button></li></ul>
          </li>
        </ul></nav>
        <section>
          <nav class="companion-tabs" aria-label="観察仲間の表示">
            <button type="button" aria-pressed="true" data-check="companion-tab">チャット</button>
            <button type="button" aria-pressed="false">観察日誌</button>
          </nav>
          <section class="settings-card"><h3>チャット</h3><p>中庭では雨がやみました。</p></section>
        </section>
      </section></main>`,
  },
  import: {
    current: "設定",
    focus: "checked",
    html: `
      <main class="sample-review"><h1>取り込み内容を確認</h1>
        <p>1 件の取り込み対象、0 人の記憶を選択</p>
        <fieldset><legend>住人</legend>
          <label class="checkbox-field"><input type="checkbox" data-check="checked" checked><span class="world-set-item-label">ミナ</span></label>
          <label class="checkbox-field"><input type="checkbox" data-check="unchecked" aria-label="ミナの記憶を含める"><span class="world-set-item-label">記憶を含める</span></label>
        </fieldset>
        <button type="button" disabled>全選択を解除</button>
      </main>`,
  },
};

export const availability = {
  current: "設定",
  html: `
    <main>
      <section class="layout" aria-labelledby="availability-enabled" style="min-height: 0">
        <h2 id="availability-enabled">利用可能</h2>
        <nav class="primary-navigation"><button type="button" data-check="available-observe">観察</button></nav>
        <div class="avatar-paste" tabindex="0" aria-disabled="false" data-check="available-paste">ここを選んで Ctrl+V で画像を貼り付け</div>
      </section>
      <section class="layout" aria-labelledby="availability-disabled" style="min-height: 0">
        <h2 id="availability-disabled">利用不可</h2>
        <nav class="primary-navigation"><button type="button" aria-disabled="true" aria-describedby="observe-unavailable" data-check="unavailable-observe">観察</button></nav>
        <small id="observe-unavailable" hidden>箱庭で観察する場を選んでください。</small>
        <div class="avatar-paste" tabindex="0" aria-disabled="true" data-check="unavailable-paste">ここを選んで Ctrl+V で画像を貼り付け</div>
      </section>
    </main>`,
};

export function markup({ current, html }) {
  return `<!doctype html><html lang="ja"><head><meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'">
    <title>#418 合成表示</title></head><body><div class="layout">${navigation(current)}${html}</div></body></html>`;
}
