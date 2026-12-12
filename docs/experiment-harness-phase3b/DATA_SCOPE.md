# 外部送信の判断表

固定ソース `19b8baf` の送信直前までを静的に追跡した。下表は送信し得る内容の上限を判断するためのもの。実送信は0件。**全行未承認**。同じ行でも生成と計数、OpenAI と707e は別々に判断する。

## 用途と送信先

A は前半の OpenAI、B は後半の707e。送信先の確定にはモデル、経路、運営主体、転送先、処理・保持条件の特定が必要。用途名は worker の `TokenPurpose` に合わせる。

|用途|送信するデータ（system と user）|送信先候補|必要性|利用者承認|
|---|---|---|---|---|
|Stamina|stamina-v1 と当人の `soul` 原文だけ|A 初期。B での再評価は計画外|開始時の持続力評価|A 未承認。B 対象外|
|Decision|decision-v5、疲労状態に応じた指示、下記の場面入力。ownDecision は null|A、B|発話意思、希望度・理由、行動の維持・変更を判断|A・B 各未承認|
|Utterance|utterance-v5、疲労に応じた指示、当選者の場面入力と今回の本人判断|A、B|抽選後の発言生成|A・B 各未承認|
|Summary|summary-v2 と下記の `ownMemorySource`|A、B|本人の選択済み経験と過去要約の整理。分割・統合も含む|A・B 各未承認|
|Count:Stamina|当人の SOUL を含む Stamina の入力|A の実計数時|初期評価の入力計数|未承認|
|Count:Decision|行動・本人記憶・他者の公開情報も含む Decision の入力|A の実計数時|判断の入力計数|未承認|
|Count:Utterance|今回の本人判断も含む Utterance の入力|A の実計数時|発言の入力計数|未承認|
|Count:Summary|整理用入力または計測用テキストを含む入力|A の実計数時|素材量・収まり・整理要求の入力計数|未承認|
|ConnectionTest|固定の接続確認指示と架空の挨拶。定義・記憶なし|A、B で個別に必要時のみ|接続試験の独立した生成|両方とも未承認|
|Count:ConnectionTest|同じ固定指示と挨拶|A の計数付き試験のみ|試験入力の計数|未承認|

公開行動は Decision の `currentActivity`・`activityKind` による更新を含む。独立した Action 送信や発話権抽選 API はない。抽選、予算、観測、checkpoint、本文採取はローカル処理。判断の行動種別矛盾や出力上限に対する補正経路では、固定の指示を system に追加し、同じ user 入力が再び対象になり得る。追加の要求・計数も上限と許可に含める。同一 execution ID は再送しない。

## 場面入力と可視性

- `name`、本人の `soul`、`world`、`place` は設定名・定義原文。本人の `currentActivity`、参加者ごとの `participants[].name/currentActivity` は他者の公開情報も含む。発言生成時は本人の行動更新と `ownDecision.{wantsToSpeak,speakingDesire,reason}` が入力され得る。
- `experiences[]` は、存在すれば先頭に現在の長期要約 `memorySummary`、その後に本人から見える未整理経験。公開の `text` は発話者・会話、沈黙、行動、参加・離脱、テーマ等。今回の場面で追加された公開情報も含む。本人限定の `ownReflection` は自分の発話意思と理由、抽選結果を文章化したもの。単なる公開会話ログを超える。
- 他者の SOUL、私的判断、未公開経験、要約を直接参照する欄はない。他者について本人が見聞きした内容、本人要約に残る言及、定義原文内の他者情報は送信され得る。無介入でも原文や経験に含まれる話題は消えない。

## 記憶整理と計数

`ownMemorySource` は入れ子の JSON を文字列化した値。生成では `data.{name,soul,world,place,participants,segments}` を含む。participants は在席者の名前。segments は前の累積要約、対象本人の経験、分割時の途中の覚え書きのうち選ばれた部分で、各 `kind/text/continuedBefore/continuedAfter` を送る。設定時は `sizeGoal.{estimatedSourceTokens,targetTokens}` も加わる。出典本文と範囲の続き情報が渡る。管理用の出典 ID、内部 DB、採取 manifest を丸ごと渡す経路はない。

実計数では生成と同じ入力ペアが転送され得る。整理の素材計測には `ownMemorySource` 内が `{memoryMeter:"memory-meter-v1",text:…}` となる経路もある。数値だけを送る処理と解釈しない。ローカル近似や既取得の計数値の利用自体は外部送信を伴わない。公式経路での実計数契約は要確認。互換先は `inputMethod=Unavailable` とし、B に Count 系を許さない。

## 切替と最終送信境界

**A → B の引継ぎも独立の判断対象。** 同じ試行のため、A で生成した公開発言・行動、本人の判断理由・抽選経験、蓄積した過去要約が B の Decision、Utterance、Summary の入力になり得る。500での停止・checkpoint は消去境界ではない。この移転が不可なら計画どおりの切替はできない。初期化や黙示の短縮で回避しない。

- 生成は `responses`、外部計数は `responses/input_tokens`。共通に model、input の system/user 各 role と content、truncation=disabled。生成には max_output_tokens、store=false、stream=false、service_tier=default。能力確認後の B の Summary 生成だけ reasoning.effort=none。store=false だけで受信側の無記録・無転送は保証できない。
- 最終 dispatch は実際の JSON から system と user の最上位キーを抽出する。接続試験は system と fixedConnectionTest。承認時は `ownMemorySource` や `experiences` の内訳までこの表で照合する。経路・認証、価格、資源、grant、予約も独立の条件。接続試験、経路確認、モデル一覧を本試験の許可に含めない。

## 実装上の根拠

[固定 desktop ソース](https://github.com/mikoto2000/Mederium/tree/19b8bafe8d276dd7ed1d7c55fdde9351769bee60/crates/mederium-desktop/src) からの相対位置を示す。

|追跡箇所|関数・ファイル|
|---|---|
|場面・可視経験|generation2/scene.rs、memory/commit.rs の active_memory_in、memory/snapshot.rs の project、scene_storage.rs の experience_payload、[engine の resource_turn.rs](https://github.com/mikoto2000/Mederium/blob/19b8bafe8d276dd7ed1d7c55fdde9351769bee60/crates/mederium-engine/src/resource_turn.rs)|
|目的別の本文|stamina_contract.rs、resource_decision_contract.rs、resource_payload.rs の for_stamina / for_context / for_summary / for_probe|
|整理・計数|memory/payload.rs の summary_request / meter_request、memory/resource_count.rs、resource_gateway.rs、resource_gateway/probe.rs|
|送信確定|responses_payload.rs、transport.rs、experiment/https.rs、experiment/admission/dispatch.rs の actual_request、resource_ledger/executions.rs の TokenPurpose|
