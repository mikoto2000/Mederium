# Mederium（メデリウム）

**壁になって推しを愛でる。**

マルチエージェント・テキスト箱庭シミュレーター。愛でる（Mederu）と Terrarium を組み合わせた名称。

このリポジトリは開発準備段階です。製品用 Tauri v2 のひな形・本実装はまだありません。Phase 0 の隔離検証は verification/phase-0 に配置し、[結果と制限](docs/verification/phase-0/SUMMARY.md)を記録しています。Phase 1 は条件付き移行可能と判定し、今回は開始していません。

- [資料索引](docs/README.md)
- [企画書](docs/product/PROPOSAL.md)
- [基本設計依頼](docs/development/DESIGN_TASK.md)
- [UI モック](docs/ui/wireframes/index.html)（ローカルブラウザで開く）
- [MIT License](LICENSE)

Codex にはまず AGENTS.md と基本設計依頼を読ませ、設計をレビューしてから実装を開始してください。実行には利用者自身の LLM 接続先が必要になる予定です。運営者のサーバー・認証・決済は設けません。

MVP は Windows・macOS・Linux 向けの Tauri v2 デスクトップ版です。サンプルの世界・場・住人を選んで始められる設計とし、すべての Markdown を手書きする必要はありません。

将来は、Tauri 版を維持したままブラウザ完結型 Web 版を追加する可能性があります。Web 版、Rust/WASM、任意クラウド同期・BYOS は未検証の将来構想です。ローカル保存を標準とし、独自アカウントやクラウド設定を利用条件にしません。詳細は [企画書](docs/product/PROPOSAL.md) と [実行環境分離の ADR](docs/adr/0009-platform-independence.md) を参照してください。
