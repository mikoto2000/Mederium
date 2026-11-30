# 活動・金銭分離のセキュリティレビュー

対象: R09/R22/AC49–54。自己レビュー。最終CI/PRで未解決レビューがないことは別途確認する。

| ID | 観点と対応 | 根拠 |
|---|---|---|
| BUD-01 | 未設定を上限なしにしない。承認はworld/profile/connection/contractに関連付け、画面確認時のrevisionもCAS検証。予約/送信意図/claimで凍結条件を再検証 | money_policy、uncapped_inference、実IPC |
| BUD-02 | Protectedは従来5口座・厳格見積り、Uncappedは明示条件下の活動口座だけ。guard/負残高/保留は切替で破棄しない | native binding、budget definitions、既存guard回帰 |
| BUD-03 | 上限再有効化で当期利用を無視しない。不明/未着料金は拒否、既知額は原実行とcanonical settlementで一度反映 | catchup/訂正fixture |
| BUD-04 | 料金不明を0にせず、API報告/算出/推定/無課金と区別。生数値から整数演算で変換し、float・不正/範囲外・sub-nano値の0補完なし | fee_facts、response_contract |
| BUD-05 | 送信済み/不明のIDを自動再送しない。固定架空試験に回数/出力/承認期限を適用し住人予算と分離 | 既存probe/gateway、JSON形式検証 |
| BUD-06 | 秘密をDB/log/fixture/export/IPCへ追加しない。DEVは別feature/binary/frontend/ACL/read-only、通常観察に内部データを足さない | inspector試験、normal/DEV境界検証 |
| BUD-07 | 旧Moneyは互換読取りのみ。旧会計/記憶を残し新方式/容量を明示、migrationは追加テーブルと旧凍結料金の複写のみ | schema35→36 fixture |

新規依存なし。既存MITライセンス構成を継続。料金資料の確認に公式OpenRouter文書を参照したが、実APIは未実施。期限切れ証拠を自動採用する案は自動承認レビューで拒否され、実装していない。既存の期限検証を維持し、明示的な新設定/再確認で対応する。

最終差分・全ローカルCI・GUI・PRレビューの結果はRUN_RESULTSへ追記する。外部の独立レビューを受けたと偽って扱わない。


最終自己レビューでは、native送信条件の再検証、料金整数変換、catchupと遅延訂正、旧Money非破壊移行、通常/DEV IPC境界、承認時の本文表示を確認した。古いUI案内と隔離fixtureの時刻競合を修正し、重大な未解決事項は見つかっていない。レビュー提出/未解決threadの実状態と最新HEAD CI結果はPR #20で確認する。これは独立した第三者による承認ではない。
