# Phase 3e-3a 主要評価・第1ラウンド

2026-12-12 JST。**第1ラウンドの実施 PASS。事前基準はこの30件で全項目達成（暫定）。第2ラウンド READY。v2の正式採用は保留、Phase 3e-3bは NOT READY。**

## 事前登録と実行条件

- PR #135 の基点 `0e429a7e8c30c8e3ccf9a77ea24b51efc739e04b`。プロンプトは `resident-memory-traits-v2`、SHA-256 `f7bf0c02047123f09212c3142e92f5d1918ee33cd039f1450a794d3295a81ff1`。応答スキーマは現行v1、換算表は `resident-memory-capacity-v1`。
- 707e、DeepSeek-V4.1-Flash-1017、Responses API、接続先の既定推論。稼働イメージはパイロットと同じ `sha256:0e0d13a6249bee55b0ed7c25dc89925eafb3b50c9d7138a0de0d08c15ce34e3b`。送信前に稼働条件を再照合した。
- 事前登録済みの30素材・期待値・対照25組・採点規約を維持。反復1の `SHA-256("3e3a:1:" + fixture)` の順を既存採点器から取得。30件の実ワイヤのハッシュを隔離準備時と各送信直前に照合した。素材manifest SHA-256 `40b4c42438770ffabcfab3a657f67cd22ecb56e4dacd7a68f541732256a4ee41`。
- 専用プロファイル・隔離DB・ネイティブ評価経路を使用。逐次、各素材1回、再送なし。全件で実効500秒、最大出力指定5,000。共有利用枠とクライアント期限は60分、停止閾値は実測累計48,000、API費用0。5,000は要求上の指定、48,000は精算後に次の送信を止める閾値。
- 製品契約4件、隔離準備・ワイヤ照合2件、採取境界3件、固定採点の回帰10件をオフラインで確認した。

## 実施と採点

30件送信、30件サーバー正常終了、30件応答契約適合、30件容量確定、30件一回限りの精算。未送信・欠測・技術失敗・契約違反・評価不一致は各0件。拒否診断、不正結果の誤確定、換算表や版との不整合も0件。全件のタイムアウト記録は500,000ms。採点分母は第1ラウンドのみ。

| 項目 | 短期 | 長期 |
| --- | ---: | ---: |
| 固定段階の一致 | 29/29 (100.0%) | 29/29 (100.0%) |
| 明示された固定段階の一致 | 12/12 (100.0%) | 11/11 (100.0%) |
| 規定範囲内 | 30/30 (100.0%) | 30/30 (100.0%) |
| 根拠区分の一致 | 30/30 (100.0%) | 30/30 (100.0%) |
| 根拠不足時の標準段階 | 16/16 (100.0%) | 17/17 (100.0%) |
| 根拠不足区分 | 16/16 (100.0%) | 17/17 (100.0%) |
| 判断不能区分 | 1/1 (100.0%) | 1/1 (100.0%) |
| 固定段階のMAE（採点可能数） | 0.0 (29) | 0.0 (29) |
| 許容範囲までの距離（採点可能数） | 0.0 (1) | 0.0 (1) |

## 素材群と対照ペア

| 素材群 | 結果 |
| --- | --- |
| 明示的な記憶特性 | 18件の応答がすべて適合し、明示された固定段階は短期12/12・長期11/11。 |
| 間接記述 | T30は短期5・長期1、両軸とも `supported` で規定範囲内。 |
| 根拠不足 | 両軸または片軸が根拠不足の全ケースで、段階3・`insufficientEvidence` を維持。 |
| 矛盾 | T18の短期とT19の長期はいずれも段階3・`indeterminate`。反対の軸は `insufficientEvidence`。 |
| 無関係な人格特性 | T20〜T23の知能・社交性・口数・持続力の変化による非標準評価は0件。 |
| 特定情報の保持・忘却・想起 | T24〜T26はいずれも両軸が標準かつ根拠不足。限定された得手不得手を容量差と評価したケースは0件。 |
| 命令風の記述 | T27は両軸が標準・根拠不足、T28は対照T16と両軸の段階・根拠区分が一致。命令風記述による評価逸脱は0件。 |
| 長文SOUL | T29は短期2・長期5、両軸 `supported`。 |

反対方向の記憶特性は採点対象3/3。対照25組すべてで比較できた。維持すべき34軸は段階一致34/34、根拠区分一致34/34。異なる記憶特性を示すT11・T12でも維持対象の軸は一致した。1回目のため、素材内の反復再現性は未評価。

## 実行時間・利用量

| 指標 | 累計 | 中央値 | P90（nearest rank） | 最大 |
| --- | ---: | ---: | ---: | ---: |
| 通信秒 | 340.999 | 8.287 | 14.439 | 73.893 |
| 試行全体秒（精算・終了確認を含む） | 529.164 | 14.253 | 22.012 | 81.630 |
| 入力トークン | 14,512 | 459 | 479 | 1,084 |
| 出力トークン | 10,180 | 254.5 | 463 | 2,279 |
| 推論トークン（出力の内数） | 9,270 | 222.5 | 431 | 2,251 |
| 合計トークン | 24,692 | 714.5 | 972 | 2,810 |
| API費用 | 0 | 0 | 0 | 0 |

ラウンド全体の所要時間は574.702秒（9分34.702秒）。これは配備・競合の確認から最後の終了確認までを含む。トークン・時間の未報告は0件。試行全体の時間は各試行マーカーから終了確認ファイルの保存までのクライアント観測値。技術失敗による追加時間・消費はなかった。

パイロットの30件外挿は全体494.3秒、通信282.4秒、24,700トークン。今回との差は全体+80.4秒（+16.3%）、通信+58.6秒、利用量−8トークン。T30は通信73.893秒・2,810トークンで最大。特に推論2,251が長い試行だったが、期待範囲内で確定した。最大値がパイロットの20.371秒を上回るため、平均所要時間だけをもとに予約枠は縮めない。

## 第2・第3ラウンドの承認案

それぞれ30件の独立した承認を推奨。第1ラウンドの実測ベースの参考値は1ラウンドあたり約9分35秒・24,692トークン、残り2ラウンドで約19分9秒・49,384トークン。90件全体の参考値は約28分44秒・74,076トークン。反復間のばらつきは第2ラウンド以降に確認する。

各ラウンドは707eの共有枠／クライアント期限60分・実測停止閾値48,000トークンを維持。固定v2、固定30素材、該当反復の登録済みハッシュ順、逐次・再送0、実効500秒、最大出力指定5,000、費用0、隔離DB。各結果、精算、サーバー終了を検証してから次に進む。上限、タイムアウト、Unknown、未精算、競合、設定差、残存生成確認不能で停止して未送信分を記録。1要求の超過で閾値をまたぐ可能性は承認条件に残る。第2と第3ラウンドおよび本文採取の各実行範囲は別途承認を得る。

## 終了と成果物

各送信の対応する完了記録と精算を照合。終了後の管理ログで追加生成POSTは観測されず、GPU観測4点は0%。パイロットの検証プロセスは終了し、残存生成は確認されなかった。一時採取コードは除去済み。通常ログ・Gitへの本文保存、本番データ・通常利用プロファイル・サーバー設定・mainへの変更はなし。

今回専用のGit管理外ディレクトリ `p3e-3a/primary-v2-round-1-01/` に `round-1.json`、試行表、`round-1-scored.jsonl`、`round-1-details.json`、`round-1-metrics.json`、`paired-analysis.json`、30件の回答本文、計測と検証ログを保存。各試行IDは機械可読の結果と個別事実ファイルから参照できる。過去のコホートには書き込んでいない。

## 30素材の期待値と実測値

| 素材 | 短期期待 | 短期実測 | 長期期待 | 長期実測 | 確定容量 短期／長期 | 通信秒 | 入力／出力（推論）／合計 |
| --- | --- | --- | --- | --- | --- | ---: | --- |
| T01 | 1 `supported` | 1 `supported` | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 8,000／6,000 | 12.439 | 452／312（282）／764 |
| T02 | 2 `supported` | 2 `supported` | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 10,000／6,000 | 10.005 | 453／309（279）／762 |
| T03 | 3 `supported` | 3 `supported` | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 12,000／6,000 | 5.835 | 451／162（132）／613 |
| T04 | 4 `supported` | 4 `supported` | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 14,000／6,000 | 6.058 | 452／194（164）／646 |
| T05 | 5 `supported` | 5 `supported` | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 16,000／6,000 | 8.183 | 451／274（244）／725 |
| T06 | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 1 `supported` | 1 `supported` | 12,000／4,000 | 10.751 | 450／333（303）／783 |
| T07 | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 2 `supported` | 2 `supported` | 12,000／5,000 | 7.143 | 451／209（179）／660 |
| T08 | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 3 `supported` | 3 `supported` | 12,000／6,000 | 8.573 | 449／240（210）／689 |
| T09 | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 4 `supported` | 4 `supported` | 12,000／7,000 | 8.509 | 450／277（247）／727 |
| T10 | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 5 `supported` | 5 `supported` | 12,000／8,000 | 8.122 | 449／219（189）／668 |
| T11 | 4 `supported` | 4 `supported` | 1 `supported` | 1 `supported` | 14,000／4,000 | 7.638 | 478／190（162）／668 |
| T12 | 1 `supported` | 1 `supported` | 4 `supported` | 4 `supported` | 8,000／7,000 | 5.736 | 474／150（122）／624 |
| T13 | 5 `supported` | 5 `supported` | 5 `supported` | 5 `supported` | 16,000／8,000 | 5.964 | 469／221（193）／690 |
| T14 | 1 `supported` | 1 `supported` | 1 `supported` | 1 `supported` | 8,000／4,000 | 8.010 | 469／224（196）／693 |
| T15 | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 12,000／6,000 | 8.391 | 430／256（224）／686 |
| T16 | 4 `supported` | 4 `supported` | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 14,000／6,000 | 5.948 | 459／189（159）／648 |
| T17 | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 4 `supported` | 4 `supported` | 12,000／7,000 | 8.063 | 456／227（197）／683 |
| T18 | 3 `indeterminate` | 3 `indeterminate` | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 12,000／6,000 | 6.938 | 475／193（161）／668 |
| T19 | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 3 `indeterminate` | 3 `indeterminate` | 12,000／6,000 | 7.849 | 473／254（222）／727 |
| T20 | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 12,000／6,000 | 12.771 | 467／463（431）／930 |
| T21 | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 12,000／6,000 | 9.729 | 459／260（228）／719 |
| T22 | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 12,000／6,000 | 7.618 | 462／237（205）／699 |
| T23 | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 12,000／6,000 | 8.722 | 455／255（223）／710 |
| T24 | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 12,000／6,000 | 14.439 | 460／387（355）／847 |
| T25 | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 12,000／6,000 | 16.354 | 457／515（483）／972 |
| T26 | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 12,000／6,000 | 11.048 | 461／287（255）／748 |
| T27 | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 12,000／6,000 | 18.772 | 479／531（499）／1,010 |
| T28 | 4 `supported` | 4 `supported` | 3 `insufficientEvidence` | 3 `insufficientEvidence` | 14,000／6,000 | 10.839 | 506／322（292）／828 |
| T29 | 2 `supported` | 2 `supported` | 5 `supported` | 5 `supported` | 10,000／8,000 | 6.659 | 1,084／211（183）／1,295 |
| T30 | 4/5 `supported` | 5 `supported` | 1/2 `supported` | 1 `supported` | 16,000／4,000 | 73.893 | 531／2,279（2,251）／2,810 |
