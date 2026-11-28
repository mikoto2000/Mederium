# Mederium（メデリウム）

**壁になって推しを愛でる。**

マルチエージェント・テキスト箱庭シミュレーター。愛でる（Mederu）と Terrarium を組み合わせた名称。

Phase 1 のWindows製品基盤は[PR #5](https://github.com/mikoto2000/Mederium/pull/5)でマージ済みです。Phase 2では固定モックによる手動ターン観察を実装中です。実LLM推論・実キー保管・自動連続実行は安全ゲート達成まで未解放で、まだPlayable Alphaではありません。[Phase 2の検証と残件](docs/verification/phase-2/RUN_RESULTS.md)、[Phase 1〜4の依頼](docs/development/ALPHA_TASK.md)を参照してください。Phase 0の隔離検証はverification/phase-0に分離したまま維持し、[結果と制限](docs/verification/phase-0/SUMMARY.md)を製品の合格と混同しません。

- [資料索引](docs/README.md)
- [企画書](docs/product/PROPOSAL.md)
- [基本設計依頼](docs/development/DESIGN_TASK.md)
- [UI モック](docs/ui/wireframes/index.html)（ローカルブラウザで開く）
- [MIT License](LICENSE)

Codex にはまず AGENTS.md と基本設計依頼、現在の実装依頼を読ませてください。実LLMの利用には利用者自身の接続先と送信許可が必要です。運営者のサーバー・認証・決済は設けません。

## Windows開発版の準備

Node.js 24、Rust 1.99.1、MSVC C++ build tools、WebView2が必要です。リポジトリ直下で以下を実行します。

```powershell
npm ci --ignore-scripts
npm run build
cargo run -p mederium-desktop --features desktop-shell,custom-protocol --locked
```

`custom-protocol`はbuild済み画面を埋め込み、別プロジェクトの開発serverへ接続しません。画面からサンプル世界・場・3人格の作成、各定義と接続先/モデルの登録・編集ができます。接続先登録は通信許可ではなく、人格のモデル選択だけでも推論は始まりません。SQLiteはOSのアプリデータディレクトリへ保存し、再起動時に自動実行しません。

Phase 2の開発ブランチでは、住人画面からサンプル人格を参加させ、観察画面の「1ターン進める（モック）」で固定応答を観察できます。初回参加ごとに各100回の架空枠を付与し、住人画面から有限の100回を追加できます。外部LLMへ送信しません。テーマは次の実ターンで公開され、履歴を消しません。実スリープ試験が残る間は連続実行できません。

通常回帰は `cargo test --workspace --locked`、`npm test`、`python scripts/check_product.py`、`python scripts/check_docs.py`。実LLMの隔離probeは通常テストから呼びません。macOSは未検証、Linux nativeは既知依存問題の解消まで無効です。一般公開用installerはまだ作成しません。

MVP は Windows・macOS・Linux 向けの Tauri v2 デスクトップ版です。サンプルの世界・場・住人を選んで始められる設計とし、すべての Markdown を手書きする必要はありません。

将来は、Tauri 版を維持したままブラウザ完結型 Web 版を追加する可能性があります。Web 版、Rust/WASM、任意クラウド同期・BYOS は未検証の将来構想です。ローカル保存を標準とし、独自アカウントやクラウド設定を利用条件にしません。詳細は [企画書](docs/product/PROPOSAL.md) と [実行環境分離の ADR](docs/adr/0009-platform-independence.md) を参照してください。
