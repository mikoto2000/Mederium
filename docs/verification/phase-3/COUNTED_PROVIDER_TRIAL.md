# OpenAI入力計数経路の限定確認

状態: 2026-11-29に限定試験を実施し、**精算未確認のため未合格**。通常製品のCOUNTED_PROVIDER_READYはfalseのまま。結果が揃う前にPhase 3全体を完了/マージしない（ALPHA_TASK 8.8）。

## 実測結果

[数値証跡](COUNTED_PROVIDER_RESULT.json)はclean HEAD `d56650ea6b98477dd25153d756c03ea200408b8c`、ローカルCI全25項目合格後の専用binaryによるもの。最初の試験は接続設定revisionが変更され、送信前に停止（通信0、キー削除確認）。明示承認された新ID・新予約で、元の期限・総上限を増やさず再開した。

再開試験は計数1＋生成1の合計2通信。計数70に対し生成usageは入力70・出力12・cached入力0・reasoning出力0、生成結果Valid。計数の0料金と両通信の回数は精算済み。一方、生成応答の`unsupportedBilling=true`で金額4口座はUnknownを保持し、同じ予約0.0006285 USDが各口座に残る。これは同一通信への4制約で、4倍の料金ではない。実料金を確定した証跡はない。試験用キーは削除確認、追加送信・自動retryなし。

旧証跡は対応外課金の詳細分類を持たず、未知usage項目かservice tierかを断定できない。原応答・ヘッダー・キーを後から復元/保存せず、不明会計を推測で精算しない。後続修正では固定4分類（未知usage、service tier、対応外output、不正envelope）のbooleanのみを保存し、提供元の任意field名/値は記録しない。Responsesの明示`service_tier:null`を欠落と区別し、標準料金確認として扱わない。料金の許容範囲を広げる変更ではない。

関連: R05/R13、AC33、G3。旧試験の承認2通信枠は使用済みであり、追加実API試験には新しい承認と有限予算が必要。

### 追加診断試験（18:05 JST）

新たに明示承認された追加2通信・0.002 USD・30分の範囲を、clean HEAD `d6a35d20a1141661a67f8a284c668fdfcfffc4e4`・ローカルCI全25項目合格後に実行した。入力計数70と生成usage入力70・出力10・cached入力0・reasoning出力0・結果Validを確認した。固定診断分類は`unknownUsage=true`、`serviceTier/output/malformed=false`。金額精算は今回もUnknown、同一生成の予約0.0006285 USDを4制約に保持した。実料金は未確定。計数料金0/両通信の回数は精算済み。専用OSキー削除確認、retryなし。これまでの合計通信は4回で、今回の追加承認枠も使用済み。

原応答は保存しておらず未知項目の具体名/値は確定できない。[公式Responses API例](https://developers.openai.com/api/reference/resources/responses/methods/create)と[公式SDK型](https://github.com/openai/openai-python/blob/main/src/openai/types/responses/response_usage.py)を2026-11-29に照合し、`input_tokens_details.cache_write_tokens: 0`でも従来parserがUnknownへ分岐する問題をローカルfixtureで再現した。これは今回の実応答にそのfieldが存在した証明ではない。

後続修正はResponsesに限定し、文書化されたcache writeが厳密な整数0の場合だけ従来のtext料金で精算可能とする。任意の未知fieldを無視せず、正数/負数/小数/null・不一致の保持期間別内訳・重複field・未知の内訳は引き続き停止する。任意提供元のcache write料金や非ゼロのcache writeには対応しない。Chat Completionsの既存制約も維持する。旧試験のUnknownを後から精算/変更しない。追加実APIは未実行。

| 項目 | 固定条件 |
|---|---|
| 宛先 | https://api.openai.com/v1。計数はresponses/input_tokens、生成はresponsesのみ |
| モデル | gpt-5.4-mini-2026-03-17 |
| 本文 | 製品の固定ConnectionTest sampleとsystem promptのみ。人格・本人経験・利用者の会話は送らない |
| 回数 | 計数1＋生成1、最大2 HTTP。直列・retryなし |
| 上界 | 計数済み入力1024以下、max_output_tokens=128、truncation disabled、store false、stream false、Standard tier、toolsなし |
| 金額 | 合計最大0.002 USD。アプリ/世界の日月4口座で同じ上限を強制 |
| 価格 | 入力0.75 / cached入力0.075 / 出力4.5 USD per million。地域割増なしの標準料金構成を前提 |
| 期限 | 開始から最大30分、キー入力待ちも含む。電源・経路変更やwindow終了で中断 |
| キー | 新しい試験用connectionへ利用者が手動入力しOS保管。チャット/manifest/CLI/ログ/DB/画像へ入れない。終了時に専用slotを削除 |

[公式モデル資料](https://developers.openai.com/api/docs/models/gpt-5.4-mini)の固定snapshot/料金と[公式計数資料](https://developers.openai.com/api/docs/guides/token-counting)・[計数の無課金説明](https://help.openai.com/en/articles/4936856-understanding-and-counting-tokens)を確認した。最大予約は1024×0.75/1M＋128×4.5/1M＝0.001344 USDで、cache割引を先取りしない。異なる料金・tier・課金成分にはこの根拠を流用しない。

## 合格判定

同じmodel/inputをnativeの単一claimで計数・生成し、numeric receiptとusage/費用が各口座へ精算されること。上界超過・不明成分・切断・失効・変更は成功としない。元の本文や会計事実を失わず、結果不足で再送しない。専用キーの削除も確認する。

ローカルTLSで回数/token/金額3方式と、計数枠の最後の1回を使った生成を確認済み。今回の実APIでは実際の提供元のpayload/usage/課金契約との統合を補完する。数回の一致自体を一般的なtoken保証にせず、公式契約と同じ不変本文のbindingを根拠とする。全OpenAIモデル/OpenRouter/互換モデルの能力保証ではない。
