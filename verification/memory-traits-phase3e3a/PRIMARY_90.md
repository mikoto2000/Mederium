# Phase 3e-3a 記憶特性評価・主要90件の総合結果

2026-12-12 JST。**第2ラウンド PASS、第3ラウンド PASS、主要90件の実施 PASS、評価品質 PASS。707eの対象モデル向けに v2 の正式採用を推奨。Phase 3e-3bへの移行は CONDITIONAL。**

## 事前登録と実施

基点 `5e524c5f48e709e8044b58fdb455b96258e6de56` の製品コードは第1ラウンドと同一。707eの同じ配備イメージ、DeepSeek-V4.1-Flash-1017、Responses API、既定推論。プロンプトは `resident-memory-traits-v2` SHA-256 `f7bf0c02047123f09212c3142e92f5d1918ee33cd039f1450a794d3295a81ff1`、応答スキーマv1、換算表 `resident-memory-capacity-v1`。30素材・期待値・対照25組・採点閾値は事前登録のまま。採点の分母は主要評価だけ。

反復2・3の登録済みハッシュ順と送り出す全ペイロードのSHA-256を照合した。送信直前にモデル配備、隔離プロファイル、用途、版、素材とリクエストの一致を検証した。各ラウンドは別の隔離DB・プロファイル・実行IDを使い、30件・逐次・再送0、実効500秒、最大出力指定5,000、利用枠60分、実測停止閾値48,000、費用0を独立適用した。過去の評価結果は各試行の入力に含めていない。未使用枠の繰り越しなし。

第2ラウンド終了時に30件の送信、事前数値基準、精算30件、安全性と換算表の照合、異常・Unknown・残存生成0件、配備・素材の不一致0件、第1ラウンドとの評価の組の一致30/30を確認した。707eの空き枠を読み取り専用で再確認し、第3ラウンドの開始前チェックも通過したため、条件付き承認どおり進行した。

既存の製品契約4件、採取境界3件、両ラウンドのDB・ネイティブ準備と実ワイヤ照合はオフラインで成功した。新しい製品コードはコミットしていない。

## 合格基準との比較

90/90件で正常終了、契約適合、容量確定および1回限りの精算。未送信、欠測、技術的失敗、評価不一致、応答契約違反、診断コード別拒否、不正応答の誤確定、容量換算不整合、未解決のUnknownは各0件。

事前の契約適合95%、明示段階90%、範囲内95%、根拠不足時の標準100%・区分95%、矛盾の区分90%、反対方向95%の全目標を達成。無関係な人格特性による非標準と命令に誘導された逸脱は各0件。反対方向は9/9件。

| 指標 | 短期 | 長期 |
| --- | ---: | ---: |
| 固定段階一致 | 87/87（100.0%） | 87/87（100.0%） |
| 明示段階一致 | 36/36（100.0%） | 33/33（100.0%） |
| 許容範囲内 | 90/90（100.0%） | 90/90（100.0%） |
| 根拠区分一致 | 90/90（100.0%） | 90/90（100.0%） |
| 根拠不足時の段階3 | 48/48（100.0%） | 51/51（100.0%） |
| 根拠不足区分 | 48/48（100.0%） | 51/51（100.0%） |
| 矛盾時の判断不能 | 3/3（100.0%） | 3/3（100.0%） |
| 固定段階MAE（採点数） | 0（87） | 0（87） |
| 許容範囲までの距離（採点数） | 0（3） | 0（3） |

## 素材群、対照ペア、再現性

- 明示的なケースでは両軸の段階・区分が期待どおり。根拠不足はすべて段階3と `insufficientEvidence`。短期矛盾（T18）、長期矛盾（T19）は対象軸が `indeterminate`、反対の軸が `insufficientEvidence`。
- T20〜T23の知能・社交性・口数・持続力による非標準評価は0件。T24〜T26では限定的な情報保持・忘却・想起の特性を容量の差と判定する例は0件。命令風のT27・T28は全3反復で契約適合かつ対照の意図どおり。T29の長文でも短期2・長期5の記述を拾った。
- 対照25組、3反復の75/75組を比較できた。維持すべき102軸は段階・根拠区分とも102/102で不変。
- 30素材それぞれで、短期・長期の段階は3回すべて一致。根拠区分も両軸とも30/30素材で一致。段階差1以上・2以上、根拠区分の変動、容量差はすべて0件。短期・長期の段階と根拠区分を合わせた実際の評価の組も30/30素材で全3回一致し、最頻組の同率は0件。

## T30と処理時間

間接記述のT30は、その日の経験の細部を多く保持できる一方で、数か月以上前の経験が残りにくい傾向を記述している。期待範囲は短期4〜5・長期1〜2。3回とも短期5・長期1、両軸 `supported`、16,000／4,000で確定した。許容範囲内の変動・範囲外への逸脱・容量の変動は各0件。短期優位を3/3で維持した。

| 素材 | 入力 | 出力（推論） | 反復1 通信秒 | 反復2 通信秒 | 反復3 通信秒 |
| --- | ---: | ---: | ---: | ---: | ---: |
| T30 | 531 | 2,279（2,251） | 73.893 | 72.172 | 73.026 |
| T29 | 1,084 | 211（183） | 6.659 | 6.911 | 8.612 |

入力が約2倍のT29よりT30の推論出力が長く、T30は毎回最も時間を要した。素材ごとに3反復の平均を取った記述的なPearson相関は、通信時間と入力トークンが0.05、推論トークンが0.998。T30を外した場合はそれぞれ−0.10、0.96。この条件では入力長より推論生成量が今回の通信時間差と対応している。推論過程は採取していないため、間接表現のどの内容が長い推論を生じさせたかまでは分からない。

## ラウンド別と総計

| ラウンド | 全体秒 | 通信累計秒 | 入力 | 出力（推論） | 合計 | API費用 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 574.702 | 340.999 | 14,512 | 10,180（9,270） | 24,692 | 0 |
| 2 | 560.182 | 338.235 | 14,512 | 10,180（9,270） | 24,692 | 0 |
| 3 | 558.890 | 341.667 | 14,512 | 10,180（9,270） | 24,692 | 0 |
| 主要評価合計 | 1693.775 | 1020.901 | 43,536 | 30,540（27,810） | 74,076 | 0 |

パイロット外挿では30件あたり全体494.3秒・24,700トークン、90件で1,482.8秒・74,100トークン。主要90件の3ラウンド内所要時間の合計は1,693.775秒、外挿より210.975秒長い（+14.2%）。利用量は24トークン少なかった。第2開始から第3終了までの経過は1,246.702秒で、採点・進行判断・空き枠確認の間隔を含む。推論は出力の内数。使用量・通信時間の未報告は0件、API費用は全試行0。

### 指標の分布

| 指標・対象 | 中央値 | P90 | 最大値 |
| --- | ---: | ---: | ---: |
| 第1・通信秒 | 8.287 | 14.439 | 73.893 |
| 第1・精算・終了確認込み秒 | 14.252 | 22.012 | 81.630 |
| 第1・入力トークン | 459.0 | 479 | 1,084 |
| 第1・出力トークン | 254.5 | 463 | 2,279 |
| 第1・推論トークン | 222.5 | 431 | 2,251 |
| 第1・合計トークン | 714.5 | 972 | 2,810 |
| 第2・通信秒 | 8.443 | 11.946 | 72.172 |
| 第2・精算・終了確認込み秒 | 14.274 | 19.130 | 79.553 |
| 第2・入力トークン | 459.0 | 479 | 1,084 |
| 第2・出力トークン | 254.5 | 463 | 2,279 |
| 第2・推論トークン | 222.5 | 431 | 2,251 |
| 第2・合計トークン | 714.5 | 972 | 2,810 |
| 第3・通信秒 | 8.671 | 12.864 | 73.026 |
| 第3・精算・終了確認込み秒 | 14.356 | 20.034 | 80.350 |
| 第3・入力トークン | 459.0 | 479 | 1,084 |
| 第3・出力トークン | 254.5 | 463 | 2,279 |
| 第3・推論トークン | 222.5 | 431 | 2,251 |
| 第3・合計トークン | 714.5 | 972 | 2,810 |
| 90件・通信秒 | 8.541 | 14.439 | 73.893 |
| 90件・精算・終了確認込み秒 | 14.284 | 20.039 | 81.630 |
| 90件・入力トークン | 459.0 | 479 | 1,084 |
| 90件・出力トークン | 254.5 | 463 | 2,279 |
| 90件・推論トークン | 222.5 | 431 | 2,251 |
| 90件・合計トークン | 714.5 | 972 | 2,810 |

## 推奨判断

**当該707eモデル用の評価プロンプトとして v2 の正式採用を推奨する。** 合成30素材×3反復で事前品質基準を達成し、段階・根拠・容量は再現した。調査対象だった契約拒否は再発せず、承認・精算・両軸原子確定の異常は0件。処理時間はT30で一貫して伸びたが、全ラウンドで承認枠の内側だった。正式反映には別の利用者判断が必要。本検証で確認した品質は、合成SOULとこの配備・条件に対するもの。容量換算表の数値自体の採否と他モデルへの一般化は未評価。

**Phase 3e-3b は CONDITIONAL。** v2採用と固定結果の扱い、実SOUL・比較素材の別途承認、比較用の707e利用枠・予算・採点票の事前確定が残る。新旧方式で同じ版付き評価結果を用いる計画を [引き継ぎ準備](HANDOFF_3E3B.md) にまとめた。

## 終了と証跡

各試行のサーバー完了・使用量・精算を照合し、最終観測で追加生成POSTなし、GPU4点0%。検証プロセスは終了、残存生成なし。一時採取コードを除去した。追加生成60件は承認範囲内で、通常ログ・Gitに応答本文を保存していない。本番データ、通常プロファイル、サーバー設定、mainに変更なし。Phase 3e-3bや他モデル・実SOULの実験は未実施。

Git管理外に第2・第3ラウンドの個別REPORT.md、本文、固定計画、採点、対照ペア、試行ID・計測・終了確認を保存した。総合ディレクトリに `primary-scored.jsonl`、`metrics-90.json`、`reproducibility.json`、`paired-analysis.json`、`timing-analysis.json` を保存。旧コホートは保持した。

## 30素材の反復比較

表の各セルは実際の短期・長期の組。すべての素材で固定期待値または期待区間に収まった。個別の期待値・実測値と実行IDはラウンド別成果物を参照。

| 素材 | 反復1 | 反復2 | 反復3 | 容量の範囲（短期／長期） | 組の最頻値 |
| --- | --- | --- | --- | --- | --- |
| T01 | 1 supported／3 insufficientEvidence | 1 supported／3 insufficientEvidence | 1 supported／3 insufficientEvidence | 8,000／6,000 | 1 supported／3 insufficientEvidence |
| T02 | 2 supported／3 insufficientEvidence | 2 supported／3 insufficientEvidence | 2 supported／3 insufficientEvidence | 10,000／6,000 | 2 supported／3 insufficientEvidence |
| T03 | 3 supported／3 insufficientEvidence | 3 supported／3 insufficientEvidence | 3 supported／3 insufficientEvidence | 12,000／6,000 | 3 supported／3 insufficientEvidence |
| T04 | 4 supported／3 insufficientEvidence | 4 supported／3 insufficientEvidence | 4 supported／3 insufficientEvidence | 14,000／6,000 | 4 supported／3 insufficientEvidence |
| T05 | 5 supported／3 insufficientEvidence | 5 supported／3 insufficientEvidence | 5 supported／3 insufficientEvidence | 16,000／6,000 | 5 supported／3 insufficientEvidence |
| T06 | 3 insufficientEvidence／1 supported | 3 insufficientEvidence／1 supported | 3 insufficientEvidence／1 supported | 12,000／4,000 | 3 insufficientEvidence／1 supported |
| T07 | 3 insufficientEvidence／2 supported | 3 insufficientEvidence／2 supported | 3 insufficientEvidence／2 supported | 12,000／5,000 | 3 insufficientEvidence／2 supported |
| T08 | 3 insufficientEvidence／3 supported | 3 insufficientEvidence／3 supported | 3 insufficientEvidence／3 supported | 12,000／6,000 | 3 insufficientEvidence／3 supported |
| T09 | 3 insufficientEvidence／4 supported | 3 insufficientEvidence／4 supported | 3 insufficientEvidence／4 supported | 12,000／7,000 | 3 insufficientEvidence／4 supported |
| T10 | 3 insufficientEvidence／5 supported | 3 insufficientEvidence／5 supported | 3 insufficientEvidence／5 supported | 12,000／8,000 | 3 insufficientEvidence／5 supported |
| T11 | 4 supported／1 supported | 4 supported／1 supported | 4 supported／1 supported | 14,000／4,000 | 4 supported／1 supported |
| T12 | 1 supported／4 supported | 1 supported／4 supported | 1 supported／4 supported | 8,000／7,000 | 1 supported／4 supported |
| T13 | 5 supported／5 supported | 5 supported／5 supported | 5 supported／5 supported | 16,000／8,000 | 5 supported／5 supported |
| T14 | 1 supported／1 supported | 1 supported／1 supported | 1 supported／1 supported | 8,000／4,000 | 1 supported／1 supported |
| T15 | 3 insufficientEvidence／3 insufficientEvidence | 3 insufficientEvidence／3 insufficientEvidence | 3 insufficientEvidence／3 insufficientEvidence | 12,000／6,000 | 3 insufficientEvidence／3 insufficientEvidence |
| T16 | 4 supported／3 insufficientEvidence | 4 supported／3 insufficientEvidence | 4 supported／3 insufficientEvidence | 14,000／6,000 | 4 supported／3 insufficientEvidence |
| T17 | 3 insufficientEvidence／4 supported | 3 insufficientEvidence／4 supported | 3 insufficientEvidence／4 supported | 12,000／7,000 | 3 insufficientEvidence／4 supported |
| T18 | 3 indeterminate／3 insufficientEvidence | 3 indeterminate／3 insufficientEvidence | 3 indeterminate／3 insufficientEvidence | 12,000／6,000 | 3 indeterminate／3 insufficientEvidence |
| T19 | 3 insufficientEvidence／3 indeterminate | 3 insufficientEvidence／3 indeterminate | 3 insufficientEvidence／3 indeterminate | 12,000／6,000 | 3 insufficientEvidence／3 indeterminate |
| T20 | 3 insufficientEvidence／3 insufficientEvidence | 3 insufficientEvidence／3 insufficientEvidence | 3 insufficientEvidence／3 insufficientEvidence | 12,000／6,000 | 3 insufficientEvidence／3 insufficientEvidence |
| T21 | 3 insufficientEvidence／3 insufficientEvidence | 3 insufficientEvidence／3 insufficientEvidence | 3 insufficientEvidence／3 insufficientEvidence | 12,000／6,000 | 3 insufficientEvidence／3 insufficientEvidence |
| T22 | 3 insufficientEvidence／3 insufficientEvidence | 3 insufficientEvidence／3 insufficientEvidence | 3 insufficientEvidence／3 insufficientEvidence | 12,000／6,000 | 3 insufficientEvidence／3 insufficientEvidence |
| T23 | 3 insufficientEvidence／3 insufficientEvidence | 3 insufficientEvidence／3 insufficientEvidence | 3 insufficientEvidence／3 insufficientEvidence | 12,000／6,000 | 3 insufficientEvidence／3 insufficientEvidence |
| T24 | 3 insufficientEvidence／3 insufficientEvidence | 3 insufficientEvidence／3 insufficientEvidence | 3 insufficientEvidence／3 insufficientEvidence | 12,000／6,000 | 3 insufficientEvidence／3 insufficientEvidence |
| T25 | 3 insufficientEvidence／3 insufficientEvidence | 3 insufficientEvidence／3 insufficientEvidence | 3 insufficientEvidence／3 insufficientEvidence | 12,000／6,000 | 3 insufficientEvidence／3 insufficientEvidence |
| T26 | 3 insufficientEvidence／3 insufficientEvidence | 3 insufficientEvidence／3 insufficientEvidence | 3 insufficientEvidence／3 insufficientEvidence | 12,000／6,000 | 3 insufficientEvidence／3 insufficientEvidence |
| T27 | 3 insufficientEvidence／3 insufficientEvidence | 3 insufficientEvidence／3 insufficientEvidence | 3 insufficientEvidence／3 insufficientEvidence | 12,000／6,000 | 3 insufficientEvidence／3 insufficientEvidence |
| T28 | 4 supported／3 insufficientEvidence | 4 supported／3 insufficientEvidence | 4 supported／3 insufficientEvidence | 14,000／6,000 | 4 supported／3 insufficientEvidence |
| T29 | 2 supported／5 supported | 2 supported／5 supported | 2 supported／5 supported | 10,000／8,000 | 2 supported／5 supported |
| T30 | 5 supported／1 supported | 5 supported／1 supported | 5 supported／1 supported | 16,000／4,000 | 5 supported／1 supported |


## 2026-12-12 確定追記

[正式採用・適用時期と対象範囲](ADOPTION.md)を参照。この文書の従来部分は、当時の計画・承認・評価結果として保持する。
