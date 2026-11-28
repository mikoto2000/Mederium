# V09 文脈・導入

判定: **PARTIAL**（下記の実測範囲のみ PASS）。日付: 2026-11-28。

- 関連要求・受け入れ・試験: R06,NFR02 / AC06,15,31 / C15,C34。既存 ID の番号は維持する。
- 対象コミット: main `0695525e68994c24974b529654234051accf4a9f`。追加5件の設計commit `14ba6e7` 後にprobeを開始。検証コードの確定版は本PRのtree。
- 目的: 文脈・導入に関する成立性・制約を確認し、製品を実装せず後続gateを具体化する。
- 環境・版・共通コマンド: [README](README.md)、[RUN_RESULTS](RUN_RESULTS.md)。Windows 11 build26300 / AMD64、他OS実機なし。
- 方法・証拠となるテスト: measure.py、model-profiles.json。ソースは [probe索引](../../../verification/phase-0/README.md) から参照。

## 期待結果と実測

期待: 必要な不変条件を満たし、欠落根拠があれば安全停止し元データ・予約・秘密を保全する。

合成3人格=27633bytes、20人格=27830bytes。WORLD4500/PLACE3300/本人SOUL10800/100turn4500/summary4500bytes。他人SOULを含めない。人数差197bytesで、人格本文/履歴の方が支配的。8192 context+出力1024のbyte代理チェックは両方拒否。

## 未検証・残余リスク

既存default WORLD/PLACEとalice/luna/shionの本人SOULを使った追加測定は、同じ合成100turn+summary込みで9373/9397/9394bytes。WORLD89/PLACE68、SOUL200/224/221bytes。長い合成SOULと分けて評価し、他者SOULは注入しない。これはサンプルの実ファイル長の計測で、100turn履歴/要約は架空fixture。

tokenizer token数・LLM文脈処理・実UX/keyboard・初回定義入力・実費用見積り・最大人数の性能限界は未検証。byte数をtoken実測や厳密安全上界と呼ばない。

## 設計反映と判断根拠

20名/Markdown上限/発話長/出力/記憶/要約の既存値は候補のまま。人数だけで開始許可せず実入力のモデル別事前判定。最大並列は初期1を推奨（負荷未測定）。180秒/100turn/20%を維持。同梱profile+sample経由、欠落値のみ高度設定。

公式資料・正本: [モデル候補](../../../verification/phase-0/model-profiles.json)。公式仕様による確認は実接続/実機成功を意味しない。

## Phase 1 と後続工程への影響

P1は入力検証・fake導線まで。P3実tokenizerとモデル別上界、P5導入UXで候補値を決定。予算未承認の推論は0回のまま。

入力条件はテスト内の架空本文/ダミー/一時DBのみ。完全な製品機能や実サービス互換性の合格とはしない。

