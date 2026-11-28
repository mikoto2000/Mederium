# V02 LLM互換性

判定: **PARTIAL**（下記の実測範囲のみ PASS）。日付: 2026-11-28。

- 関連要求・受け入れ・試験: R08 / AC08,16,17,31 / C16,17,34。既存 ID の番号は維持する。
- 対象コミット: main `0695525e68994c24974b529654234051accf4a9f`。追加5件の設計commit `14ba6e7` 後にprobeを開始。検証コードの確定版は本PRのtree。
- 目的: LLM互換性に関する成立性・制約を確認し、製品を実装せず後続gateを具体化する。
- 環境・版・共通コマンド: [README](README.md)、[RUN_RESULTS](RUN_RESULTS.md)。Windows 11 build26300 / AMD64、他OS実機なし。
- 方法・証拠となるテスト: native の pinned_loopback_json_and_redirect_denied、model-profiles.json。ソースは [probe索引](../../../verification/phase-0/README.md) から参照。

## 期待結果と実測

期待: 必要な不変条件を満たし、欠落根拠があれば安全停止し元データ・予約・秘密を保全する。

loopback mock への model 指定・認証なし Chat Completions 形状・日本語 JSON 本文・usage parse は PASS。HTTP timeout/cancel は PASS。実モデルへの推論0回、有料 API 0回。

## 未検証・残余リスク

認証あり接続・schema/JSON mode・通常出力検証・reasoning課金・HTTP429/5xx・usage欠落・価格遅延・日本語の意思判断/発話/要約品質は NOT-TESTED。任意Base URLの製品対応・全provider互換を保証しない。

## 設計反映と判断根拠

MockContractTested と DocVerified を同梱候補に明示。料金0/不明を別値とし、情報欠落モデルは手動補完または開始不可。詳細はSUMMARYのprovider表。

公式資料・正本: [OpenAI model](https://developers.openai.com/api/docs/models/gpt-4.1-mini)、[OpenRouter](https://openrouter.ai/docs/api_reference/overview)、[Ollama](https://docs.ollama.com/api/openai-compatibility)、[vLLM](https://docs.vllm.ai/en/latest/serving/online_serving/)、[llama.cpp](https://github.com/ggml-org/llama.cpp/tree/master/tools/server)。公式仕様による確認は実接続/実機成功を意味しない。

## Phase 1 と後続工程への影響

P1 は fake のみ可。provider ごとの製品利用は P3 契約検証・見積り・会計ゲート後。有料実測は別許可が必要。

入力条件はテスト内の架空本文/ダミー/一時DBのみ。完全な製品機能や実サービス互換性の合格とはしない。

