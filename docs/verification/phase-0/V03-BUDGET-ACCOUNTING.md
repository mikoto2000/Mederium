# V03 予算・復旧

判定: **PARTIAL**（下記の実測範囲のみ PASS）。日付: 2026-11-28。

- 関連要求・受け入れ・試験: R05,R10 / AC18,19,26,29,30 / C18,19,21,29,32,33。既存 ID の番号は維持する。
- 対象コミット: main `0695525e68994c24974b529654234051accf4a9f`。追加5件の設計commit `14ba6e7` 後にprobeを開始。検証コードの確定版は本PRのtree。
- 目的: 予算・復旧に関する成立性・制約を確認し、製品を実装せず後続gateを具体化する。
- 環境・版・共通コマンド: [README](README.md)、[RUN_RESULTS](RUN_RESULTS.md)。Windows 11 build26300 / AMD64、他OS実機なし。
- 方法・証拠となるテスト: logic/test_review.py, test_safety.py, test_runtime.py、native SQLx test。ソースは [probe索引](../../../verification/phase-0/README.md) から参照。

## 期待結果と実測

期待: 必要な不変条件を満たし、欠落根拠があれば安全停止し元データ・予約・秘密を保全する。

SQLite の原子的予約、不足ロールバック、2接続の並行予約（一方のみ成功）、口座別部分精算・重複拒否・再オープン後送信意図保持を実測。SQLx rollback PASS。債務A=[8,10]、B=[0,0,5,10]、C=未吸収減額優先・吸収超過分のみ還元。金銭0かつVerifiedNoChargeと個別余力あり許可、負残高/guard拒否。

## 未検証・残余リスク

強制 kill の各命令間 crash、実 fsync/電源断、全口座種別、価格差分の追記台帳、日次/月次/DST、補充跨ぎ、当選後 revision 競合、不明課金の根拠照合は部分モデル以上未実装。

## 設計反映と判断根拠

整数演算・DB transaction・冪等キーで成立する見込み。SQLx が検証済みでも製品 schema/migration は未作成。今回の SQL は probe 専用。

公式資料・正本: [SQLx](https://docs.rs/sqlx/0.9.1/sqlx/)。公式仕様による確認は実接続/実機成功を意味しない。

## Phase 1 と後続工程への影響

P1 に reservation/intent/guard の製品契約試験を必須化。P3 有料送信前に crash/補充/訂正/部分精算全行列を通す。未達で送信不可。

入力条件はテスト内の架空本文/ダミー/一時DBのみ。完全な製品機能や実サービス互換性の合格とはしない。

