# 実験ハーネス Phase 0

2026-12-11。調査基点は GitHub とローカルで一致した main `fa26fbf17dae461f84a1b37a37a7e725fefb6ba5`。製品機能は既存コード・検証記録の静的調査、記憶整理ベンチマークは作業領域の読み取り調査。以下の契約とロードマップはレビュー用の提案。

**推奨は DEV 専用の Rust ヘッドレス子プロセスを Python CLI がローカルの継承パイプで制御する構成。** 中で既存 ResourceDriver、NativeCycle、ResourceGateway、G2 を使う。C5 診断、Memory Inspector、通常 profile はそれぞれ再利用する。600ターンの成立条件は、確定した正常ターンでの厳密停止、隔離下での復元可能なチェックポイント、会計とモデル変更のガード、対象サーバーの占有確認。先に Fake で実証する。

| 資料 | 内容 |
|---|---|
| [現状](CURRENT_STATE.md) | ソース根拠、現在の DEV、操作、観測、保存、時間 |
| [差分](GAP_ANALYSIS.md) | 優先順位、操作方式比較 |
| [構成](ARCHITECTURE.md) | 責務、共有経路、実装言語 |
| [操作契約](CONTROL_INTERFACE.md) | 状態、操作、確定境界、再送 |
| [観測契約](OBSERVABILITY.md) | JSONL、本文採取、チェックポイント |
| [実験定義](EXPERIMENT_DEFINITION.md) | 500＋100、評価・停止・復旧 |
| [安全性](SECURITY_AND_ISOLATION.md) | データ、送信、費用、排他 |
| [再利用](REUSE_STRATEGY.md) | P0/P1/P2 と2製品目の適用 |
| [ロードマップ](ROADMAP.md) | Phase 1〜6、検証と引継ぎ |
| [判断事項](DECISIONS_REQUIRED.md) | 判断時期、比較、推奨 |

関連要件は R08/R09/R10/R14/R15/R23/R29〜33/R35/R36/R38、主な関連試験は AC09/10/39/44/45/77〜94/95〜100。Phase 0 は追加製品要件や IMP の採用・完了状態を変更しない。[製品要件](../product/REQUIREMENTS.md)・[受入基準](../quality/ACCEPTANCE_CRITERIA.md)
