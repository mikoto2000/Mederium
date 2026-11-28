# V11 記憶・復旧

判定: **PARTIAL**（下記の実測範囲のみ PASS）。日付: 2026-11-28。

- 関連要求・受け入れ・試験: R06 / AC20,21 / C20,23。既存 ID の番号は維持する。
- 対象コミット: main `0695525e68994c24974b529654234051accf4a9f`。追加5件の設計commit `14ba6e7` 後にprobeを開始。検証コードの確定版は本PRのtree。
- 目的: 記憶・復旧に関する成立性・制約を確認し、製品を実装せず後続gateを具体化する。
- 環境・版・共通コマンド: [README](README.md)、[RUN_RESULTS](RUN_RESULTS.md)。Windows 11 build26300 / AMD64、他OS実機なし。
- 方法・証拠となるテスト: logic/test_memory_recovery.py,test_safety.py,test_runtime.py。ソースは [probe索引](../../../verification/phase-0/README.md) から参照。

## 期待結果と実測

期待: 必要な不変条件を満たし、欠落根拠があれば安全停止し元データ・予約・秘密を保全する。

UTF-8 scalarで31byte以下に分割し結合文字/ZWJ/日本語原文のcoverage一致。grapheme表示を分割する場合があるがscalarは壊さない。SQLite CASで旧attempt/欠落本文/重複head更新拒否、staging全保持。無縮小/depth16/call128で停止。本人のみの情報projectionを検査。

## 未検証・残余リスク

強制プロセスcrash、全段階のstaging再開・追加予約・中間要約の再注入抑止、既存summary再圧縮全行列、実LLM品質/費用は未検証。原文保持+CASは実SQLite、分割・有限性はfake。

## 設計反映と判断根拠

active head更新は選択attemptとrevision両方のCAS、本文とcoverage検証後のみ。未取得/非縮小は保全停止、新ID復旧。16/128は終端機構を確認した候補で品質の妥当値未確定。

公式資料・正本: [記憶正本](../../simulation/MEMORY_MANAGEMENT.md)。公式仕様による確認は実接続/実機成功を意味しない。

## Phase 1 と後続工程への影響

P2/P4で復旧全行列とcoverage/予算/選択attemptの原子契約が通るまで自動圧縮を解放しない。実モデル品質は許可が得られる時点で別評価。

入力条件はテスト内の架空本文/ダミー/一時DBのみ。完全な製品機能や実サービス互換性の合格とはしない。

