# Mederium（メデリウム）

**壁になって推しを愛でる。**

マルチエージェント・テキスト箱庭シミュレーター。愛でる（Mederu）と Terrarium を組み合わせた名称。

Windows x64向けの開発中Alphaです。Tauri v2 / Rust / React / TypeScript / SQLiteを使い、通常入口を新しい世界トークン予算・固定容量の元気・持続力評価へ切り替えています。[今回の依頼](docs/development/PERFORMANCE_ENERGY_TASK.md)、[設計](docs/design/ENERGY_WORLD_TOKENS.md)、[切替の検証](docs/verification/resource-app-cutover/RUN_RESULTS.md)を参照してください。A/B/C0〜C5の許可された製品実装・機械検証・通常マージ・main回帰・専用worktreeのcleanupを完了しました。[全体報告](docs/verification/PERFORMANCE_ENERGY_REPORT.md)を参照してください。旧Alphaの[Phase 3](docs/verification/phase-3/RUN_RESULTS.md)・[Phase 4](docs/verification/phase-4/RUN_RESULTS.md)の証拠は過去記録として保持し、新しい製品入口の証拠とは区別します。実LLMによる品質評価・全OSは未検証です。

C4aの通常UI・利用量/CSVに続き、[C4b-1](docs/verification/resource-retirement/RUN_RESULTS.md)で旧UI/Driver/Gatewayを撤去し、[C4b-2](docs/verification/resource-financial-retirement/RUN_RESULTS.md)でG2の共有境界を旧会計から分離しました。[C4b-3](docs/verification/resource-memory-retirement/RUN_RESULTS.md)ではG2記憶保全と承認済み旧Native会計経路の撤去をPR53で統合しました。PR55で共有Memory/経路/資格情報の旧依存を整理し、PR56で旧会計core/domain/SQL/schemaを整理し、標準48項目・通常merge・main回帰・専用worktreeのcleanupまで完了しました。[PR57の超過承認導線](docs/verification/resource-overrun-review/RUN_RESULTS.md)も標準48項目・通常merge・main Rust440/UI44回帰・cleanupまで完了しました。[C5診断・500正常ターン・性能検証](docs/verification/resource-diagnostics/RUN_RESULTS.md)もPR58の全65項目成功・通常merge60af83e・main Rust444/UI44回帰・cleanupまで完了しました。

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

サンプルはローカルで内容を確認して登録できます。WORLD・SOULは通常表示では閲覧専用です。世界を停止した状態で「誤記を訂正する」から訂正できます。住人は持続力未評価・未参加で登録されます。接続先とモデルの安全条件、世界トークン上限を準備し、評価の送信先と追加利用を確認してから明示的に評価・招待・開始してください。通常画面の元気はゲージと定性的な表示だけで、数値や内部状態は公開しません。保存・招待だけでは推論は始まらず、再起動時も自動開始しません。

「観察をはじめる準備」は箱庭と観察から開けます。登録済みの接続先・モデルを使い、世界・場、住人、世界予算のうち次に必要な操作へ進めます。案内から開いた設定を保存すると、取得した準備状況に戻ります。

観察を始める準備で応答確認が必要な場合は、「準備を確認」から接続先・登録モデルごとの「モデルの応答確認へ」を開きます。送信先・トークン上限・料金が発生する可能性を確認し、承認すると固定の挨拶を1回送信します。持続力評価の復旧が残っている場合は、準備画面の「持続力評価の復旧へ」から別途承認してください。以前の未確定利用は「利用実績と復旧」に残ります。

通常回帰は `cargo test --workspace --locked`、`npm test`、`python scripts/check_product.py`、`python scripts/check_docs.py`、`python scripts/test_tauri_startup.py`。実LLMの隔離probeは通常テストから呼びません。macOSは未検証、Linux nativeは既知依存問題の解消まで無効です。一般公開用installerはまだ作成しません。

通常版は、接続先が対応する OpenAI 互換 Chat Completions と Responses を利用できます。互換 Responses を使う場合は対象モデルの「API形式とモデル情報を確認」で「OpenAI互換 Responses」を選びます。登録したAPI URLの末尾に `/responses` を追加して送信します。APIキーはset-only入力からOSへ保管し、接続経路の確認・承認は別に行います。モデル一覧取得は能力や上限の自動承認ではありません。Unknownでは保留を維持し、同じ実行IDを自動再送しません。旧回数・金銭口座を通常画面から操作する入口は廃止しました。今回の開発では実LLM・有料APIを利用していません。

MVP は Windows・macOS・Linux 向けの Tauri v2 デスクトップ版です。サンプルの世界・場・住人を選んで始められる設計とし、WORLD・PLACE・SOULは自由記述のテキストです。Markdown記法は任意で、同梱サンプルのファイル名は `WORLD.txt`・`PLACE.txt`・`SOUL.txt` です。

将来は、Tauri 版を維持したままブラウザ完結型 Web 版を追加する可能性があります。Web 版、Rust/WASM、任意クラウド同期・BYOS は未検証の将来構想です。ローカル保存を標準とし、独自アカウントやクラウド設定を利用条件にしません。詳細は [企画書](docs/product/PROPOSAL.md) と [実行環境分離の ADR](docs/adr/0009-platform-independence.md) を参照してください。

開発ビルドは[worktree別の保存先](docs/verification/DEVELOPMENT_STORAGE.md)を自動使用します。Windowsでは `%APPDATA%/dev.mederium.development/worktrees/<ID>` 配下に新しい箱庭を作成し、既存DBを開いたり移動したりしません。同じworktreeではデータを再利用し、別worktreeでは分離します。通常のリリースビルドは従来の保存先を維持します。Androidは将来対応であり、今回の修正で対応済みにはなりません。

## 次期設計・モック

[2026-11-29設計改訂](docs/development/POST_ALPHA_DESIGN_TASK.md)、[改善バックログ](docs/product/IMPROVEMENT_BACKLOG.md)、[実装調査](docs/development/POST_ALPHA_IMPACT.md)。調査当時のmainはPhase 2でした。後続依頼のPhase 3再開で、[最新UI原本](docs/ui/references/LATEST_REFERENCE.md)の観察画面・小円形封筒・中央モーダルと通常の内面非投影を限定実装しました。Phase 4では通常の記憶運用・復旧と、独立した読み取り専用DEV記憶検査ビルドを追加しました。defaults/全47画面とPhase 4.5/5の未採用提案は計画として区別し、C5で完成した限定JSONL出力は現在の実装記録を参照します。[現行モック](docs/ui/wireframes/index.html)と[別のDEVデモ](docs/ui/wireframes/developer.html)、[版別索引](docs/ui/wireframes/README.md)を参照。

仕様改訂・追加設計・UI計画の[詳細報告](docs/quality/POST_ALPHA_DELIVERY.md)と[設計PR #8](https://github.com/mikoto2000/Mederium/pull/8)。製品への限定反映は[Phase 3 PR #7](https://github.com/mikoto2000/Mederium/pull/7)へ記録します。2026-11-29の後続依頼でGitHub Actionsを停止したままローカル検証・レビューをCIの代替として通常マージする方針を承認済みです。

## 記憶の運用と開発者検査

通常版では正常時の記憶整理情報を表示しません。問題が起きた時だけ、これまでの記憶を保全していることと必要な復旧操作を案内します。システムが決めた有限の追加利用について、活動予算・追加費用・入力長確認の上限と未確定の保留を確認して承認してください。承認では推論を始めず、観察画面で再開が必要です。内部の生成段階・整理範囲・処理上限はDEV版で確認します。[全画面レビュー](docs/ui/PLAYER_UI_REVIEW.md)と[検証記録](docs/verification/playable-ui/RUN_RESULTS.md)を参照してください。

通常版では記憶本文を閲覧・編集できません。開発者向けの独立した読み取り専用検査版は[手順と保存先](docs/verification/phase-4/DEVELOPER_INSPECTOR.md)を参照してください。これは記憶の最小検査機能であり、全DEV画面/trace出力の完成ではありません。

通常画面の回帰は `npm run test:resources-ui` で実行できます。インストール済みChrome/Chromiumと架空のNative serviceを使い、観察のスクロール/新着追従、登録確認、アイコン、設定、通知、利用量/CSVを検証します。標準の場所にない場合は `MEDERIUM_LAYOUT_BROWSER` に実行可能ファイルを指定してください。ブラウザーの自動インストールや実LLM呼出しは行いません。Nativeの正常ターン数の証拠とは区別します。


旧Alphaの[活動予算と金額上限の分離](docs/adr/0015-activity-and-money-separation.md)は過去の設計です。現在は[世界トークン予算と本人元気](docs/design/ENERGY_WORLD_TOKENS.md)を使い、料金表・回数口座・金銭保護・旧DB移行を提供しません。Unknownの保留と原始usageを保持します。世界予算は実際の使用量を記録し、住人の元気は正常に公開した発話本文の長さで減ります。[発話本文と元気の契約](docs/adr/0023-public-speech-energy.md)。今回の変更は実API試験を実施していません。


## 記憶整理の目標と案内

記憶整理は通常、これまでの要約＋古い経験を、元の推定量の50%程度にする努力目標で行います。目標未達だけでは止めず、生成の出力枠・文脈・予算・有限回数は別に検証します。停止通知に判明した原因と次の操作を表示し、古い記録の原因は推測で断定しません。モデル情報入力の各項目には意味と用途を表示します。[仕様と検証](docs/verification/memory-guidance/RUN_RESULTS.md)。


## 住人アイコンとテーマ

「住人」→対象の住人の「設定を見る」からPNG/JPEGを選んで保存すると、ラウンジ上部・発話の左・住人カードへ表示します。未設定はイニシャル。画像は中央の正方形を128pxへ変換してローカル保存し、元画像のパスやメタデータを保存せずLLMにも送りません。

届けたテーマはチャットへ即時表示し、住人には次の会話から届きます。反応は強制しません。現在の判断指示はdecision-v4です。相づちや短い雑談を含む実モデルの発話率・体験品質は未検証です。[今回の検証](docs/verification/observer-polish/RUN_RESULTS.md)。


## 住人の現在の行動

正常な発話意思判断で外から見える行動も選び、ラウンジのアイコン下へ表示します。沈黙中や発話権のない住人も更新でき、同じ行動は継続できます。未設定は空欄。最後の確定値を保存し、停止・再起動でも保持します。[設計と制限](docs/design/CURRENT_ACTIVITY.md)、[検証](docs/verification/current-activity/RUN_RESULTS.md)。


モデル設定の変更時は、変更された能力・料金の項目だけを確認します。保存エラーは、直す画面・項目・操作を案内します。[今回の仕様と検証](docs/verification/model-confirmation/RUN_RESULTS.md)。


性能計測は開発ビルドで既定ON、Releaseで既定OFFです。`MEDERIUM_PROFILE=0` で無効化し、`MEDERIUM_PROFILE=1` で有効化できます。生成ごとの待機時間、実効タイムアウト、通信の終了理由を記録します。[保存先・容量制限・分析方法](docs/design/PERFORMANCE_PROFILE.md)。本文や個別記憶を記録せず、実LLMの追加呼出しは行いません。


WORLD・SOULは登録前に確認・修正でき、登録確定後は通常閲覧専用で、停止中に明示操作から誤記を訂正できます。サンプルも確認画面で編集してから登録します。名前・アイコン・モデル設定とPLACEは引き続き変更できます。[登録の境界と復元契約](docs/design/IMMUTABLE_DEFINITIONS.md)。

別の世界を作るときは、観察を停止してから、箱庭の世界詳細で「世界を削除する」を選びます。対象の世界名を入力すると確定できます。世界・場・住人・記憶・履歴の削除は取り消せません。共通の接続・モデル設定、APIキーと確定済み利用実績を保持し、未確定の処理が残る場合は削除を拒否します。[世界削除の契約](docs/design/WORLD_DELETION.md)。


2026-12-01: [元気・世界トークン予算の後継設計](docs/design/ENERGY_WORLD_TOKENS.md)をC0で確定。現在の製品は切替前で、C1〜C5を独立検証して反映します。新仕様は別データ世代から開始し、既存ファイルを削除・移行しません。


### 開発者向け資源診断（C5）

現在のNativeシミュレーションを観測する`mederium-diagnostic-dev`は通常/Memory Inspectorと別の保存先・OSキーを使います。型付き有限JSONL、500正常Fakeターン、不変性、[最終有限性能比較](docs/verification/resource-diagnostics/PERFORMANCE.md)、[実行しないAlpha計画](docs/verification/resource-diagnostics/ALPHA_PLAN.md)を用意し、最終65項目CIとmain統合を検証中です。[起動/無効化/保存先/分析](docs/design/DEVELOPER_TOOLS.md)、[診断形式](docs/design/DIAGNOSTIC_TRACE_FORMAT.md)、[依頼全体の統合記録](docs/verification/PERFORMANCE_ENERGY_REPORT.md)。

診断版は起動時既定ON、`MEDERIUM_DIAGNOSTIC_TRACE=0`でその起動だけ無効。通常版へ診断型・writer・変数による解放を含めません。性能計測は内部値を含まない別ファイルへ保存します。実LLM/有料APIは今回0で、将来のAlpha実行には別の明示許可と有限予算が必要です。
