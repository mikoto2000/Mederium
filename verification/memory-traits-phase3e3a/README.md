# Phase 3e-3a 記憶特性評価の事前登録

PR #132 を取り込んだ `b85062f` の評価契約を対象とする。合成SOULとオフライン検証だけをこのディレクトリで再現できる。

- [実験計画](PLAN.md) と [採点規約](SCORING.md)
- [モデルと生成条件](MODEL_CONFIG.md) と [実行承認票](APPROVAL.md)
- [実SOULの候補と資料管理](REAL_SOUL.md)
- [固定した実験条件](campaign.json)、[素材manifest](fixtures.json)、[合成SOULの例](fixtures/T15.md)
- [オフライン集計](score.py)、[そのテスト](test_score.py)、[製品ワイヤとパーサーのテスト](../../crates/mederium-desktop/tests/memory_trait_phase3e3a.rs)

リポジトリのルートで実行する。

```powershell
python -B verification/memory-traits-phase3e3a/score.py validate --stage pilot
python -B verification/memory-traits-phase3e3a/score.py validate --stage primary
python -B -m unittest discover -s verification/memory-traits-phase3e3a
cargo test --offline --locked -p mederium-desktop --test memory_trait_phase3e3a
cargo test --offline --locked -p mederium-desktop --lib memory_trait
```

集計には承認された製品経路の試行から取り出した許可済みの構造化証拠を使う。パイロットと主要評価、モデルと接続契約ごとに1ファイルを用意する。出力ファイルは新規パスを使う。

```powershell
python -B verification/memory-traits-phase3e3a/score.py score --stage primary --results <new-evidence.jsonl> --out <new-metrics.json>
```

このコマンドは送信機能、資格情報の読込、DB接続を持たない。既存のメモリー・ベンチマーク用ビルドや自動評価基盤の作業には依存しない。実行ログ、許可された実素材、試行データはGit管理外に置く。


707eパイロットの承認・基点・過去の実行は[コホート記録](COHORTS.md)を参照。


## 2026-12-12 確定追記

[正式採用・適用時期と対象範囲](ADOPTION.md)を参照。この文書の従来部分は、当時の計画・承認・評価結果として保持する。
