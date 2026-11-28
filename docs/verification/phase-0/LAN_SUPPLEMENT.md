# Phase 0補完: 許可済み無課金LAN試験

2026-11-28の会話で利用者が明示許可。製品のG1/G3解放とは別の隔離probeである。コードは`verification/phase-0/supplemental/`、Python標準ライブラリのみ。製品はこのコードをimport/起動しない。

| 条件 | 許可範囲 |
|---|---|
| Endpoint | `http://gx10-707e.local:8888/v1` |
| Model | `DeepSeek-V4.1-Flash-1017` |
| 認証/課金 | 認証なし、外部有料サービスへの転送なし、無課金の自己管理LLM（利用者確認） |
| 入力 | 架空のサンプルだけ。人格・記憶・会話のHTTP送信を許可 |
| 上限 | 推論合計10回、直列、自動retryなし、各`max_tokens:1024` |
| 期限 | 試験開始から30分または10回到達の早い方 |
| 停止 | 上限/期限/HTTPエラー/通信不明/不正出力/モデル不一致。再送なし |

準備するシナリオはモデル一覧GET（非推論）、意思判断JSON・日本語発話・主観要約の3推論だけ。上限10回を使い切ることは目標にしない。実LANのIP全候補をprivate/ULAに分類し、単一IPへの実接続とpeer一致、Host維持、proxy/redirect/retry不使用、durable送信意図を確認する。既存serverの設定変更・キー探索はしない。

campaign journalはexclusive-createして同campaignの再実行を拒否し、送信前にflush/fsyncする。送信後不明でも意図数は残り、再起動時にcounterや期限を初期化しない。詳細journalは`evidence-local/`（Git除外）。集約結果は実施後に追記する。タイムアウト/切断/長文/品質の全網羅、製品互換性の証明ではない。

## 実測結果

判定: 上記3推論の契約はPASS、製品互換性と長時間品質は未検証。推論3回、metadata GET 1回、自動retry 0回、有料API 0回、キー使用0。30分/10回の上限内で終了し、残り7回は使用していない。通常回帰の`test_lan_probe.py`はネットワークを使用しない（3テストPASS）。

| 用途 | 応答秒 | input tokens | completion tokens | reasoning tokens（completion内） | 結果 |
|---|---|---|---|---|---|
| Decision | 9.969 | 100 | 210 | 183 | 必須3key/bool/int0..100/reasonのJSON、finish=stop |
| Utterance | 5.266 | 95 | 130 | 113 | 日本語の短い一発話、finish=stop |
| Summary | 5.453 | 100 | 169 | 136 | 本人の経験の一人称要約、finish=stop |

計input295/completion509/total804。reasoning432はcompletionの内数として報告され、別加算しない。各応答でサーバー報告model IDは指定IDと一致した。mDNS名のOS名前解決、全候補のLAN分類、IP literal pin接続とpeer一致に成功。proxy/redirect/retryは使用していない。

サンプル出力:

- Decision: `{"wantsToSpeak":true,"speakingDesire":65,"reason":"庭の花が気になるから"}`
- Utterance: 「うん……今年も、ちゃんと咲いてくれたんだね。」
- Summary: 「アリスが庭の花を見つけた。私はその花の色を尋ねた。シオンが青い花だと教えてくれた。」

発話には「今年」が現れた。今回の最小probeは製品system promptを使っていないため、世界内時計/日付なしという製品規則の達成証拠にはしない。製品の全用途prompt契約と人間の体験評価で別途確認する。reasoning本文は取得結果から保存/表示せず、usageの件数だけ記録した。

未検証: 長い文脈、実token見積り、timeout発生/接続中断、180秒超の応答、HTTPS、認証付き経路、並列・長時間・会話の面白さ。今回の成功だけでG3や製品のEndpointTestedを解放しない。campaignは終了し、journalの再利用/削除による再実行はしない。
