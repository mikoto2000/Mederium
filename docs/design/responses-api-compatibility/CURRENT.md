# API-0 Responses APIの現行調査

基点 `cf81bdc999b550529883b76c6803a1be6b9af6f0`、2026-12-13 JST。発生元は [PR #138のE3事前調査](https://github.com/mikoto2000/Mederium/blob/a043be7f32be2beea856a44a95fee315b9870816/verification/memory-comparison-phase3e3b/MODEL_COMPARISON_RESULTS.md)。E3は生成0。ここでは新しい製品設定やルートを用意せず、固定応答とソースで調べた。

## 推論強度の経路

| 層 | 現行の型・処理と根拠 |
| --- | --- |
| UI・IPC | `ResourceConnections.tsx` のモデル能力フォームは `responsesNone` とResponsesの組合せだけで非推論を選択できる。型は `resourceApplication.ts` の `ReasoningMode/PurposeReasoning/TokenModelSetting`、Tauri経由は `resourceTauri.ts::saveTokenModel` と `application.rs` のモデル設定コマンド。 [フォーム](../../../ui/src/ResourceConnections.tsx#L668) · [型](../../../ui/src/resourceApplication.ts#L201) · [adapter](../../../ui/src/platform/resourceTauri.ts#L248) · [Tauri](../../../crates/mederium-desktop/src/application.rs#L171) |
| 設定・永続化 | `ProfileDto` のモデルID、文脈・最大出力、接続を設定の正本とし、`TokenModelSetting` がAPI形式、入力計数・出力保証、出典、用途設定を結ぶ。 `PurposeReasoning::validate` はResponsesで確認済みの `none` のみ許可、保存は停止側の排他と版照合を経て `resource_token_model_versions` にJSONを追記。古い行の `reasoning` がなければ全用途既定。 `load_in` は現在のプロファイルと接続・契約の版を照合する。 [catalog](../../../crates/mederium-desktop/src/catalog.rs#L85) · [設定操作](../../../crates/mederium-desktop/src/resource_driver/operations/settings.rs#L207) · [検証・保存](../../../crates/mederium-desktop/src/resource_model.rs#L147) · [SQL](../../../crates/mederium-desktop/schema/resources_0017.sql) |
| 用途 | 発話判断・会話／行動生成・記憶整理は個別。接続確認・持続力・記憶特性は既定。既定はフィールド省略。現在の `NonReasoning` は `reasoning.effort=none`。Chat Completionsは既定のみ。 [用途選択](../../../crates/mederium-desktop/src/resource_model.rs#L29) · [現行操作](../PURPOSE_REASONING.md) |
| 送信 | `bind_payload` が凍結されたモデル契約から用途設定を適用し、`ResponsesPayload::encode_generation` が非推論時だけ `reasoning` を生成。計数ペイロードと生成ペイロードを分離し、前者は同じモデル・入力・truncation。Chat Completionsへの変換は明示非推論を拒否。発話判断の限定補正は元のモードを引き継ぐ。 `resource_gateway` は非推論を要求して正の推論数を報告された場合に結果を拒否し、使用量の扱いは別に保つ。 [bind](../../../crates/mederium-desktop/src/resource_binding.rs#L128) · [payload](../../../crates/mederium-desktop/src/responses_payload.rs#L102) · [gateway](../../../crates/mederium-desktop/src/resource_gateway.rs#L882) |
| 承認・再開 | 実行には接続・プロファイル・契約・経路等の版と生成ペイロードSHA-256を結び付ける。送信前に再照合し、承認・送信意図・一回のdispatchを整合させる。記憶ジョブで同条件の復旧／現在の設定での明示再計画を別に扱い、新規送信が必要な復旧には既存の新ID・承認を使う。期限や版を変えて既送信要求を書き換える経路はない。 [承認事実](../../../crates/mederium-desktop/src/resource_binding.rs#L519) · [記憶復旧](../../../crates/mederium-desktop/src/memory/resource_recovery.rs) · [送信・精算](../../adr/0021-postpaid-world-token-cap.md) |
| ZIP・DEV | 通常入口の可搬ZIP入出力は未実装の設計領域。通常のCSVは利用量出力。隔離DEVのHTTPS設定にも同じ用途型と能力の版がある。SQLite checkpointの仕様とZIPの論理形式を区別する。将来の定義・完全ZIPでも資格情報や既存送信許可を再利用する根拠にならない。 [ZIP設計](../EXPORT_FORMAT.md) · [通常コマンド](../../../crates/mederium-desktop/src/application.rs#L1007) · [DEV設定](../../../crates/mederium-desktop/src/experiment/https.rs#L42) |

`Default` は特定の強度を推定しない。対応はAPI形式だけでは分からない。Astraで `low` が公式に有効でも、mainのDTO、設定画面、payloadのすべてがその指定を表現できない。モデル照会や接続確認の成功だけでは、ある強度が受理される証拠にならない。

## 利用量・精算の経路

1. `transport::TransportResponse` がAPI形式に応じて結果と使用量を処理する。公式・互換Responsesは `resource_response::Usage/InputDetails/OutputDetails`、Chatは `ChatUsage` が `prompt_tokens/completion_tokens` を共通の語彙へ変換する。結果検証、HTTPエラー、資格情報エコー除去と、確かな数値の記録は分離されている。旧 `response_contract` の料金メタデータ処理と、通常製品の `resource_response` は別契約。 [transport](../../../crates/mederium-desktop/src/transport.rs#L144) · [利用量DTO](../../../crates/mederium-desktop/src/resource_response.rs)
2. `ReportedUsage::new` が負数、子カウンターが親を超えるケース、総量矛盾、加算オーバーフローを拒否する。 `NormalizedUsage::resolve` で報告値、対応計数器、既存推定の順に選ぶ。内訳は加算しない。 `restrict_coverage` は報告を温存しながら未確認の側を `Unknown` に戻す。分子の数値が読めても、そのカウンターの意味全体を既知としては扱わないための境界。 [共通型](../../../crates/mederium-domain/src/resources/usage.rs#L20)
3. `InputDetails::covered` は書込カウンターなし、または既知のゼロ形状だけを被覆する。書込の正値があると、入力1,800・出力150・総量1,950の偽応答でも、厳格経路では元の入力1,800を記録し、精算用入力・合計はUnknown。矛盾や未検証の構成を小さい値で見積もって精算しない挙動は維持すべき。 [被覆判定](../../../crates/mederium-desktop/src/resource_response.rs#L19)
4. 通常の事後計上は `reserved.postpaid` から別経路に入る。成功本文がある場合、`estimate_missing_usage` は `with_reported_total` を先に適用する。上例では明示総量があるため合計1,950で入力側の被覆はUnknownのまま。総量を省略した変種では、続く `resolve(Report::Valid(...), …)` で両方の元カウンターが再利用され得る。失敗結果ではこの成功本文用の分岐を通らない。したがってE3での指摘は厳格な精算経路で再現し、通常運転が常に合計Unknownになるという意味ではない。今回の新しい書込対応では成功本文による既存フォールバックが矛盾や未知形式を覆い隠さないことも検証対象にする。 [事後計上分岐](../../../crates/mederium-desktop/src/resource_gateway.rs#L882) · [成功本文の経路](../../../crates/mederium-desktop/src/transport.rs#L224) · [推定と再解決](../../../crates/mederium-desktop/src/resource_response.rs#L142)
5. `NativeOutcome::encode` は正規化した入出力・根拠と許可済みの報告値をJSONで保存し、Known／Unknown／Invalidと精算量を記録。報告・集計・CSVは同じ台帳から取得し、nullをゼロとして足さない。世界・元気など必要口座の適用は実行ID・利用版単位。同じ実行の根拠付き訂正は旧精算を置き換えて消すのではなく、送信時の期間・計上対象へ差分を適用する。通信断は送信意図と未送信の立証を分け、証跡不十分時の既存抑止とUnknownを維持。 [記録](../../../crates/mederium-desktop/src/resource_ledger/outcomes.rs#L55) · [訂正](../../../crates/mederium-desktop/src/resource_ledger/usage_review.rs) · [集計](../../../crates/mederium-desktop/src/resource_ledger/usage_report.rs) · [通信失敗](../../../crates/mederium-desktop/src/resource_ledger/transport_failure.rs) |

通常版はADR0021の事後計上で、世界予算へ推定最大値を事前確保する方式とは区別する。送信直前の世界・期間・累積量判定、一回の送信事実、終了後の全量計上を保つ。隔離の厳格経路や有限な復旧で現行の予約・範囲上限が条件なら適用し続ける。今回の変更は使用量の解釈に限定する。

## 公式資料で確かめた範囲

すべて2026-12-13 JSTに確認。Astraの明示強度は `low / medium / high / xhigh / max`。一般に候補となる `none / minimal` を全モデルで受理する保証はない。Responsesは `reasoning.effort`、OpenAI Chat Completionsは `reasoning_effort` と契約上の位置が異なる。Models取得の公開オブジェクトに強度の一覧はない。 [モデル一覧](https://developers.openai.com/api/docs/models) · [Astra](https://developers.openai.com/api/docs/models/gpt-6.3-astra) · [推論ガイド](https://developers.openai.com/api/docs/guides/reasoning) · [モデル取得](https://developers.openai.com/api/reference/resources/models/methods/retrieve) · [Chat API](https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create)

OpenAI Responsesの `usage` 自体は省略またはnullになり得る。利用量オブジェクトには入力・出力・総量と内訳が定義され、公式例の総量は入力＋出力。書込やTTL内訳は対応するモデルとレスポンスで報告され、欠落からゼロを断定しない。公式によればキャッシュ済み入力は読込、書込は別の入力内訳で、読込と書込は重ならない。書込TTLが報告された形式では30分・12時間の合計が書込数となる。推論は出力の内数で可視本文の計数だけでは出力全体を証明できない。 [Responses作成](https://developers.openai.com/api/reference/resources/responses/methods/create) · [応答取得と利用量型](https://developers.openai.com/api/reference/resources/responses/methods/retrieve) · [Prompt caching](https://developers.openai.com/api/docs/guides/prompt-caching) · [トークン計数](https://developers.openai.com/api/docs/guides/token-counting)

互換Responses／Chatの書込計数や省略の意味は個々の事業者・配備の契約による。OpenRouterのChat例もread/writeを報告するが、OpenAIのTTL形式をそのまま仮定できない。対応済みの既存ルートは維持し、新しい公式Responsesの書込解釈は形式・ルートを限定して適用する。現地の配備やモデル能力を実通信で確認したものではない。 [OpenRouterの使用量例](https://openrouter.ai/blog/tutorials/prompt-caching-sticky-routing/)

## オフライン確認

mainの応答・トークン正規化の既存Rustテスト16件、ペイロードの既存テスト3件、固定応答の再現2件を実行した。再現は、正値と整合したTTL内訳を持つ応答の厳格パーサーと、事後計上用の総量採用・報告値再解決に使用される公開の共通型を確認した。世界DBへの実精算や実APIの呼び出しは行っていない。 [ローカル再現](PLAN.md#api-0の再現)
