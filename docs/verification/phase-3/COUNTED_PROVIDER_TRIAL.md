# OpenAI入力計数経路の限定確認

状態: 2026-11-29のチャットで承認済み、まだ実行していない。通常製品のCOUNTED_PROVIDER_READYはfalseのまま。GUI確認・レビュー・ローカルCI後に[専用binary](../../../verification/product-counted/README.md)で一度だけ確認する。結果が揃う前にPhase 3全体を完了/マージしない（ALPHA_TASK 8.8）。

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
