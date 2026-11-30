# 発話本文の話者名重複修正

対象: IMP-043 / R03/R10/R11 / AC67。2026-12-01。実LLM/有料APIなし。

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

全ローカルCI、PR、main回帰、清掃の結果は検証後に追記する。GitHub Actions停止中の承認済みローカルCI代替方針を使用する。

## 未検証事項

利用者の実際のモデルでの出力品質、人間のWindows操作、macOS/Linuxは未検証。過去の重複済み発話の変更と装飾付き/多話者ラベルの解析は対象外。実LLMの品質検査は別途許可/予算を要する。
