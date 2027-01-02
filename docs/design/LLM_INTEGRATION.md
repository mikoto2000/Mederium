# 基本設計: LLM接続

> 2026-12-01 C0後継契約: [元気・世界トークン予算](ENERGY_WORLD_TOKENS.md)。ADR0020/R29〜32/AC77〜94。能力/入出力/文脈/上界・revision/送信承認と秘密境界を維持し、pricing/billing必須条件は撤去。stamina-v1追加、decision-v4/utterance-v3、Unknownの0化禁止。 C0時点の製品は未切替であり、旧仕様の対象部分は履歴として区別する。

現行の通常製品は [世界トークン予算の事後計上](../adr/0021-postpaid-world-token-cap.md) と [BYOKの料金責務](../product/PROPOSAL.md#提供形態) に従う。以下の旧金銭保護・価格表は設計の履歴。用途別推論強度とキャッシュ書込の [Responses API互換性調査](responses-api-compatibility/CURRENT.md) と [基本設計案](responses-api-compatibility/DESIGN.md) はAPI-0〜API-2のレビュー対象。

## Phase 0 の反映

[V02/V10](../verification/phase-0/README.md): reqwest0.13.5のloopback Chat Completions形状/usage、resolve固定/no_proxy/redirect拒否/全体timeoutを実測。実provider・実LLM品質は全て未検証。有料API0回。[同梱候補](../../verification/phase-0/model-profiles.json)はMock/Docとnullを明示し全例製品利用無効。OpenAI例は出典付き能力/価格で、料金再確認・token上界・予算承認の代替ではない。

接続先/承認revisionごとにclientを構築し全解決IP検査とpinを固定、redirect/proxy自動利用なし。HTTPS/各timer/LAN例外はP3で実測するまで無効。600/1800/7200秒は候補維持、100ms試験を実LLM長時間負荷の検証と見なさない。

状態: 2026-11-28 外部レビュー修正版、接続未実施。関連R03/R05〜R09、H-01〜H-03/M-07。MVPはRust/reqwest/OS store、HTTP/認証型をdomainへ渡さない。Provider Adapterとtransport/credentialsをmodule分離、3Crateを維持。

## 共通契約

`plan→reserve→record_send_intent→invoke→record_result/usage→settle_accounts`。用途はDecision/Utterance/Summary/ConnectionTest。requestはexecution ID、本人入力、model/profile/price/prompt revision、出力限度。responseは検証結果、usage各成分と出典/確度、provider request ID、通信状態。raw応答/認証header/provider error本文はUI/domainへ返さない。

OpenAI/OpenRouter/任意の明示登録OpenAI互換を対象候補にする。Chat Completionsを共通候補とし、Responses専用機能はadapter合否まで未対応。[OpenRouter公式](https://openrouter.ai/docs/api_reference/overview)を参照（2026-11-28）、名称上の互換だけでモデル能力を保証しない。JSON Schema APIは必須ではなく、plain JSONも同じRust schemaで厳格検証する。

## 課金特性と必要能力（H-03）

| 能力 | 金銭方式 | token方式 | 回数方式 |
|---|---|---|---|
| 料金 | Protectedのみ必須 | Protectedのみ安全費用に必須 | 上限なしRequestsでは不明を許容 |
| token利用量 | 課金方式で必要 | 実測または安全な上界推定 | 活動計数には不要。課金見積り用は別 |
| 回数 | 全送信を追跡 | 全送信を追跡 | 1送信=1回が必須 |
| 文脈/最大出力 | API取得または手動設定必須 | 同左 | 同左 |
| strict JSON Schema | 不要（plain JSON検証可） | 同左 | 同左 |

profileはcontext_limit/max_output、tokenizer_policy（exact/保守上界/未保証推定）、model単価と課金項目、usage/結果照会能力、parameters、output_mode、billing_classを保持する。各値にsource=provider/manual/test、設定時点/revision/根拠/検証状態を付ける。手動設定でAPI metadata欠落を補える。API取得で上書きする時もpreview/承認し、既存実行の条件を変えない。

billing_classはPaid/VerifiedNoCharge/Unknown。無課金ローカルは利用者が管理/契約根拠を明示して確認し、金銭0を設定できる。認証なし・localhost・価格欠落だけでは無課金認定しない。Unknown/Paidで有限の最大課金見積りを構成できなければ有料送信は拒否するが、無課金確認済みの回数方式までusage/exact tokenizer不足で拒否しない。

文脈容量は全用途で必要。tokenizerがない場合は利用者が保守的見積り・固定overhead・余裕を設定できる。数学的/実証的な上界を示せない推定は「未保証」と表示し、token予算の厳格管理と有料課金上限の根拠には使えない。無課金回数方式ではその制約を明示して利用可能、context拒否が起きれば設定修正へ誘導する。入力サイズhard cap/最大出力も別に強制する。実token数やprovider請求をユーザー設定だけから保証しない。

金銭見積りは入力・出力・reasoning等の最大課金と単価、丸め/通貨を固定する。安全な上界またはprovider固定回数料金等で有限予約が可能ならexact tokenizer自体は必須でない。cache値引きを先取りしない。部分精算・推定利用と実績の区別は[BUDGET_ACCOUNTING](../simulation/BUDGET_ACCOUNTING.md)。

## 判断・生成・要約

同一AGENTは同じモデル設定を全用途で使う。自動fallback/未知のprovider routingで条件を変えない。Decision必須3key、bool/int0..100/string、extra key/型変換/fence/不正JSONは拒否。発話/要約はUTF-8、空/上限超過/途中切れ/tool要求を拒否。補修LLMは自動呼出しせず、失敗出力も課金精算する。[PROMPT_SPECIFICATION](PROMPT_SPECIFICATION.md)が契約の正本。

## モデルごとの用途別推論設定

[設定の手順・対応範囲と後続計画](PURPOSE_REASONING.md)。

## 時間制御（M-07、数値は検証候補）

ターン間隔180秒は制限時間でない。遅い推論中もターン排他を維持する。

| 限度 | 責務/候補値 | 設定/検証 |
|---|---|---|
| 接続（DNS/TCP/TLS/HTTP接続確立） | native transport、10秒候補、1〜120秒候補 | runtime APIが包含する範囲をV02/V10で実測 |
| 応答開始/headers待ち | 非streaming推論の長時間待ち | 全体deadlineで覆い、別の短い120秒制限を置かない |
| 読取/idle | 応答body読取の進捗停止、120秒候補 | streaming/非streamingで何を進捗と数えるか検証。headers待ちと混同しない |
| 全体 | remote 600秒/local 1800秒候補、範囲30〜7200秒候補 | 高度設定、無限待ちは不可。120/600を確定値としない |
| response body | 2 MiB候補 | token/文字数限度も別適用 |

reqwestのread_timeoutはread操作単位であり、非streamingのheaders待ちまで短く切らないよう、そのままbody専用timerと見なさない。必要ならheaders受領後のbody streamをdriverで計時する。非streamingでもtransport内部ではheaders取得後のbody読取だけをwatchdog対象とする。短いread timeoutをrequest全体へ設定してheaders待ちを120秒で中断しない。採用reqwestのread_timeoutが初回応答待ちまで覆うなら無効化し、native driverのbody-read watchdogと全体deadlineで分ける。画面への本文streamingを追加する意味ではない。

設定値はP0の低速local/長文/並列推論の実測後確定し、検証前は候補と明示。不適切なら調整を案内、時間切れを無課金としない。reqwestの[ClientBuilder公式API](https://docs.rs/reqwest/latest/reqwest/struct.ClientBuilder.html)でconnect/read/total等を確認したが、応答開始timerとの対応は実機未検証。

cancelは利用者の制御、HTTP打切りは課金取消ではない。pause/stopは新規送信を止め、既送信待ちの進捗を表示。「待って保存」または「送信済み打切り（課金不明）」を選べる。後者は未確定口座hold保持、未完成発話非公開、checkpoint保存後終了。OS強制終了も同じ安全側復旧、詳しくは[ERROR_HANDLING](ERROR_HANDLING.md)。

## 接続と再実行

URL/IPv4/IPv6/mDNS/LAN/redirect/proxy/credential bindingの正本は[SECURITY](SECURITY.md)。LLMにURL指定/設定変更権限を与えない。HTTP自動retryなし、送信後timeout/切断は取得済み根拠に応じ口座別Unknown。HTTP429/5xxも無課金の根拠なしに解放しない。接続障害を一度検出した対象は保留し、無限次ターンretryをしない。

無料metadata取得は明示操作、製品の推論接続テストは同じgateway/actorの会計入口を使い、用途/最大費用を確認する。未登録agentのテストは専用回数/token口座と全体上限を使う。初期設定やキー保存だけでは推論しない。P0の隔離probeは製品gatewayとは別の明示許可ゲートを持つ：[PHASE_0_PLAN](../verification/PHASE_0_PLAN.md)。

要約の分割/再圧縮/明示新規実行は[MEMORY_MANAGEMENT](../simulation/MEMORY_MANAGEMENT.md)。providerにusage照会/結果復元がある場合は能力profileと根拠に従い既executionへ関連付ける。利用可能性はproviderごと未検証で、取得不能でも新ID復旧を可能にする。

将来Fetch/OAuth PKCEはMVP外。CORS/loopback/LAN/中止/ブラウザ保管は別評価し、運営proxyやWeb Storage平文保管を暗黙の解決策にしない。

## 第2回レビュー: 送信guardと同梱profile

STATE_TRANSITIONSの永続scope guardを全推論経路のplan/予約/送信意図/HTTP直前に検証する。ConnectionTest/承認新ID要約も例外なし、課金なし非推論照会だけを別操作にする。金銭枠0でもVerifiedNoCharge/予約0/本人活動余力ありなら許可し、負残高/guardはBUDGET_ACCOUNTINGの停止規則を優先する。

同梱profileはprovider/model ID/context/output/parameter/JSON形式/token見積り/usage/価格・通貨/出典/確認日時/検証状態/revisionを持つ。EndpointTested/MockContractTested/DocVerified/Manual/Unknownを区別。bundled、明示取得したAPI metadata、manualを利用者が選択し、暗黙上書きしない。通常は接続先/モデル選択と認証・無課金/予算確認だけ、欠落項目のみ高度設定へ。独自配信server/大規模カタログ/pluginなし。

価格が古ければ再確認まで有料利用不可、更新は新revisionで過去executionのprofile/priceを不変に保つ。P0に実接続できなければ同梱例はMock/Docであり実モデルVerifiedにしない。

## v0.6: Adapter・観測・方式判定（ADR0014、具体方式は提案）

既存profileは利用者の接続/モデルごとのmetadataと根拠の器として再利用する。隔離同梱profileは任意の初期入力補助のみで製品利用の必要条件にしない。全モデル定義/IDハードコード/配信server/外部pluginは作らない。未知model IDでも明示入力/必要metadata補完と安全条件で判定する。

AdapterはOpenAI/OpenRouter/Generic OpenAI-compatibleを候補とする。llama.cpp/Ollama/vLLM/LM Studioは必要契約が使える範囲でgenericを使い、固有機能が必要になってから専用adapterを検討する。API契約別のparser・parameter/最大出力・model metadata/usage/cost照会を担当し、共通transport/URL検証/credentials/timeoutsを再利用。予算/元気/抽選は持たない。現実装は[main/P3影響分析](../development/POST_ALPHA_IMPACT.md)を参照。

| 情報層 | 内容と責務 |
|---|---|
| Adapter capabilities | parser/metadata/structured output等に実装が対応する範囲。endpointの保証ではない |
| Observed capabilities | 実際の短いtestで得た応答形状/有効usage/cost/出力検証の個別結果 |
| Model metadata | context、output cap、parameter、価格/通貨/課金項目、根拠source/日時/期限/revision |
| BudgetModeResolver | 上3つと課金特性/安全上界/必要条件から方式ごとstatusとreasonを返す純粋判定 |
| Budget accounting / Energy | 原子予約/精算/Unknownとavailable/B。provider/model名を知らない |

## 活動方式と金銭保護の判定（R22/ADR0015）

| 接続試験の観測 | Requests | Tokens | 費用の扱い |
|---|---|---|---|
| 推論・必要形式成功、有効usage、安全token上界 | 利用可能 | 利用可能 | 取得根拠を独立評価 |
| 推論・必要形式成功、usageなし | 利用可能 | 利用不可 | 不明はnull |
| 成功、未保証推定だけ | 利用可能 | 利用不可 | 推定を安全上界としない |
| 推論または必要JSON形式失敗 | 利用不可 | 利用不可 | 判明料金は失敗でも記録 |

方式適合性は送信許可ではない。Protectedは従来のM=安全な最大金額と5口座予約が必要、Uncappedは明示確認と活動口座予約、未設定は送信不可。認証/経路/context/guard/旧保留/同一ID再送禁止は共通。料金を取得できてもUncappedを選べる。料金不明だけではUncapped Requestsを拒否しない。

既存公式OpenAI Responsesは同一本文の公式入力計数と固定モデル条件で上界を構成する。汎用互換/Chat Completionsはusageが返るだけでは安全なtoken予約を保証しない。実レスポンスを毎回検証し、Tokensのusage欠落をRequestsへ自動変更しない。

接続テストは固定の架空本文・判断JSON形式を使い、住人の活動口座に触れず独立回数口座で行う。金額方針の確認は試験前、方式結果は試験後。試験成功は料金上界や出力すべての品質保証ではない。

### Provider情報の範囲

既存OpenAI/OpenRouter/Compatible adapterを再利用する。OpenRouterの`usage.cost`は報告料金であり予約上界ではない。[公式Usage Accounting](https://openrouter.ai/docs/cookbook/administration/usage-accounting)を2026-11-30に確認。[公式FAQの通貨契約](https://openrouter.ai/docs/faq#credit-and-billing-systems)に基づきUSDとして扱う。指数表記も整数演算でnanoUSDへ正確に変換できる非負数値のみ採用し、BYOKで外部料金の全量を確認できない場合や不正/未対応形式はUnknownへ。生provider本文を料金根拠として保存しない。使用量の不足と料金報告は別に判定する。新規SDKやモデル網羅表は不要。

## 接続testと保存・無効化

登録→API種類/モデル→明示metadata取得→価格/全体・専用予算/安全上界準備→送信preview/明示承認→gatewayの短い1推論→parser/用途schema検証→観測保存→resolver→理由表示。metadataと推論は別操作。固定の架空本文を使い私的SOUL/MEMORYを送らない。目的ごとの出力検証成功とusage/cost取得成功を別statusで返す。

観測はconnection ID/revision、model ID、profile revision、adapter kind/revision、認証条件の非秘密revision、出力方式/parameter revision、test日時/用途/execution IDに束縛する。URL/認証/adapter/model/形状parameter変更で無効化、価格更新はM再計算、期限切れ/本番欠落で再確認。自動testは送らない。毎回responseを検証し、欠落0/自動fallback/予算変換/自動補充/同ID再送なし。

usageは非負整数/上限/合計整合/内数を検査。input/output/total/cached input/reasoning outputについて、provider実測・保証上界・未保証推定・取得不能を区別。欠落や矛盾を0にせず、totalだけで課金内訳を推定しない。costはprovider_reported/usage×tariff/固定契約/根拠ある推定/VerifiedNoCharge/Unknownを区別し、通貨・正確な十進・請求項目を保存。価格はAPI→根拠あるcache→manualを候補、いずれも確認日時/期限/revisionを保持し、無断上書きしない。cache割引を予約で先取りしない。

API調査（2026-11-29、静的公式資料のみ）: [OpenRouter API reference](https://openrouter.ai/docs/api_reference/overview)はusage.costとgeneration IDによる事後統計照会を記載する。Adapter取得候補だが直接費用も事前上限の代替ではない。[OpenAI Chat reference](https://developers.openai.com/api/reference/resources/chat)のusageはtoken統計であり、通常応答からの費用確定を前提にしない。適切な単価/課金項目のrevisionとusageで計算する候補。組織全体の集計を個別実行へ割当てない。両providerとも本依頼で実接続/有料呼出しなし。

provider報告costの通貨/creditsの意味・課金項目が検証済み契約と対応する場合だけ正規化する。不明単位をUSDと推定変換しない。JSON数値は字句/正確な小数として検証し、JSの浮動小数点を会計へ入れない。


## 記憶整理の目標とモデル情報（R23 / ADR0016）

モデル情報入力のコンテキスト上限は接続先で利用可能な入力＋出力の枠、最大出力はMederiumが要求に指定する1回の生成上限として扱う。接続先がモデル一覧で返す能力値を補完に使うが、初期値や手入力値を能力実証としない。両者の型・保存値は今回分割せず、意味を画面へ明記する。

要約は整理対象の推定量の50%を努力目標として要求本文へ伝える。生成枠はモデル設定の最大出力と完全な要求の文脈適合性から決め、目標や「推定量−1」をhard capに使わない。推定量は元データの内容を持つ各工程の計測値であり、予算証拠ではない。接続先の出力制限遵守や要約完成を保証する値でもない。予算・送信意図・usage精算・同一ID再送禁止を維持する。


## 2026-12-01 公開行動の追加（R27 / IMP-032）

[確定契約・データ・原子境界・情報投影・UI/DEV/ZIPへの影響](../design/CURRENT_ACTIVITY.md)を今回の追加仕様とする。判断はdecision-v3（必須nullable currentActivity）、発話はutterance-v2、公開変更イベントはActivityChanged。旧3key判断/公開行動未採用の記述はこの範囲で置換し、沈黙の保存/経験/入力と既存の安全会計・秘密境界は維持。[受け入れ検証](../verification/current-activity/RUN_RESULTS.md)。


## R28: 確認時刻と変更項目別の再確認

料金・能力の資料期限による失効は[ADR0017](../adr/0017-fact-scoped-model-confirmation.md)で置換する。確認時刻をnativeで記録し、旧期限は互換読込だけ。変更factsに応じた能力/料金の確認と固定codeによる具体的修正案内を追加し、旧spec/receiptを保持する。予算時計/短い承認TTL/Unknown/会計ガードは変更しない。[検証](../verification/model-confirmation/RUN_RESULTS.md)。

2026-12-03追記: [ADR0021](../adr/0021-postpaid-world-token-cap.md) が上界・予約・上界違反専用処理を後継仕様で置換する。この文書の該当部分は従来の G2 実装契約の記録である。切替は IMP-048 で追跡する。
## 既存の接続隔離と世界予算

> 次段落の世界予算による休眠と期間更新は #340 前の仕様。現行の利用量は [#340 の統合後の要件](../product/REQUIREMENTS.md#issue-340-現行の利用量記録)、旧上限参照の静的所見は[未決事項](../product/OPEN_ISSUES.md#issue-340-予算廃止の方針と現行の動作)を参照。接続隔離とその確認・復旧は引き続き既存要件を適用する。

世界予算の上限に達すると、世界は新規送信を止めて休眠する。送信済みの応答は受け取り、確定した使用量を全量計上する。上限の変更や期間更新後は、世界の実行意図に従って再開できる。使用量の推定値を超えたことや使用量の未確定は、通常推論の接続隔離の根拠にしない。

既存の接続隔離は、予算変更・期間更新・アプリ更新後も保持する。旧版で記録された隔離の理由を画面表示だけで判別できない場合は、会話を停止し、接続先、経路の承認、認証設定を確認する。接続先が意図どおりで、送信を許可できる場合に限り、製品の明示的な接続確認を利用する。確認できるまでは隔離を保持し、DB の直接編集で解除しない。
