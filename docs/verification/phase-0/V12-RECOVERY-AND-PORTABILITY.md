# V12 保留・復元

判定: **PARTIAL**（下記の実測範囲のみ PASS）。日付: 2026-11-28。

- 関連要求・受け入れ・試験: R07,R10,R11 / AC22,23,25,28 / C22,24,26,31。既存 ID の番号は維持する。
- 対象コミット: main `0695525e68994c24974b529654234051accf4a9f`。追加5件の設計commit `14ba6e7` 後にprobeを開始。検証コードの確定版は本PRのtree。
- 目的: 保留・復元に関する成立性・制約を確認し、製品を実装せず後続gateを具体化する。
- 環境・版・共通コマンド: [README](README.md)、[RUN_RESULTS](RUN_RESULTS.md)。Windows 11 build26300 / AMD64、他OS実機なし。
- 方法・証拠となるテスト: logic/test_safety.py,test_runtime.py。ソースは [probe索引](../../../verification/phase-0/README.md) から参照。

## 期待結果と実測

期待: 必要な不変条件を満たし、欠落根拠があれば安全停止し元データ・予約・秘密を保全する。

対象別revision・冪等command・無関係targetの非競合をfakeで確認。SQLite再オープンでguard保持、全lifecycle×test/summary等の許可判定拒否、view/export許可。ZIP hash・entry集合・重複/絶対/drive/../backslash/symlink/高膨張率の拒否ロジック（実fixtureは一部）を検証。

## 未検証・残余リスク

FIFO実queue/依存失敗/kill復旧、full/definitions/別installation/重複import/旧archive会計非巻戻し、JSONL参照/件数不整合、独立Markdown取込、秘密の全経路除外は未実装・未検証。

## 設計反映と判断根拠

同一DB台帳をarchiveで上書きしない設計維持。guardは世界state外、別installation付与0。probeはextractせずentry検証のみ。今回の圧縮率100/1MB/100件はfixture用で製品上限ではない。

公式資料・正本: [ADR0011](../../adr/0011-portable-markdown-archive.md)。公式仕様による確認は実接続/実機成功を意味しない。

## Phase 1 と後続工程への影響

P1 guard基盤・P3会計・P5完全portable機能のそれぞれで統合試験必須。製品import/export実装はPhase5のまま。

入力条件はテスト内の架空本文/ダミー/一時DBのみ。完全な製品機能や実サービス互換性の合格とはしない。

