# V05 ターン・sleep

判定: **PARTIAL**（下記の実測範囲のみ PASS）。日付: 2026-11-28。

- 関連要求・受け入れ・試験: R02,R10 / AC02,27 / C02,C30。既存 ID の番号は維持する。
- 対象コミット: main `0695525e68994c24974b529654234051accf4a9f`。追加5件の設計commit `14ba6e7` 後にprobeを開始。検証コードの確定版は本PRのtree。
- 目的: ターン・sleepに関する成立性・制約を確認し、製品を実装せず後続gateを具体化する。
- 環境・版・共通コマンド: [README](README.md)、[RUN_RESULTS](RUN_RESULTS.md)。Windows 11 build26300 / AMD64、他OS実機なし。
- 方法・証拠となるテスト: logic/test_runtime.py,test_review.py。ソースは [probe索引](../../../verification/phase-0/README.md) から参照。

## 期待結果と実測

期待: 必要な不変条件を満たし、欠落根拠があれば安全停止し元データ・予約・秘密を保全する。

fake monotonic clockで推論600秒中の180秒tickを無視し、完了+180=780で次回開始。埋合せなし。BudgetWaiting+開始意図ありのみ管理変更後再開、Pausedは不変、参加者0はStopped。

## 未検証・残余リスク

実OS sleep/復帰通知、アプリ終了・kill、同一datastoreのプロセスlock、時計巻戻りの実通知は未検証。単一actor実装の実測ではなく純粋モデル。

## 設計反映と判断根拠

時計をmonotonic待機と会計calendarへ分離。sleep/終了/異常復旧ではrun_intentを落とす。実時間180秒待機を速い時計テストと混同しない。

公式資料・正本: [Tauri lifecycle](https://v2.tauri.app/concept/process-model/)。公式仕様による確認は実接続/実機成功を意味しない。

## Phase 1 と後続工程への影響

P1 native driverで多重起動排除・sleep復帰の実機試験を完了するまで自動連続実行を解放しない。

入力条件はテスト内の架空本文/ダミー/一時DBのみ。完全な製品機能や実サービス互換性の合格とはしない。

