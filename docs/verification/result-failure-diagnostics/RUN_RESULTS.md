# 応答失敗の診断記録（2026-11-30）

## 依頼・範囲

ユーザーの「まずTruncated・Empty等の失敗理由を診断記録に残し、その後コンテキスト512k/最大出力256kで様子を見る」という後続依頼。追加の「コンテキスト・最大出力は、デフォルト値を変えて欲しかった」により、固定分類のローカル永続化とモデル登録初期値512,000/256,000 tokenの変更を採用・実装する。先行した設定保存という解釈と二進数換算案は撤回し、保存済み設定は変更しない。回帰で実APIは呼ばない。

関連要求はR05/R06/R08/R09/R15/R16/NFR02、関連改善は[IMP-034](../../product/IMPROVEMENT_BACKLOG.md#imp-034)、[IMP-035](../../product/IMPROVEMENT_BACKLOG.md#imp-035)とIMP-006/027。AC09/17/22/44のうち秘密非保存・精算分離・技術情報境界の限定回帰とAC46の初期値改訂。AC全体やPhase全体の新しい合格判定ではない。

## 変更

- `record_inference_evidence_in` が `resultFailure` に10種の固定分類を保存。成功時は項目なし。
- 通信・本文採否・usage・口座別精算は既存処理のまま。失敗した要約で元記憶を置換しない。
- 旧JSONの診断欠落を冪等比較で扱い、過去記録を上書きしない。既存分類の変更や精算根拠の変更はConflict。
- モデル登録は新規/接続先変更/能力不明時にコンテキスト512,000・最大出力256,000。取得能力がある場合は文脈を優先し出力を範囲内に制限する。既存設定は保持し、推奨ボタンは最大出力だけを明示変更する。
- schema・依存・lockfile・IPC・安全gate・自動再送・再開処理は変更なし。通常UIへ内面/記憶/診断詳細を投影しない。

実装: [inference_evidence.rs](https://github.com/mikoto2000/Mederium/blob/5e87fbd1ac8ffe7b2c57ae32dea05bcd9a4b3399/crates/mederium-desktop/src/inference_evidence.rs)。試験: [inference_evidence.rs](https://github.com/mikoto2000/Mederium/blob/5e87fbd1ac8ffe7b2c57ae32dea05bcd9a4b3399/crates/mederium-desktop/tests/inference_evidence.rs)。正本: [エラー・復旧](../../design/ERROR_HANDLING.md)。

## TDDと検証

Red: 新規保存試験で `resultFailure` がnull、期待値Truncatedとして1件失敗を確認。Green: 固定分類保存・再記録・旧記録保持を含むinference_evidenceの9件が成功。Refactoring: テーブル駆動のカテゴリ検査へ整理し、同じInvalid内のカテゴリ差もConflictで拒否する確認を追加。

初期値変更のRed: 256,000の期待値に対して旧1,024で失敗を確認。Green: UI62件合格、新規両初期値・取得能力の優先/出力制限・既存設定保持を確認。

Rust全体431成功/13手動ignored、Tauriコマンド登録173成功/13ignored、Windows通常版ビルド成功。初回のsandbox内回帰はloopback通信9件が失敗し、同じ通常回帰を制限外で再実行すると全件成功した。実LLMは使用しない。文書183件・台帳検査12件・境界・起動3件・UI62件・build/format・隔離安全3件は成功。初期値改訂後の通常/DEV frontend build・format、Windows埋込ビルド、Clippy（workspace/all-targets、-D warnings）も成功。変更後のRustソースは全回帰を実施したcommit e8f5f62と同一。

## セキュリティレビュー

手動レビュー対象は診断JSONのallowlist、旧記録の同一性、精算とトランザクションの境界。固定文字列への網羅的match以外から分類を作らず、response本文/推論/任意field/provider ID/認証情報を受け取る新しい保存口を設けない。synthetic sentinelが保存されないこと、成功時に本文を診断へ転記しないことを試験する。既存のUnknown精算・ロールバック・未送信拒否・秘密検出・元記憶保全の回帰を実行する。新依存なし、ライセンス追加なし。独立した第三者レビューは未実施。

## 未検証・残作業

過去のInvalidから具体的理由を復元できない。新しい実LLM応答での記録と記憶品質・512k/256kのモデル対応能力は未検証。初期値の変更を能力の実証や料金条件の変更とはしない。全DEV画面/JSONL/他OS/配布は範囲外。実LLMで観察を再開するには既存の設定再確認・有限予算・復旧承認・明示再開の条件を満たす必要がある。利用者モデル設定の確認は読取接続で行い、既に512,000/256,000保存済みだったため設定変更していない。


## Windows実画面・PR・完了条件

専用worktreeの分離DBで埋込通常版を起動し、架空URLの接続先をローカル登録。新規モデル画面に512,000/256,000が入力済みで、出力を1,024へ一時変更しても推奨操作で256,000へ戻ることを確認した。モデル保存・モデル一覧取得・送信先承認・API呼出し・会話開始は行わない。初回に確認用で開いたmainアプリとローカルViteも終了し、実データのモデル設定は変更していない。

[PR #22](https://github.com/mikoto2000/Mederium/pull/22)、実装commit e8f5f62/6669fed。最終文書commitを含むheadはPRで追跡。自己レビューで重大な未解決指摘なし、独立レビューは未実施。Actions（Documentation/Product Foundation）はdisabled_manuallyで、hosted CI成功なし。以前のPR21固有のCI代替許可は流用せず、今回のCI代替承認待ちとして未マージ。main統合・マージ後回帰・専用worktree清掃は未完了。IMP-034/035は採用/検証中を維持する。


## PR22限定のCI代替承認（2026-11-30）

後続ユーザー依頼「PR #22のローカル検証と自己レビューをCI代替として承認します。通常マージ、マージ後の検証、専用worktreeの削除まで進めてください」を受領。前節の承認待ちは受領前の履歴。Actions停止は維持し、今回の最終headを再確認して通常マージする。マージcommit・mainでの回帰・清掃の最終証拠はPR #22と作業記録へ保存する。独立レビューやhosted CI成功、他PRへの包括承認とは扱わない。

IMP-034/035の限定実装とローカル検証は成功しているが、ユーザーが意図した新しい実LLM記録/初期値での運用観察は未実施のため採用/検証中を維持する。今回のマージ・ローカル回帰・清掃の完了と実LLMの品質評価を区別する。
