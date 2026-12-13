# Phase 4-B1 実装と受入

開始時の main は `44e8ec0823cef8a3ebf08f08ba8a038859a0582c`。対象は Issue #147。Phase 4-A の承認済み判断は [確定設計](../experiment-harness-phase4-design/RESEARCH_EXECUTION_BOUNDARY.md) に従う。

Windows DEV worker に、合成 ResearchSeed の検証・隔離導入、来歴と初期観測の再読取り、実行拒否を加えた。通常版の G2 ストレージと DEV の正規試行は既存の互換契約に従う。

- [永続形式と旧版の実測](PERSISTENCE_FORMAT.md)
- [入力・共通ベクトル](RESEARCH_SEED_CONTRACT.md)
- [原子的な導入と復旧](INITIALIZATION_AND_RECOVERY.md)
- [操作と副作用の境界](EXECUTION_DENIAL.md)
- [検証手順と結果](VERIFICATION.md)
- [受入条件とレビュー指摘の追跡](REVIEW_TRACEABILITY.md)
- [Phase 4-B2 引き継ぎ](HANDOVER_PHASE4B2.md)

技術判定は PARTIAL。旧版の副作用前 open 拒否と DEV の隔離導入・実行拒否を確認済み。IR-06 の外部副作用を独立に計測する受入が残る。独立レビュー提出の判定は NOT READY。正式完了には独立レビューと main 統合が必要。B2 は B1 正式完了と個別承認待ち。Phase 3b-2 以降は HOLD、Phase 3c は NOT READY。
