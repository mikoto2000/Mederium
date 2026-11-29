# Mederium（メデリウム）

**壁になって推しを愛でる。**

マルチエージェント・テキスト箱庭シミュレーター。愛でる（Mederu）と Terrarium を組み合わせた名称。

Phase 1の製品基盤に続き、Phase 2のWindows x64版で固定モックの連続ターン観察を実装しました。Tauri v2 / Rust / React / TypeScript / SQLiteを使い、設定・履歴・予算をローカル保存します。実LLM推論・実キー保管は未解放で、まだPlayable Alphaではありません。[Phase 2の検証と残件](docs/verification/phase-2/RUN_RESULTS.md)、[Phase 1〜4の依頼](docs/development/ALPHA_TASK.md)を参照してください。Phase 0の隔離検証はverification/phase-0に分離したまま維持し、[結果と制限](docs/verification/phase-0/SUMMARY.md)を製品の合格と混同しません。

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

住人画面からサンプル人格を参加させ、観察画面の「開始」または「再開」で固定モックの会話を観察できます。「1ターン進める（モック）」では1回だけ確認できます。初回参加ごとに各100回の架空枠を付与し、住人画面から有限の100回を追加できます。外部LLMへ送信しません。テーマは次の実ターンで公開され、履歴を消しません。初期ターン間隔は180秒で、高度な進行設定から編集できます。電源通知の登録に失敗した場合は起動を中止し、自動再開はしません。

通常回帰は `cargo test --workspace --locked`、`npm test`、`python scripts/check_product.py`、`python scripts/check_docs.py`、`python scripts/test_tauri_startup.py`。実LLMの隔離probeは通常テストから呼びません。macOSは未検証、Linux nativeは既知依存問題の解消まで無効です。一般公開用installerはまだ作成しません。

MVP は Windows・macOS・Linux 向けの Tauri v2 デスクトップ版です。サンプルの世界・場・住人を選んで始められる設計とし、すべての Markdown を手書きする必要はありません。

将来は、Tauri 版を維持したままブラウザ完結型 Web 版を追加する可能性があります。Web 版、Rust/WASM、任意クラウド同期・BYOS は未検証の将来構想です。ローカル保存を標準とし、独自アカウントやクラウド設定を利用条件にしません。詳細は [企画書](docs/product/PROPOSAL.md) と [実行環境分離の ADR](docs/adr/0009-platform-independence.md) を参照してください。

開発ビルドは[worktree別の保存先](docs/verification/DEVELOPMENT_STORAGE.md)を自動使用します。Windowsでは `%APPDATA%/dev.mederium.development/worktrees/<ID>` 配下に新しい箱庭を作成し、既存DBを開いたり移動したりしません。同じworktreeではデータを再利用し、別worktreeでは分離します。通常のリリースビルドは従来の保存先を維持します。Androidは将来対応であり、今回の修正で対応済みにはなりません。

## 次期設計・モック

[2026-11-29設計改訂](docs/development/POST_ALPHA_DESIGN_TASK.md)、[改善バックログ](docs/product/IMPROVEMENT_BACKLOG.md)、[実装調査](docs/development/POST_ALPHA_IMPACT.md)。mainはPhase 2、Phase 3はdraft PR #7、Phase 4は未開始（調査時点）。今回の改訂は設計とモックのみ。通常観察/DEV内部観測を分離し、defaults/接続能力/活動予算とPhase 4.5/5を計画する。[現行モック](docs/ui/wireframes/index.html)と[別のDEVデモ](docs/ui/wireframes/developer.html)、[版別索引](docs/ui/wireframes/README.md)を参照。

仕様改訂・追加設計・UI計画の[詳細報告](docs/quality/POST_ALPHA_DELIVERY.md)と[レビュー用PR #8](https://github.com/mikoto2000/Mederium/pull/8)。追加製品実装は未着手です。2026-11-29の後続依頼でGitHub Actionsを停止したままローカル検証・レビューをCIの代替としてマージする方針を承認済みです。
