# Issue #340 予算管理廃止 実装候補の作業記録（統合前）

基点は公開 main の `d1cd9c8848db1ad2573084ee878e4117ae2039fb`。ブランチ `codex/issue-340-retire-budget`。本記録は統合前の作業記録で、詳細な検証表と未実施は [RUN_RESULTS.md](RUN_RESULTS.md#予算管理廃止の実装候補v1方針統合前) を正本とする。

## 実施したこと

- ドメイン: 世界予算入場判定の予算未設定・上限到達・上限超過の拒否を撤去（ガード・候補なし・桁あふれは維持）。予算しきい値通知を生成しない。
- 台帳: 送信予約・送信意図記録・送信クレーム・メタデータ事前チェック・回復ターン・初期持続力評価ドラフトから世界予算の設定有無・期間境界・残量の拒否を撤去。予算設定がない世界には利用量帰属用の Manual/Uncapped 期間を初回に内部生成する。旧予算 snapshot 列は NULL。同一ID再送禁止・ガード・ネイティブ事実・停止同意の再確認は維持。
- 観察仲間（U08）: 専用予算期間の必須と残量不足の拒否を `review_companion` と送信クレームから撤去。利用量帰属用の期間を初回生成する。未精算ガードは維持。
- 予算しきい値通知: 新規生成を停止。保存済みレシートは履歴として残し、公開通知一覧は空。
- UI: 監視・利用量画面から世界のトークン予算サマリ、上限設定、期間更新、観察仲間専用予算パネル、期間調整の作成入口を撤去。観察画面の予算設定ボタン・残量表示・予算停止理由ボタンを撤去。`CompanionBudgetPanel.tsx` と `PeriodUsageAdjustments.tsx` を削除。利用量の検索・集計・明細・CSV・累積グラフは維持。
- README、OPEN_ISSUES、IMPROVEMENT_BACKLOG（IMP-106）、RUN_RESULTS を更新。旧予算データ・調整履歴・利用量記録とスキーマは保全し、新規スキーマ追加・削除はしない。

## 未実施・残作業

- PR 作成、独立レビュー、GitHub CI（無効化中）、main 統合、マージ後回帰、実機・実ユーザーDB・実LLM・実制御の検証。
- 旧DB（v72〜v78）移行と利用量参照の回帰、旧予算休眠・未確定通信・遅延応答・複数世界・観察仲間・並行操作の隔離回帰の再実行。
- 旧予算テーブル・調整履歴の物理削除やスキーマ廃止は行っていない（保全を優先）。
- 変更前の基点でも失敗する既存テスト4件（initial_memory の schema 73/74 再構築、native_definition_round_trip、immutable_definitions の sqlite_body_updates、obsolete_approvals）は今回の変更による復帰ではない。

## 追加作業（2026-01-01 夜）

- 初期持続力評価ドラフトから世界予算設定・残量の必須を撤去（予算設定なしでも評価準備ができる。帰属用に期間を初回生成）。
- 観察仲間の専用予算の必須と残量不足拒否を撤去し、帰属用期間を初回生成。
- 観察画面・準備画面・利用量画面から予算表示・設定・期間更新・専用予算パネル・期間調整の作成入口を撤去。CompanionBudgetPanel.tsx と PeriodUsageAdjustments.tsx を削除。
- UI の予算案内文言・エラー案内を更新。UI 単体/Fake IPC 85件成功。
- 登録契約テストの予算枯渇シナリオ4件、generation2_turn の世界上限シナリオを新方針へ更新し通過。
- 統合テスト（個別実行）すべて成功（ただし基点から失敗の4件: initial_memory の schema 73/74 再構築2件、native_definition_round_trip、immutable_definitions の sqlite_body_updates、obsolete_approvals は変化前から失敗）。
- README、OPEN_ISSUES、IMPROVEMENT_BACKLOG（IMP-106）、RUN_RESULTS を更新。
- git push が環境のタイムアウト（120秒/180秒/300秒・バックグラウンド）で完了できず、リモートブランチ・PR 作成・CI は未実施。ローカルブランチは 14コミット（基点から）で保持。
