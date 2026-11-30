# 現在の公開行動: 検証記録

2026-12-01 / IMP-032 / R27 / AC59〜63 / Windows x64 / 基点main 864e8c2。

[依頼](../../development/CURRENT_ACTIVITY_TASK.md)、[詳細設計・影響分析](../../design/CURRENT_ACTIVITY.md)。専用worktree `.worktrees/agent-current-activity`、branch `codex/agent-current-activity`。実API/ローカルLLM推論は未実施。依存追加なし、既存MIT/Apache等のlock依存を再利用する。

## TDDとテストリスト

- engine: current_activity/activity_updates未定義のRedを確認→Green。判断途中非公開、false/沈黙/落選/継続/同一snapshot、本人有効行動・他者秘密非混入。
- storage: 未実装の公開値/保存境界を追加→複数人同時更新・公開経験・沈黙・receipt再処理Green。追加の失敗注入でrollback/再開/再起動を確認する。
- contract: 必須nullable/空白/長さ/台詞括弧/型/未知key/欠落。接続確認の旧契約は独立維持。
- UI: resident-activity未表示のRed→固定領域の行動表示とHTML escape Green。実SimulationPanelによる3画面サイズのlayout回帰・画像を確認する。
- 回帰: cargo workspace / UI / fmt / Clippy /通常・DEV build/registry / docs/backlog / 安全性 / 既存local CI。

現在: 検証作業中。最終結果・PR・CI対象SHAは後続追記する。実モデルの意味的外面性/継続性/発話整合、token・長時間消費、人間のながら体験、全OSは未検証。

## 安全性・自己レビュー

通常DTOはcurrentActivityのみ追加しreason/意思/他者MEMORYを返さない。全在席判断は同じ保存値。行動を命令として解釈せず、他者・世界に強制副作用なし。既存予算予約/精算/Unknown/会計ガード/同execution自動再送禁止は維持。行動専用呼出し0、回数計上の追加0。自然言語の意味的秘密漏洩はprompt遵守に依存する残存リスクとして記録する。追加LLMによる診断/分類や無許可推論なし。

## 個別検証結果

- engine 10件、公開行動storage 6件、UI 70件成功。保存失敗triggerで公開値/履歴rollback、receipt再実行、同一値/null継続、pause/reopenを確認。旧DB migration回帰も37版へ対応。
- 最初のworkspace試験はsandbox内のローカルsocket拒否と旧fixture/移行固定値で失敗。通常権限でmock HTTPが成功し、残った新テストのWindows SQLite削除時の接続残存は既存store.closeをawaitして修正。失敗ログは作業記録へ保全。
- 実SimulationPanelを架空データでheadless Chrome検証。3通常サイズに加え12人/64文字/未設定の2サイズstressを含む5ケース成功。会話scroll/新着追従/操作領域/横溢れ/行動枠の上限を確認。指定390pxのWindows Chrome実viewportは500pxであり390 CSS px実機保証ではない。Computer Use/人間操作/全OSは未実施。

![通常観察](observation-1182.png)

[800px指定](observation-800.png)、[小ウィンドウ](observation-small.png)、[12人](observation-many.png)、[小ウィンドウ12人](observation-small-many.png)。提供原本/旧AOD画像は変更しない。

実モデルの外面性・言い換えによる変化過多・他者の反応・睡眠と発話・人格/設備整合、ながら観察の満足度、実token量は未検証。IMP-032は採用/検証中を維持し、Mock成功で完了へ変更しない。

固定2住人入力（WORLD=Garden、PLACE=Lounge、SOUL=Kind、経験なし）のUTF-8量: 旧decision-v2 1100 byte → decision-v3 2282 byte（+1182）。新入力はRust request実生成でも2,282 byteを確認。token換算ではなく文字列量であり、token課金はモデル別の実usageで扱う。100ターンMockシナリオで行動変更が要約入力に入ること、退席/人格編集/記憶保全/復旧/再起動の既存テスト2件も成功。

PRは[#28](https://github.com/mikoto2000/Mederium/pull/28)。差分自己レビューでrequestの同一内容のif/elseを見つけて簡素化。初回clean HEAD 98b6e7dのCIは実行途中で明示中断し、成功扱いしない。外部レビュー投稿/未解決threadは照会時0件。通常版・DEV分離、保存receipt、会計と公開の分離を確認。独立した第三者レビューは未実施。最終HEADで全ローカルCIを再実行する。
