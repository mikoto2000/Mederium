# 第3回レビュー指摘の実装追跡

基準: main `6a77ca83aff89414087a3f42490035cbe5a20454`。2026-11-28のPhase 1〜4依頼で指摘内容を受領。過去19件の対応は従来の2記録を維持する。以下は採用方針であり、検証完了の宣言ではない。

| ID | 妥当性判定 | 対応phase | 採用方針・試験 | 状態 |
|---|---|---|---|---|
| M-11 | Accepted: probeのZIP検査では製品の攻撃面を網羅できない | 5 | strict allowlist、case衝突、正規化、実測stream上限、Slip/bomb、manifest/参照、会計非巻戻し、秘密除外。C27を拡張 | 引継ぎ。製品ZIPなし |
| M-12 | Accepted: 単接続の冪等性は競合安全性の証明にならない | 1/3 | C36: 独立したSQLite接続で同一予約の並行精算。BEGIN IMMEDIATE内で予約/口座/revision/差分を読取更新。重複/古revision/遅延/部分/途中rollback/追記訂正 | 実装前 |
| M-13 | Accepted: bytesをtoken数と呼べない | 4 | C37: byte保存制限/scalar分割/model別token計測を分離。日本語/絵文字/結合文字/Markdown/code。未保証推定は厳密予算へ不使用 | 実装前 |
| M-14 | Accepted: floorの仕様を境界値で固定する必要がある | 4 | C38: max(1,floor(turn_count*ratio/100))。99/100/101/104/105、上限/割合変更、超過、token起因を検証。100到達後次判断前圧縮の既存規則維持 | 実装前 |

製品コードへのprobe転用には個別レビューが必要。Phase 0の結果は製品のG1〜G6を通過した証拠として扱わない。
