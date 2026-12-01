# Mederium（メデリウム）

**壁になって推しを愛でる。**

マルチエージェント・テキスト箱庭シミュレーター。愛でる（Mederu）と Terrarium を組み合わせた名称。

Windows x64向けPhase 4のMemory Alphaを実装しました。Tauri v2 / Rust / React / TypeScript / SQLiteで、実LLMの会話観察・テーマ投入・OSキー保管・回数/トークンの活動予算と任意の金銭保護・利用実績/不明会計の管理を行えます。初期状態は停止中です。接続先とモデル・予算を準備し、観察画面で明示的に開始します。[Phase 3の検証](docs/verification/phase-3/RUN_RESULTS.md)と[対応条件](docs/verification/phase-3/LIMITATIONS.md)を確認してください。個別の主観記憶・有限の段階圧縮・明示的復旧は[Phase 4の検証](docs/verification/phase-4/RUN_RESULTS.md)を参照してください。実LLMによる記憶品質と全OS版は未検証です。Phase 0の隔離検証は[別の結果](docs/verification/phase-0/SUMMARY.md)として保持します。

- [資料索引](docs/README.md)
- [企画書](docs/product/PROPOSAL.md)
- [基本設計依頼](docs/development/DESIGN_TASK.md)
- [UI モック](docs/ui/wireframes/index.html)（ローカルブラウザで開く）
- [MIT License](LICENSE)

Codex にはまず AGENTS.md と基本設計依頼、現在の実装依頼を読ませてください。実LLMの利用には利用者自身の接続先と送信許可が必要です。運営者のサーバー・認証・決済は設けません。

## Windows x64開発版の準備

Node.js 24、Rust 1.99.1、MSVC C++ build tools、WebView2が必要です。リポジトリ直下で以下を実行します。

```powershell
npm ci --ignore-scripts
npm run tauri dev
```

Viteの起動も自動で行われます。Tauri共通設定の `build.features` がOSに依存しない `app-shell` を有効にするため、利用者がfeaturesを指定する必要はありません。通常の `cargo test --workspace --locked` は引き続きシェルを起動しないヘッドレス検証です。

開発サーバーを使わず、ビルド済み画面で起動する場合:

```powershell
npm run build
cargo run -p mederium-desktop --features app-shell,custom-protocol --locked
```

`custom-protocol`はbuild済み画面を埋め込み、別プロジェクトの開発serverへ接続しません。画面からサンプル世界・場・3人格の作成、各定義と接続先/モデルの登録・編集ができます。接続先登録は通信許可ではなく、人格のモデル選択だけでも推論は始まりません。SQLiteはOSのアプリデータディレクトリへ保存し、再起動時に自動実行しません。

サンプルを読み込むと「箱庭の管理」へ進みます。住人を場に招き、接続先・モデル・活動予算と、金額上限を使うかどうかを準備してください。観察画面の「会話を始める準備」から不足する設定へ移動できます。モデル一覧は接続先を確認後に取得でき、上限の情報がないモデルは手入力できます。登録時のメモは任意です。設定の保存や参加だけで推論は始まらず、「開始」で実LLMの会話を始めます。モック/ステップ試験の操作は通常版にはありません。元気は活動予算から算出した値を表示します。テーマは封筒から届けます。初期の会話間隔は180秒です。

通常回帰は `cargo test --workspace --locked`、`npm test`、`python scripts/check_product.py`、`python scripts/check_docs.py`、`python scripts/test_tauri_startup.py`。実LLMの隔離probeは通常テストから呼びません。macOSは未検証、Linux nativeは既知依存問題の解消まで無効です。一般公開用installerはまだ作成しません。

実LLMを使う場合は、接続先とモデルを登録し、確認済みの料金・能力の内容を保存します。確認日時は自動記録し、再確認期限の手入力や日数経過だけの停止は行いません。「APIキーを登録・変更」のダイアログでキーを保管し、接続先の確認・承認、本人の有限活動予算・金額上限の利用方針と接続確認用の回数枠を設定してください。観察画面での開始は明示操作です。公式OpenAI Responsesは日付付き固定モデルIDと入力計数を用い、回数/token活動方式を扱います。互換/自己管理の確認済み無課金・固定1要求料金は回数方式に対応し、未証明のtoken推定で厳密token/従量課金を有効化しません。各種エラー/Unknown/時計確認から自動再送・自動再開せず、画面の実績・保留と復旧操作を確認します。利用手順と試験は[実行記録](docs/verification/phase-3/RUN_RESULTS.md)を参照してください。

MVP は Windows・macOS・Linux 向けの Tauri v2 デスクトップ版です。サンプルの世界・場・住人を選んで始められる設計とし、すべての Markdown を手書きする必要はありません。

将来は、Tauri 版を維持したままブラウザ完結型 Web 版を追加する可能性があります。Web 版、Rust/WASM、任意クラウド同期・BYOS は未検証の将来構想です。ローカル保存を標準とし、独自アカウントやクラウド設定を利用条件にしません。詳細は [企画書](docs/product/PROPOSAL.md) と [実行環境分離の ADR](docs/adr/0009-platform-independence.md) を参照してください。

開発ビルドは[worktree別の保存先](docs/verification/DEVELOPMENT_STORAGE.md)を自動使用します。Windowsでは `%APPDATA%/dev.mederium.development/worktrees/<ID>` 配下に新しい箱庭を作成し、既存DBを開いたり移動したりしません。同じworktreeではデータを再利用し、別worktreeでは分離します。通常のリリースビルドは従来の保存先を維持します。Androidは将来対応であり、今回の修正で対応済みにはなりません。

## 次期設計・モック

[2026-11-29設計改訂](docs/development/POST_ALPHA_DESIGN_TASK.md)、[改善バックログ](docs/product/IMPROVEMENT_BACKLOG.md)、[実装調査](docs/development/POST_ALPHA_IMPACT.md)。調査当時のmainはPhase 2でした。後続依頼のPhase 3再開で、[最新UI原本](docs/ui/references/LATEST_REFERENCE.md)の観察画面・小円形封筒・中央モーダルと通常の内面非投影を限定実装しました。Phase 4では通常の記憶運用・復旧と、独立した読み取り専用DEV記憶検査ビルドを追加しました。defaults/全47画面/JSONL traceとPhase 4.5/5の提案は計画として区別します。[現行モック](docs/ui/wireframes/index.html)と[別のDEVデモ](docs/ui/wireframes/developer.html)、[版別索引](docs/ui/wireframes/README.md)を参照。

仕様改訂・追加設計・UI計画の[詳細報告](docs/quality/POST_ALPHA_DELIVERY.md)と[設計PR #8](https://github.com/mikoto2000/Mederium/pull/8)。製品への限定反映は[Phase 3 PR #7](https://github.com/mikoto2000/Mederium/pull/7)へ記録します。2026-11-29の後続依頼でGitHub Actionsを停止したままローカル検証・レビューをCIの代替として通常マージする方針を承認済みです。

## 記憶の運用と開発者検査

通常版では正常時の記憶整理情報を表示しません。問題が起きた時だけ、これまでの記憶を保全していることと必要な復旧操作を案内します。システムが決めた有限の追加利用について、活動予算・追加費用・入力長確認の上限と未確定の保留を確認して承認してください。承認では推論を始めず、観察画面で再開が必要です。内部の生成段階・整理範囲・処理上限はDEV版で確認します。[全画面レビュー](docs/ui/PLAYER_UI_REVIEW.md)と[検証記録](docs/verification/playable-ui/RUN_RESULTS.md)を参照してください。

通常版では記憶本文を閲覧・編集できません。開発者向けの独立した読み取り専用検査版は[手順と保存先](docs/verification/phase-4/DEVELOPER_INSPECTOR.md)を参照してください。これは記憶の最小検査機能であり、全DEV画面/trace出力の完成ではありません。

会話欄のレイアウト回帰は `npm run test:layout` で実行できます。インストール済みChrome/Chromiumを使い、架空の会話だけでスクロールと新着追従を検証します。標準の場所にない場合は `MEDERIUM_LAYOUT_BROWSER` に実行可能ファイルを指定してください。ブラウザーの自動インストールや実LLM呼出しは行いません。


活動予算と金額上限は[独立した設定](docs/adr/0015-activity-and-money-separation.md)です。料金不明でも、上限なしを接続・モデル条件ごとに明示確認すれば回数方式で利用できます。不明料金は0にせず、確認済み利用額と不明件数を分けて記録します。上限を使う場合は安全な最大費用と従来の予約・精算が必要です。旧金額活動方式は履歴を残し、新方式と容量の設定を案内します。今回の変更は実API試験を実施していません。


## 記憶整理の目標と案内

記憶整理は通常、これまでの要約＋古い経験を、元の推定量の50%程度にする努力目標で行います。目標未達だけでは止めず、生成の出力枠・文脈・予算・有限回数は別に検証します。停止通知に判明した原因と次の操作を表示し、古い記録の原因は推測で断定しません。モデル情報入力の各項目には意味と用途を表示します。[仕様と検証](docs/verification/memory-guidance/RUN_RESULTS.md)。


## 住人アイコンとテーマ

「箱庭の管理」→住人の「住人を設定」からPNG/JPEGを選んで保存すると、ラウンジ上部・発話の左・住人カードへ表示します。未設定はイニシャル。画像は中央の正方形を128pxへ変換してローカル保存し、元画像のパスやメタデータを保存せずLLMにも送りません。

届けたテーマはチャットへ即時表示し、住人には次の会話から届きます。反応は強制しません。判断指示decision-v2は相づちや短い雑談も促しますが、実モデルの発話率の改善幅は未検証です。[今回の検証](docs/verification/observer-polish/RUN_RESULTS.md)。


## 住人の現在の行動

正常な発話意思判断で外から見える行動も選び、ラウンジのアイコン下へ表示します。沈黙中や発話権のない住人も更新でき、同じ行動は継続できます。未設定は空欄。最後の確定値を保存し、停止・再起動でも保持します。[設計と制限](docs/design/CURRENT_ACTIVITY.md)、[検証](docs/verification/current-activity/RUN_RESULTS.md)。


モデル設定の変更時は、変更された能力・料金の項目だけを確認します。保存エラーは、直す画面・項目・操作を案内します。[今回の仕様と検証](docs/verification/model-confirmation/RUN_RESULTS.md)。


通常版Releaseを含む起動時性能計測は `MEDERIUM_PROFILE=1` で有効化できます（既定OFF）。[保存先・容量制限・分析方法](docs/design/PERFORMANCE_PROFILE.md)。本文や個別記憶を記録せず、実LLMの追加呼出しは行いません。


WORLD.md・SOUL.mdは登録前に確認・修正でき、登録確定後は閲覧のみです。サンプルも確認画面で編集してから登録します。名前・アイコン・モデル設定とPLACE.mdは引き続き変更できます。[登録の境界と復元契約](docs/design/IMMUTABLE_DEFINITIONS.md)。


2026-12-01: [元気・世界トークン予算の後継設計](docs/design/ENERGY_WORLD_TOKENS.md)をC0で確定。現在の製品は切替前で、C1〜C5を独立検証して反映します。新仕様は別データ世代から開始し、既存ファイルを削除・移行しません。
