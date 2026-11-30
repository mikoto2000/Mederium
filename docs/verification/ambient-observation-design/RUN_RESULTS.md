# AOD設計・調査の実行記録

## 作業範囲

[今回依頼](../../development/AMBIENT_OBSERVATION_TASK.md)を原文で保存。基点main e4a0990、専用worktree .worktrees/ambient-observation-design、branch codex/ambient-observation-design。設計・調査・静的モック・比較/実装計画・関連仕様と台帳の更新。製品コード/DBschema/依存の追加変更、実LLM、Computer Useは行わない。個別採用と製品着手は別判断。

## 根拠と検証

最新mainのDomain/Engine/driver/予約/厳格parse/経験・記憶投影/DEV inspector/Theme/住人画像を読み、原本UI仕様/PNGと後続変更を確認。記憶中心のInspector、JSONL writer未実装、元気による2段階制御とenergy0予約gate、既承認decision-v2を確認した。

既存開発DBはmode=ro/query_onlyの読取transactionで、turn117〜146の凍結Decision紐付け43件が旧decision-v1だったことだけを集計。本文・架空理由・キーは読まず、書込み/新推論なし。以前の30ターン集計は最新v2の品質測定にしない。

TDD: 静的mock/schema構造の4テストを先に作り、未存在によるRedを確認。mock3状態/dialogと閉じた候補schemaを追加してGreen。HTML整形と表示案の整理後も4件Green。検査はartifactの構造に限定し、まだない製品行動・新parser・実LLM品質の合格とは呼ばない。資料PNGは隔離headless Chromeから出力し、原本PNGを上書きしない。

## 安全性自己レビュー

追加LLM/乱数/自動再送なし。実行可能な製品command/新しいprovider経路は追加せず、静的mockにはscript/外部asset/送信actionを持たせない。原文依頼・設計と実装を区別。秘密/生snapshot/内部推論の収集・外部送信なし。正常沈黙の投影と現行予算/記憶保護を変更しない。意味的外面性/発話整合/元気0/情景の持続等は未決として明示し、未承認製品をリリースしない。

## CI・PR・統合

文書/台帳/新artifactテスト/書式・差分で検証する。製品ファイルを変更しないため全製品CIの再ビルドを必須にせず、過去の合格を新機能の成功へ転用もしない。Actionsは利用者が停止したまま、既存のローカルCI後マージ指示を適用。実施コマンド/最新SHA/PR/レビュー/統合/main回帰/専用worktree清掃は後続で追記する。


追加検査をDocumentation workflowとlocal_ci.ps1へ登録した。停止状態を解除する変更ではない。新しいartifact検査1stepにより、将来の製品local_ciは全41項目になる。PR25の全40項目結果と混同しない。今回は変更範囲に対応するDocumentation各コマンドをローカルで実施し、製品挙動の未実装を理由にMockの合格を捏造しない。


## 対象SHAと検査結果

[PR #27](https://github.com/mikoto2000/Mederium/pull/27)。`8d6040ed99b74c01eeccb8c44e4ed2ac6abb6d43` のDocumentation相当+artifact検査12項目がローカルで全合格（`.workflow-state/ambient-design-ci/summary.json`）。文書193件、台帳12件、mock/schema4件、Prettier、空白/製品非変更、pure safety models、隔離Reactのinstall/test、boundary/native test、隔離Tauri buildを含む。実provider/手動スリープ/製品GUIは実行していない。

自己レビューで比較runを「最大20開始turn」と明確化し、正常終端不足を埋める自動延長を禁止。後続追補は評価計画/PR参照/結果記録のみで、製品コードや候補schema/mock/検査codeは上記対象と同一。最終headの再検証とマージ/main整合・清掃は同PRと後続記録で追跡する。


最終レビュー追補: `42cfd7e341b954447e87b7dd9f0c8707d964001a` でも同じ12項目が全合格（`.workflow-state/ambient-design-ci-final/summary.json`）。その後の表示設計の明確化は、行動差分を主チャットへ全件常設しないこと、現在値/ログを同じread snapshotへ揃えること。保存/経験/DEVのeventは削らない。候補テスト/仕様に反映し、文書とartifact/台帳の再検査を行う。製品ファイルと検証codeは変えない。
