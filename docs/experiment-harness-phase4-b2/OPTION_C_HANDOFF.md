# 案C 要求整理への引継ぎ

正規に到達した状態からの比較を先に扱う。既存 Native のターン進行、本人性、会計、停止、復旧を使えるので、研究用に確定規則を再実装する負担を避けられる。研究用の任意記憶や、通常製品が未到達の仮想状態の投入は案Cの対象外。固定経験で記憶整理方式を比較する E11-C1 等は既存の独立研究ランナーを維持できる。[凍結判断](FREEZE_DECISION.md) · [既存研究記録](../../verification/memory-comparison-phase3e3b/CONTINUITY_ORIENTED_RESULTS.md)

## 既存基盤と前提

- 正規 checkpoint は同世代・対応ビルド、manifest、digest、DB、元試行と checkpoint receipt を照合する。停止済みの親と確定境界から新試行を Paused で作り、親の履歴は保持する。外部台帳を巻き戻さず、子の承認・資源を個別に照合する。管理 worker の対応表、管理 journal と凍結記録を確認する。[正規復元の契約](../experiment-harness-phase4-design/INITIAL_STATE_AND_BRANCHING.md) · [既存 fork 手順](../experiment-evaluation/MANAGED_EVALUATION.md)
- 既存の停止状態でのモデル切替、限定した managed fork、子専用の grant・必要な割当を再利用候補にする。現行の managed fork には収集なしなどの条件がある。任意の設定変更、収集付き fork、互換性の異なる製品版・記憶方式の間の復元は、既存機能の対象に該当するか個別に確認する。
- Native Fake の600正常ターン、24観測、500／600 checkpoint、切替、最終復元は制御の回帰証拠。独立検証は167.79秒で成功した。実評価のデータ許可、モデル、評価指標と比較区間、実予算、実環境確認は別に決める。Phase 3b-2以降の HOLD、Phase 3c の NOT READY を維持する。[成果保全台帳](ARTIFACT_INDEX.md)
- 用途別予算・最終予約、台帳、接続承認、隔離、stop-first、Unknown の保全、明示復旧、成果物の版・来歴・欠測・保管を既存要求として引き継ぐ。運転速度・比較自動化を要求する場合もこの条件を維持する。[安全と会計](../experiment-harness-phase4-design/SAFETY_AND_ACCOUNTING.md) · [成果物と評価](../experiment-harness-phase4-design/ARTIFACTS_AND_EVALUATION.md)

## 次回に判断する事項

1. 最初の用途を、長時間再開、モデル・設定比較、製品改善、記憶整理方式の継続比較のどれにするか。既存機能だけで満たせる範囲と不足を分類する。
2. 対応する親 checkpoint・worker・製品版、子ごとに許可する変数、同一と見なす実効状態と観測条件。案Bで差が出た履歴順、乱数位置、生成ワイヤ、確定後の状態を比較手順上で区別する。
3. 親子別の承認・資源・予算、正常停止と障害後の再開、長時間観測と容量、欠測時の扱い、評価と成果物の保全範囲。異なるビルドや記憶方式の比較では互換性を先に確認し、対応がなければ条件を揃えた正規別試行も比較候補に含める。
4. 既存ロードマップへの位置付け。案Cは設計選択肢であり、Phase 4-C は既存計画の比較制御段階。Phase 4-B2 の受入・利用者判断ゲート・4-C以降の個別承認は維持し、案Cの設計検討からフェーズ再編の必要性を判断する。[正式な開発順序](../experiment-harness-phase4-design/ROADMAP.md)

今回は引継ぎ資料まで。要求整理・設計、新しい受入条件、Issueの新設、実装の着手は次の承認後に扱う。
