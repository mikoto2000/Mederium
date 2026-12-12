# Phase 3b 準備状況

**2026-12-13　Phase 3b は準備中・一時保留。** 利用者は [Phase 3e-3b の記憶整理方式の比較検証](https://github.com/mikoto2000/Mederium/pull/138)と新記憶方式 Candidate の確定を優先する。実験の順序に関する判断であり、固定旧 Baseline の計画と技術判定を維持する。

|判定対象|現在の判断|
|---|---|
|Phase 3a・3a-R|PASS 維持|
|Phase 3b-1 技術的準備|PASS 維持|
|Phase 3b-2 技術的移行可否|CONDITIONAL GO|
|Phase 3b-2 以降の着手判断|**HOLD**|
|Phase 3b 全体|準備中・一時保留|
|Phase 3c の実験開始|NOT READY|

[実験追跡 Issue #143](https://github.com/mikoto2000/Mederium/issues/143) に再開条件と Phase 3d までの作業を記録した。比較検証の収束後も自動再開しない。利用者の明示指示を含む条件を確認し、[Phase 3b-2 から再開](HANDOVER_PHASE3B2.md)する。

[利用者判断](USER_DECISIONS.md)に従い、5定義は原文・権利確認待ち、再利用未承認、静的テーマの追加なし。用途別送信範囲と保存・閲覧の方針は決定済み。実送信・課金・運転は未承認で、保存条件の正式承認は実効確認後に行う。

## Phase 3b-1 完了時の記録

以下は方針決定前の時点記録。現在の判断は上記を参照する。

2026-12-12 時点。対象は旧記憶方式の `mederium-old-memory-600-v1`。Phase 3b-1 で固定版を隔離し、5定義の原文と出典をローカルで照合した。**オフラインの技術的準備は PASS。Phase 3c は NOT READY。** 本番試行、送信、課金を承認する文書ではない。

|判定対象|判定|確認範囲|
|---|---|---|
|固定旧 Baseline の保全・隔離実行環境・オフライン動作|各 PASS|[固定版の実体、開始・終了照合、合成2ターン、拒否試験](BASELINE_READINESS.md)|
|素材候補の準備|PASS|[5件の出典、版、原文ハッシュの対応](MATERIALS.md)|
|素材確定／再利用・送信|利用者判断待ち／承認待ち|[個別の判断欄](USER_DECISIONS.md)|
|用途別送信範囲の整理|PASS|[固定ソースの静的追跡](DATA_SCOPE.md)。接続・送信は未実施|
|保存領域の準備|PASS|[配置、容量、ACL、保持案](STORAGE_PLAN.md)。実運用時の再確認が必要|
|Phase 3b-2 への移行|CONDITIONAL GO|[引き継ぎ](HANDOVER_PHASE3B2.md)。次の指示と確認行為ごとの許可を待つ|
|Phase 3b 全体|準備中|モデル、経路、費用、資源、保管、開始許可は未確定|

## どの記録を使うか

[Phase 3a の決定](../experiment-harness-phase3a/BASELINE_DECISIONS.md)と[旧版の契約](../experiment-harness-baseline/CONTRACTS.md)を維持する。計画初版の見積もりと最終決定に差がある箇所は後者を参照する。最終完了記録は [#137](https://github.com/mikoto2000/Mederium/pull/137) 統合時の私有記録 `PHASE3A_CLOSEOUT.md`、`PHASE3B_HANDOFF.md`、`FINAL_INDEX.json`。旧保全庫にある時点記録もそのまま残す。現行版との互換性を推定して流用しない。

本ディレクトリは公開可能な手順と照合結果に限定した。実物と判断票はローカル準備領域の `preparation/REVIEW.md` を入口とする。今回の変更は文書のみ。実験基盤や製品の追加実装を要する不足はこの範囲では検出していない。別系列の #138、#140、#139 / IMP-079 は対象外。比較試験やサーバーの状態には関与しない。
