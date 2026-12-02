# C5後続Alpha体験評価計画（未承認・実行なし）

本依頼の成果物は計画まで。実LLM/有料API、接続確認、token count、model listを実行する許可は取得しておらず、実行数は0。Fake長時間試験は正しさ/障害耐性の証拠で、人格・自然な生活リズム・実際の消費量の評価ではない。

## 評価単位と停止上限

Calm / Moderate / Livelyをそれぞれ独立した新規世界で比較する。同じWORLD/PLACE、短い不変SOULの3人格（持続力の弱い候補/標準/強い候補）を使い、社交性/発話欲求とは別に観察する。持続力levelは事前に強制せずSOUL評価を確認する。各試行は3住人・10正常ターン・開始から30分以内。3試行を一括の無期限許可にしない。

| 境界 | 各試行の上限 | 3試行の合計上限（別々の承認が必要） |
|---|---|---|
| 正常ターン | 10 | 30 |
| 通常判断/発話の生成 | 30+10=40 | 120 |
| 持続力/明示接続確認/summary | 3+1+20=24 | 72 |
| 全scopeの生成 | 64 | 192 |
| count/model-list等metadata | 128 | 384 |
| 1生成の出力 | 512 tokens | 同左 |
| 外部計画の全scope token境界 | 294912 | 884736 |
| World token cap | 300000（Manual） | 各世界独立 |
| 料金許可の提案額 | USD 0.25 | USD 0.75 |

計算用input上界4096、output512で64×(4096+512)=294912。実際のprofile contextを4096に制限する場合はinput+output<=4096をNativeがさらに要求するため、外部計画は保守的に過大計上する。World capはConnectionTestを含まないので、外部の有限実行管理は全scopeを数える。metadataは生成と別カウンタにし、無料と仮定しない。summary上限に達したら必要な圧縮を迂回せず停止する。

実行前に承認対象endpoint/固定model/能力確認/入力count方式/出力全量usage/料金根拠/実効設定revisionを固定し、最新のモデル提供状況を確認する。現在のplan validatorは構文/有限境界を検査するだけで、金融的な上限保証や実行権限を与えない。実行管理またはproviderの確認済みhard limitで料金予算を守れることを別途確認し、手動停止だけで厳密な料金上限を保証すると表現しない。

## モデルと公開料金の根拠

公開資料を2026-12-02に再確認した候補は`gpt-4.1-mini-2025-04-14` / OpenAI Responses / `https://api.openai.com/v1`。固定snapshotはDeprecatedで終了予定は2027-01-14。利用可能性の実API確認はしていない。提案する短期評価窓は2026-12-09までで、過ぎたら候補・料金・契約を再調査する。別の未固定aliasへ自動fallbackしない。[モデル](https://developers.openai.com/api/docs/models/gpt-4.1-mini)、[終了予定](https://developers.openai.com/api/docs/deprecations)。

Standardの公開単価はinput USD 0.40/百万tokens、output USD 1.60/百万tokens。cached割引は見込まない。64×(4096×0.40+512×1.60)/1000000 = **USD 0.1572864/試行**。これは上のtoken仮定による生成分の計画推定であり、税・未知のmetadata課金・プロバイダー側差異は含まない。円換算なし。製品の金銭上限を復活させず、世界token capが料金上限を保証しない点を維持する。[公式料金](https://developers.openai.com/api/docs/pricing.md)。

入力count APIの存在/形式は公式referenceで確認したが、metadata料金が無料という根拠にはしない。料金未確認なら実行用計画は未成立として停止し、許可を先に消費しない。[input token count](https://developers.openai.com/api/reference/resources/responses/subresources/input_tokens/methods/count)。

## 実行許可に必要な確定欄

操作者、実行日時（開始/期限の実epoch ms、最大30分）、試行の活気、承認済み接続/モデル/能力revision、上記有限上限、metadataを含む料金確認、秘密を含めない出力先を確定する。`verification/product-counted/main.rs`のschemaVersion2 / planOnly=true形式で、personalities=3、turns=10、maxMetadataRequests=128、maxGenerations=64、maxOutputTokens=512、maxWorldTokens="300000"、maxMoneyNanoUsd="250000000"、stopOnUnknown=true、automaticRetry=falseを使う。開始/期限を埋めた個別ファイルは、既存の`mederium-counted-proof --validate-plan ABSOLUTE_FILE`で構文だけを検査できる。validator自体はキー読取り/通信/生成をしない。

今回この欄を実行承認済みとして埋めない。後続の明示許可と有限予算が揃ってから実行する。キーはOSキーストアだけに置き、計画ファイル・ログ・SQLite・CSVへ含めない。

## 観察手順と採点

まず新規世界を設定して不変WORLD/SOULを確認し、持続力評価結果と安全な理由をDEVで確認する。開始後は通常の観察画面で自然な沈黙も観察する。ユーザーcareは1回だけ任意の観察点で実施し、その有無を同条件で記録する。休息/maintenanceや会話をテスト都合で強制しない。内部数値は通常UIへ出さず、終了後のDEV診断/通常usage/プロファイルを照合する。

各試行の評価は「観測あり（良い/要改善）・未観測・判定不能」を明確に分け、実例のturn IDを添える。

- 活気3段階で、静けさ・会話頻度・復帰の違いが観察できるか。
- SOULに沿う持続力の個体差があり、社交性の高低との混同がないか。
- 休息/お手入れ/復帰が人格と現在の行動に沿い、全員が同じ行動へ偏らないか。
- 疲労の話ばかり、話題固定化、反復（IMP-030）を増やしていないか。沈黙入力除外は保留のまま。
- 現在の行動から自発的な話題が生まれ、静かな時間にもながら観察の心地よさがあるか。
- ユーザーcareを義務/日課と感じないか。数値攻略や管理作業を要求しないか。
- World/E/usage/Memoryの独立性と、実測tokens/用途別生成/metadata/圧縮の件数に説明不能な差がないか。
- 診断有無で追加生成がないか。秘密・内面が通常UI/CSV/profileに漏れないか。

10ターン内に疲労や休息が起きなければ「未観測」であり合格ではない。長時間品質を断定せず、初回の実測に基づく別の有限計画・再承認を提案する。暫定容量/回復率をFake成功だけで最適としない。

## 即時停止と復旧

Unknown、予約超過、接続quarantine、stale能力/route、秘密echo、安全境界違反、turn/generation/count/token/output/時間/料金の各上限、操作者停止で終了する。Unknownを0へ置換しない。同じexecution IDの自動再送は禁止。元Memoryと既存費用を保持し、明示新ID/新予約による復旧は別の有限承認対象。試行の失敗を都合よく正常turnへ数えず、失敗/中断/準備待ちを別に報告する。

終了レポートは固定モデル/有効revision/活気、正常spoken/silent・失敗/中断・生成/metadata/summary・Unknown・token根拠・上限到達・care・休眠/再開・人による評価を分ける。ログは有限のローカル保存だけとし、外部送信しない。
