# Mederium UI リファレンスパッケージ

2026-11-29 の企画・UI検討をもとにした **設計レビュー用** の資料です。既存リポジトリへの変更や製品実装ではありません。

## 最初に読む

1. `CODEX_REQUEST.md` — Codexへの伝達用指示。
2. `DESIGN_GUIDE.md` — 見た目・余白・操作・情報境界。
3. `SCREEN_FLOW.md` — 画面遷移と旧ID対応。
4. `index.html` — ブラウザで開く画面索引（ネット接続不要）。
5. `details/` — 47 件の画面別仕様。
6. `screenshots/` — 47 件の対応PNG（1280pxのブラウザビューポートでアプリ枠（1236px幅）を全体キャプチャ）。
7. `screens/` と `style.css` — PNGの元になったHTML/CSS。

`ALL_SCREEN_DETAILS.md` は全画面別仕様を1つにまとめた読み込み用資料です。

## 重要

- PNGはHTMLを実際にChromiumでレンダリングしたもので、概念画像の生成ではありません。
- モックは静的なサンプルデータと画面間リンクで構成。入力欄・選択欄は操作できますが、保存・LLM・課金・ファイル取込・実際のシミュレーション・検索は実装していません。各状態への遷移は説明用です。
- UIの見た目は参考案。確定要件は会話中心、内部状態非公開、開発者専用ビルド、丸い封筒ボタン、ファンシー・ファンタジー方向性など。詳細は DESIGN_GUIDE.md。
- 初期MEMORY、動的内部状態、デフォルト予算、継承方式等は提案の位置付けを保持。モックの数値・架空モデルIDは製品初期値にしない。
- 最新のGitリポジトリを正本とし、Codexが差分と整合性を確認する。旧仕様の安全性を弱めない。
- 外部画像・フォント通信なし。線画・装飾はHTML内SVG、文字とCSS。フォントファイルは同梱しない。

## 画面一覧

| ID | 画面 | 区分 |
|---|---|---|
| [O01](details/O01.md) | 場の観察 | 通常 |
| [O01-paused](details/O01-paused.md) | 観察・一時停止 | 通常 |
| [O01-stopped](details/O01-stopped.md) | 観察・停止中 | 通常 |
| [O01-queued](details/O01-queued.md) | 話題の種・受付済み | 通常 |
| [O01-public](details/O01-public.md) | 話題の種・公開済み | 通常 |
| [O02](details/O02.md) | 会話履歴 | 通常 |
| [M00](details/M00.md) | 箱庭の管理 | 通常 |
| [M01](details/M01.md) | 世界設定 | 通常 |
| [M02](details/M02.md) | 場所設定 | 通常 |
| [M03](details/M03.md) | 住人一覧 | 通常 |
| [M04](details/M04.md) | 新しい住人・新規作成 | 通常 |
| [M04-custom](details/M04-custom.md) | 住人追加・個別設定 | 通常 |
| [M04-sample](details/M04-sample.md) | 住人追加・サンプル | 通常 |
| [M04-import](details/M04-import.md) | 住人追加・ファイル読込 | 通常 |
| [M04-edit](details/M04-edit.md) | 住人の編集・活動開始後 | 通常 |
| [M05](details/M05.md) | LLM接続先一覧 | 通常 |
| [M06](details/M06.md) | LLM接続先編集 | 通常 |
| [M06-test](details/M06-test.md) | 推論接続テスト・事前確認 | 通常 |
| [M06-result](details/M06-result.md) | 接続テスト結果・予算方式判定 | 通常 |
| [M07](details/M07.md) | 予算・利用明細 | 通常 |
| [M08](details/M08.md) | アプリ基本設定・デフォルト | 通常 |
| [M09](details/M09.md) | データ管理 | 通常 |
| [I01](details/I01.md) | ウェルカム | 通常 |
| [I02](details/I02.md) | LLM接続を準備する | 通常 |
| [I02-defaults](details/I02-defaults.md) | 箱庭の基本設定 | 通常 |
| [I02-world](details/I02-world.md) | 箱庭をつくる | 通常 |
| [I02-place](details/I02-place.md) | 場所をしつらえる | 通常 |
| [I02-agents](details/I02-agents.md) | 住人を迎える | 通常 |
| [I02-ready](details/I02-ready.md) | 箱庭の準備ができました | 通常 |
| [D01](details/D01.md) | 話題の種 | 通常 |
| [D02](details/D02.md) | 場に招く住人を選ぶ | 通常 |
| [D03](details/D03.md) | 箱庭を停止しますか？ | 通常 |
| [D04](details/D04.md) | 住人の活動予算を補充 | 通常 |
| [D05](details/D05.md) | 住人を削除しますか？ | 通常 |
| [D06](details/D06.md) | 接続先を削除しますか？ | 通常 |
| [D07](details/D07.md) | 箱庭をインポート | 通常 |
| [D08](details/D08.md) | 箱庭をエクスポート | 通常 |
| [D09](details/D09.md) | 箱庭を初期化しますか？ | 通常 |
| [D10](details/D10.md) | 運用エラーと復旧 | 通常 |
| [D11](details/D11.md) | Mederium を終了しますか？ | 通常 |
| [DEV-agents](details/DEV-agents.md) | Agent Inspector（旧O04移管案） | DEV |
| [DEV-turns](details/DEV-turns.md) | Turn Inspector（旧O03移管案） | DEV |
| [DEV-llm](details/DEV-llm.md) | LLM Trace | DEV |
| [DEV-memory](details/DEV-memory.md) | Memory Inspector | DEV |
| [DEV-world](details/DEV-world.md) | World / Scheduler Inspector | DEV |
| [DEV-budget](details/DEV-budget.md) | Budget Inspector | DEV |
| [DEV-logs](details/DEV-logs.md) | Trace / Logs | DEV |
