# モデルと用途別設定

**設計確定（2026-12-12）。** [採用条件と実装契約](BASELINE_DECISIONS.md)が現行の判断。以下はレビュー済み fc37f08 時点の計画・根拠で、実利用の許可は Phase 3b で別に取得する。

D04〜D06の採用IDは gpt-5.4-mini-2026-03-17 と707eの DeepSeek-V4.1-Flash-1017。互換先は記憶整理だけに reasoning.effort=none を付与する。代替へ移る場合はモデル・費用・送信先・定義を再承認する。

2026-12-12 10:15 JST に公開資料を照合。日付付き ID を使い、試行中の alias 移動を避ける。下表の利用可能性は公開カタログ掲載範囲。契約 project の権限、地域、quota、請求条件、実際の配信は未照会。

|OpenAI / Standard テキスト|窓 / 最大総出力|USD/100万、入力 / cached / 出力|判断|
|---|---:|---:|---|
|gpt-5.4-mini-2026-03-17|400,000 / 128,000|0.75 / 0.075 / 4.50|推奨。多数の短い JSON 判断と日本語発話を繰り返すため、高頻度向けの速度・価格と固定版を優先|
|gpt-5.4-2026-03-05|1,050,000 / 128,000|2.50 / 0.25 / 15.00|複雑な要約・人格の識別を優先する代案。同じ短文脈の利用量なら約3.33倍。272k入力超は入力2倍・出力1.5倍が全体に適用|

双方 Responses、Structured Outputs、reasoning 対応。指定可能な effort は none（既定）、low、medium、high、xhigh。提供者は mini を高速・多数処理向けとしている。日本語の演じ分け、世界の長期連続性、要約の忠実度、実際の秒数の製品固有測定はない。過去の記憶を毎回アプリが組み立てるため、モデルの窓が大きくても原記憶の消失は補えない。語り口・関係と JSON 契約の失敗をそれぞれ評価する。[mini](https://developers.openai.com/api/docs/models/gpt-5.4-mini)・[5.4](https://developers.openai.com/api/docs/models/gpt-5.4)

製品は system/user の固定入力、Responses 非 stream、store=false、truncation=disabled、max_output_tokens、製品側の JSON/本文検証を使う。プロバイダーの構造化機能対応は当該プロンプトの妥当応答を保証しない。長時間の日本語品質は同じ rubric で採点し、レスポンスの固定JSON不成立は別に件数を記録する。公式経路の計数は `/v1/responses/input_tokens` に同じ論理入力を送る。生成の usage.input_tokens、output_tokens、total_tokens、内訳 cached_tokens / reasoning_tokens を区別する。出力上限と請求出力に隠れた推論を含み、二重加算しない。部分報告・incomplete 時は成果採用と精算を分ける。標準・通常地域・専用 project・テキストのみを提案し、tools、Batch/Flex/priority、地域加算（両候補10%）、割引は前提にしない。組織既定 tier、保持例外、計数料金と全加算は料金証拠で再確認する。[Responses](https://developers.openai.com/api/reference/python/resources/responses/methods/create)・[計数](https://developers.openai.com/api/docs/guides/token-counting)・[料金](https://developers.openai.com/api/docs/pricing)

|ローカル候補|証拠と制限|採用条件|
|---|---|---|
|707e / DeepSeek-V4.1-Flash-1017|2026-12-11 保存済み inventory は TensorFold EXL3/CUDA、port 8888、context と max_model_len 1,048,576。比較試験は Responses/SSE、要求 max output 50,000、500秒。サーバーの強制総出力上限は未確定|第一候補。日本語の判断・発話・要約の過去例と整理 A/B がある。HTTPS、非 stream usage、実効出力・待ち時間・資源証拠が必要|
|別 DGX Spark の同一固定モデル|同一重み・量子化・テンプレート・運用版の配備、ホスト名・窓・認証・負荷は未確認|同品質条件のホスト代替。707eが利用中なら管理者台帳を先に確認|
|Qwen3-32B|公開カードに多言語、thinking/non-thinking、標準32,768・YaRN 131,072。実機配備、出力上限、Responses/usage、要約性能は未確認|モデル自体を変える代案。既設の承認可能な経路がある場合だけ選ぶ。テンプレートの思考抑制と Responses の effort は同一視しない|

707eの過去の短い日本語サンプルは判断9.97秒、発話5.27秒、要約5.45秒。長い整理素材の比較では推論あり24/30完了、非推論30/30、タイムアウト6件、他生成の混在2件。反復生成を含む事例、同入力での長さ・速度の差があり、無故障率や現サーバーの保証には使えない。[過去の LAN 記録](../verification/phase-0/LAN_SUPPLEMENT.md)・[比較集計](../design/memory-capacity/DESIGN_EVALUATION.md)・[Qwen モデルカード](https://huggingface.co/Qwen/Qwen3-32B)

|用途|OpenAI mini 案|707e 案|
|---|---|---|
|持続力評価|既定、開始時3名|切替で再評価しない。必要な別試行のみ既定|
|発言権のための判断|既定。最終抽選はドメイン処理|既定|
|会話・行動生成|既定|既定|
|記憶整理|既定|確認済み互換 Responses の当用途だけ effort=none を推奨|

通常製品には用途別の既定/非推論設定がある。固定版の experiment HTTPS 登録は adapter=OpenAIResponses、reasoning=Default、totalOutputConfirmed は公式 exact 計数と結合し、Python の厳格 DTO に用途設定がない。**707e へ記憶整理だけ none を要求する推奨条件は指定できない。** HTTP を TLS 化しても解消しない。全用途既定で行う場合は別条件として反復・タイムアウトと欠測を受け入れる明示判断が必要。ID偽装、プロキシでの本文改変、自動切替・再送を避ける。[通常製品の設計](../design/PURPOSE_REASONING.md)・[worker の登録](../../crates/mederium-desktop/src/experiment/https.rs)
