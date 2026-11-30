# 発話本文の話者名重複修正

対象: IMP-045 / R03/R10/R11 / AC67。2026-12-01。実LLM/有料APIなし。

## TDDと修正

- engineの先頭ラベル回帰を先に追加し、「Alice: hello」が本文のまま残るassert失敗を確認。
- SQLite統合試験を先に追加し、「アリス：……うん。」がtextに残るassert失敗を確認。
- engineの保存前に先頭の当選者名とcolonだけを一回除去、空本文はFailed。既存の生応答上限を除去前に検査。
- Green: turn_machine 12件 / turn_storage 7件合格。本文/呼びかけ/途中/引用/他者の名前を保全し、空ラベルは再抽選なし。
- 保存試験は実SQLiteのtimelineのspeaker/textと全在席者の経験の話者名が一度だけになることを確認。
- utterance-v3は話者ラベルを出さないことと入力の記録形式との差を明示し、版/hashの既存bindingを利用する。

ローカル証跡: `.workflow-state/dialogue-speaker-evidence/red.log` / `storage-red.log`（作業領域、秘密なし）。

## レビュー・安全性

自己レビュー: 変更はengine純粋処理・prompt版・決定的回帰・文書。Reactにルール追加なし、履歴のmigrationなし。既存保存データを変更せず新規発話へ適用。正規化は生成終了後で追加call/乱数/予約/精算変更なし。Unknown保持/同一executionの再送禁止/本人境界は維持。依存追加なし、ライセンス変更なし。空ラベルと4000文字/16KiBの上限を緩めない。部分一致や敬称を削らず、汎用Markdown解析や本文の推測書換えを加えない。

## 全CI・統合

コード2fed5f60340d5d84ec450f7784c9883e6d5eb8dfで全ローカルCI42項目成功。作業領域 `.workflow-state/dialogue-speaker-ci-verified/summary.json` は同SHA/passed=true/42件を記録。workspace回帰、UI72件、画面4種、通常/DEV Debug/Releaseビルド・registry、Clippy、localhost TLS/native、安全境界、文書/台帳、隔離probe既存回帰を含む。GitHub Actions停止中の承認済みローカルCI代替方針を使用。独立レビューではなく自己レビューである。

## 未検証事項

利用者の実際のモデルでの出力品質、人間のWindows操作、macOS/Linuxは未検証。過去の重複済み発話の変更と装飾付き/多話者ラベルの解析は対象外。実LLMの品質検査は別途許可/予算を要する。

## 追加報告: 接続確認成功後の解除不能（IMP-046 / R08/R17/R22 / AC68）

ユーザーが成功後も黄色い接続確認案内が残ることと、token方式を確認できないことを報告。調査でconnection_methodsが通常Decisionの4key検査を適用しており、ConnectionTestの有効な3key応答を失敗扱いし回数方式までfalseにする回帰を確認。

- 通常SQLite回帰を先に追加し、有効3keyでrequests=falseのRedを確認。
- localhost限定native接続試験に方式assertを追加し、receiptはValidなのにrequests=falseのRedを確認。
- 接続確認用のvalid_connection_decisionに統一。4key/不正desireを拒否し、tokenの既存証明条件は維持。
- 通常回帰で方式保存・Requests/Tokensのgate・全口座予約不変を確認。native回帰は一回の模擬HTTPとmetadata replayも確認。
- 証跡: `.workflow-state/dialogue-speaker-evidence/{method-red,connection-red}.log`。実APIなし。

旧判定は新しい明示接続確認で更新し、自動再送/保留消去/未証明token解放なし。tokenを証明できない自己管理接続では、住人の活動予算をリクエスト回数にする必要がある。先行CI b9ff896は追加不具合修正のためnormal-release-registry前で中断し、全項目成功とは扱わない。修正後の全CIを別ReportDirectoryで実行する。

追加修正後CI 7531945のproduct-testsで既存のobserved_method_matrix fixtureがConnectionTestにも4keyを返していたことを検出。fixtureを正しい3keyへ直し、完全usage＋計数済み上限ならtoken=true、不足usage/本文失敗ならtoken=falseという既存のmatrixを維持する。失敗した実行は成功扱いせず、修正後HEADで全CIを再実行する。

## 最終レビューと統合の追跡

[PR #30](https://github.com/mikoto2000/Mederium/pull/30)。コード2fed5f6の全CI成功後は証拠文書/台帳のみ更新し、製品・テスト・script・lockの差分0を確認する。最新headで文書/台帳/whitespaceを再検査。PRのbase/head・競合・review/thread・チェックを確認しexpected head付き通常mergeする。mainへfast-forward後、engine/storage/prompt/方式matrix/native localhostの対象回帰と文書/台帳を実行し、結果とworktree清掃をPRへ追記する。通常UI/利用者データ/実LLMの人間による確認は未実施。

自己レビューの追加: ConnectionTest3keyのstrict検査をgateway/方式証拠で共有。通常Decision4keyは維持し、token証明のusage/bound条件とUnknown/旧予約を緩和しない。新たな依存・送信先・秘密出力なし。

統合時にmain 7ffc8c5がIMP-043/044を別の採用要求へ使用していたため、mainのID・本文・履歴を全て保持し、今回の未マージ項目を未使用IMP-045（発話ラベル）/046（接続方式）へ登録。先行作業commitの仮番号は履歴として保持し、現行参照を統一する。mainの追加内容は文書のみで、製品/テスト/script/lockは全CI対象2fed5f6と同一。
