# モデルの確認日時・変更範囲・修正案内: 検証記録

2026-12-01 / R28 / AC64〜66 / IMP-042 / 基点main fb9cb59 / Windows x64。

[依頼](../../development/MODEL_CONFIRMATION_TASK.md)、[確定方針・変更範囲](../../adr/0017-fact-scoped-model-confirmation.md)。専用worktree `.worktrees/model-confirmation`、branch `codex/model-confirmation`。実LLM・有料API・利用者のローカルLLMへの推論なし。依存追加/lock変更なし、既存のライセンス条件を維持する。

## テストリスト・TDD

- native: 期限が現在より前・確認日時が未来の入力で旧実装InvalidInputのRed→native時刻での保存、時刻入力無視、長期間経過後も利用可、同command再受理で確認時刻不変のGreen。
- 変更範囲: 表示名/メモは維持、上限は能力だけ、課金特性は料金だけ、URL変更は両方。関係しない確認の元時刻を保持。確認前の料金不一致は具体codeで拒否。
- 移行: 37版の期限切れspec/旧receiptを用いたファイルDBを再open。整合する旧版のfactsだけを復元し、旧spec/receiptを保全。不一致旧版は比較不能として確認要求、推論なし。
- UI: 日時入力が残るRed→入力撤去と自動記録案内のGreen。native reviewで必要な確認だけを表示。料金不明の保存が無言で終了しないこと、エラーで編集内容が残ること、画面/項目を明示することをブラウザーで検証。
- 回帰: 予算/Unknown/版CAS/同execution再送禁止/短いquote・計数TTL/会計隔離/記憶・公開行動/通常・DEV分離/全ローカルCI。最初のworkspace回帰で旧GateClosed期待・旧資料期限に依存するquote期待を検出し、拒否自体を維持した具体codeとquote自身の120秒deadlineへ更新する。

## 実装・安全性自己レビュー

EvidenceDtoは旧時刻を互換で読めるが、保存時のclient時刻を正規化して注入native時計で必要な確認部分だけstampする。履歴・receiptを書き換えず新versionを保存する。factsとreviewはnative側のtransactionで生成し、clientからのreviewは無視する。profile/connection/contractのCASと実行中編集禁止を維持する。

新error codeは固定のallowlist。provider本文/資格情報/他者MEMORYを返さず、UIはtextとして表示する。日数失効だけを撤去し、予算時計確認、送信先の承認、金額上限/上限なし同意、実応答の料金隔離、短い接続復旧quoteのTTL、承認新executionと新予約、Unknown保全、同execution自動再送禁止を維持する。

実応答による料金拒否は料金、計数上限違反は能力の確認を要求する。経過日数だけで全確認をやり直させない。設定の保存から推論は始まらない。接続先が黙って仕様や料金を変える場合の完全な検知は保証しない。

## 現時点の検証

モデル契約6件・保存/移行7件、UI72件と、実フォームの架空データによる能力だけ/料金だけ/具体的エラー・入力保全の3シナリオを検証する。日時は入力も送信もしない。最終の全ローカルCI対象SHA・結果、PR、通常merge、main回帰、清掃は後続記録とPRで追跡する。実API/通常データ/全OS/人間による実機操作は未検証。

## 実フォームの検証画像

架空モデル・架空料金を使うheadless Chrome。通常データや実LLMへは接続しない。

![能力だけの確認](capabilities.png)

[料金だけの確認](pricing.png)、[修正する画面・項目を示すエラー](actionable-error.png)。フォームの内部scrollで下の確認欄へ進む。能力だけ/料金だけ/変更なしで確認checkboxの有無を検査し、エラー時は編集内容を保持する。最終CIではエラー案内へのfocusも検証する。

## コード・文書一覧

主な変更は`model_contract`/`model_contract_storage`/native confirmation helper/migration0038、`application`/`play_setup`の具体code、`ModelContractPanel`/`modelContractMessages`/`ActionDialog`/`PlaySetupPanel`、UIの型、ブラウザーfixtureとlocal CIへの登録。依存追加はない。

仕様はR28/AC64〜66/ADR0017、旧期限方針の置換をREADME・資料索引・PRODUCT_PRINCIPLES・OPEN_ISSUES・DATA_MODEL・LLM_INTEGRATION・ERROR_HANDLING・SECURITY・CONFIGURATION・UI_SPECIFICATION・TEST_PLAN・REQUIREMENTS_TRACEABILITY・IMPLEMENTATION_PLAN・改善台帳へ記録。以前の契約や過去検証記録は履歴として保全する。

自己レビュー追補: キャッシュ割引単価が通常入力単価を超えた場合にも共通InvalidInputへ落ちないよう、料金項目の具体codeと入力単価以下にする案内を追加。初回clean HEAD 3ad9119のCIはこの見直しのため明示中断し、合格扱いにしない。最終コードで全CIを再実行する。

[PR #29](https://github.com/mikoto2000/Mederium/pull/29)。並行更新main a1b7738（IMP-030の話題固定/反復に関する文書）を通常mergeで保全。変更は今回の確認規則へ混入させない。初回CIのworkspace全件は成功済み、残りは自己レビュー修正後のclean HEADで全42項目を再確認する。独立第三者レビューは未実施で、設計・コード・安全性の自己レビューと区別する。最終結果・対象SHA・main回帰・清掃はPRと作業記録へ残す。

全CI追補: 8c5b9daはRust/UI/フォーム操作/通常・DEVフロントエンド分離まで成功後、verification/product-playableのDTO初期値漏れをコンパイルで検出し失敗。同じDTOを使うproduct-countedも横断確認してreadonly review=Noneを追加。元の手動実API試験の明示許可・有限枠・絶対deadline/TrialFenceは変更せず、テスト/buildのみ行う。失敗ログを保持し、修正後HEADで再検証する。

## 最終コード検証・レビュー結果

コードHEAD `0ce87ac4ab6f3413feb538b62cb0ec1734f2874e`で`scripts/local_ci.ps1`全42項目成功。集計は作業領域`.workflow-state/model-confirmation-ci-verified/summary.json`。Rust workspace、UI72件、3シナリオの実フォーム（時刻未送信/範囲別確認/料金不明保存/入力保全/エラーfocus）、通常・DEV frontend/権限、Tauri registry183件、debug/release、Clippy、ローカルTLS/native mock、文書/台帳/隔離安全性を含む。保存/移行7件・モデル契約6件も成功した。13件等の既存manual/explicit-only試験を実API合格へ流用しない。実LLM・利用者データ・全OS/人間の実機操作は未実施。

設計・コード・安全性の自己レビューを完了。具体的な料金エラーと検証プログラムDTOの漏れを修正し、失敗した2回のCIは成功で上書きせず別ログへ保持。独立第三者レビューは未実施。GitHub Actionsは既存の手動停止を維持し、承認済みのローカルCI運用に従う。

最終追記は文書のみで、code/tests/lock/検証プログラムが上記CI対象と同一であることをdiffで照合し、文書・台帳・whitespaceを再検証する。最終head・PR review/thread・マージSHA・main回帰・worktree清掃の実状態は[PR #29](https://github.com/mikoto2000/Mederium/pull/29)と作業記録に残す。IMP-042は採用/検証中（利用者の現行接続設定と人間の実機確認は未実施）を維持し、機能修正・機械的受け入れと区別する。

主なcommit: 14e5a4e（native時刻・facts・移行）、170ab2c（フォーム/具体エラー/仕様）、3ad9119（料金変更時の同意回帰）、37ee898（キャッシュ料金の修正案内）、0ce87ac（検証プログラムのDTO整合）。並行mainのIMP-030文書更新は通常mergeで保全した。最終文書commitはPR履歴を参照。

並行台帳の整合: CI後にmain 03c1128で正式IMP-041（処理時間プロファイルログ）の登録を取得。本ブランチの仮番号は正本へ採用せず、今回の修正を新規IMP-042へ登録した。mainの041とIMP-030の変更、過去Git履歴を保全。R28/AC64〜66/ADR0017と製品コード/テスト/lockは変更せず、最新文書を再検証する。
