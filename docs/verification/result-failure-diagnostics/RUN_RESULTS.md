# 応答失敗の診断記録（2026-11-30）

## 依頼・範囲

ユーザーの「まずTruncated・Empty等の失敗理由を診断記録に残し、その後コンテキスト512k/最大出力256kで様子を見る」という後続依頼。採用・着手許可は固定分類のローカル永続化だけに限定する。512k/256kは524,288/262,144 tokenとして利用者のモデル設定へ保存する作業であり、製品既定値や全モデル推奨値を変更しない。実推論の回数・費用枠は未設定のため、今回の回帰で実APIは呼ばない。

関連要求はR05/R06/R08/R09/R15、関連改善は[IMP-034](../../product/IMPROVEMENT_BACKLOG.md#imp-034)とIMP-006。AC09/17/22/44のうち秘密非保存・精算分離・技術情報境界に関する限定回帰。AC全体やPhase全体の新しい合格判定ではない。

## 変更

- `record_inference_evidence_in` が `resultFailure` に10種の固定分類を保存。成功時は項目なし。
- 通信・本文採否・usage・口座別精算は既存処理のまま。失敗した要約で元記憶を置換しない。
- 旧JSONの診断欠落を冪等比較で扱い、過去記録を上書きしない。既存分類の変更や精算根拠の変更はConflict。
- schema・依存・lockfile・IPC・UI・安全gate・自動再送・再開処理は変更なし。通常UIへ内面/記憶/診断詳細を投影しない。

実装: [inference_evidence.rs](../../../crates/mederium-desktop/src/inference_evidence.rs)。試験: [inference_evidence.rs](../../../crates/mederium-desktop/tests/inference_evidence.rs)。正本: [エラー・復旧](../../design/ERROR_HANDLING.md)。

## TDDと検証

Red: 新規保存試験で `resultFailure` がnull、期待値Truncatedとして1件失敗を確認。Green: 固定分類保存・再記録・旧記録保持を含むinference_evidenceの9件が成功。Refactoring: テーブル駆動のカテゴリ検査へ整理し、同じInvalid内のカテゴリ差もConflictで拒否する確認を追加。

最終headの全回帰、PR、CI、main統合、設定保存は作業中。実施後に本節へ追記する。

## セキュリティレビュー

手動レビュー対象は診断JSONのallowlist、旧記録の同一性、精算とトランザクションの境界。固定文字列への網羅的match以外から分類を作らず、response本文/推論/任意field/provider ID/認証情報を受け取る新しい保存口を設けない。synthetic sentinelが保存されないこと、成功時に本文を診断へ転記しないことを試験する。既存のUnknown精算・ロールバック・未送信拒否・秘密検出・元記憶保全の回帰を実行する。新依存なし、ライセンス追加なし。独立した第三者レビューは未実施。

## 未検証・残作業

過去のInvalidから具体的理由を復元できない。新しい実LLM応答での記録と記憶品質・512k/256kのモデル対応能力は未検証。ユーザー指定値を保存しても能力の実証や料金条件の変更とはしない。全DEV画面/JSONL/他OS/配布は範囲外。実LLMで観察を再開するには既存の設定再確認・有限予算・復旧承認・明示再開の条件を満たす必要がある。
