# 基本設計: LLM接続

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
| 料金 | 必須 | 有料接続は全体枠に必須 | 有料接続は全体枠に必須 |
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
