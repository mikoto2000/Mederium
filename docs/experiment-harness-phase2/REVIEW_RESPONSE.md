# Phase 2b の継続レビュー R10〜R14

レビュー済み 9aeebf3 を含む PR #123 の追跡表。main 1bf6c7d の設計文書変更を取り込んだ。

| 指摘 | 実装と確認したこと | 判定 |
|---|---|---|
| R10 | Python CLI と実 worker から専用 OS キー、route・モデル・試行に束縛した承認、G2、最終 dispatch、PinnedTransport、ループバック TLS を結合。切替で CLI が強制終了しても B の受信は0。明示 resume で進行。異常応答と3つの終了境界で送信数・保留を確認。 | PASS |
| R11 | 原資料と独立承認 digest、料金版・モデル・経路・トークン上界・整数通貨・手数料を照合。確定精算は外部 CLI で4要求44単位、計数を含む native 試験で2要求49単位。欠落 usage は最大保留。 | PASS |
| R12 | 割当機関の原資料による取得、監視更新、再割当なしの失効、owner 喪失時の排他保持、drain 証拠付き解放を検証。SQLite writer ロック内で期限と資源を判定。 | PASS |
| R13 | G2 と外部予約の試行を照合し、明細で30から31トークンに訂正。旧新精算の履歴と同一操作の再送、未送信を証明できる場合だけの解放を確認。 | PASS |
| R14 | 外部 CLI と G2 で500・600正常ターンに停止。排他資源を A から B に引き渡し、24観測、343発話、257沈黙、記憶25件、2つの完全 checkpoint、外部台帳の969要求を照合。 | PASS |

R10 と R11 の実装は f6febe9、9fbda29、29871e8、R12 は 76e3b02、R13 は 12eb6f4。過去の実行と今回の受入を検証記録で区別する。

[HTTPS とループバック](REAL_TRANSPORT.md) · [料金と精算](BUDGET_AND_SETTLEMENT.md) · [検証](VERIFICATION.md) · [引き継ぎ](HANDOVER_PHASE3.md)
