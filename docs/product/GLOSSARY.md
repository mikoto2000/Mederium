# 用語集

> 2026-12-01 C0後継契約: [元気・世界トークン予算](../design/ENERGY_WORLD_TOKENS.md)。ADR0020/R29〜32/AC77〜94。世界=独立simulation、場=住人の場所、住人=character、箱庭=観察体験、テラリウム=比喩。世界の活気/世界のトークン予算/世界の休眠/お手入れを通常用語とする。 C0時点の製品は未切替であり、旧仕様の対象部分は履歴として区別する。

| 用語 | 意味 |
|---|---|
| WORLD | 世界。共通規則と世界観の所有者 |
| PLACE | 場。環境と参加者、公開イベントの所属先。人格なし |
| AGENT | 人格・予算・個別記憶を持つ独立した住人 |
| SOUL.md | 人格・価値観・会話スタイルの Markdown 定義 |
| WORLD.md / PLACE.md | 世界観 / 現在の環境の自然言語定義 |
| TURN | 順序を表す進行単位。世界内時刻ではない |
| THEME | ユーザーが投入する公開イベント。達成目標ではない |
| ENERGY | 活動予算の残率（0〜100） |
| DESIRE | LLM が申告する発話意欲（0〜100） |
| EXPERIENCE | 本人が経験したイベントと本人限定の行動理由等 |
| MEMORY SUMMARY | 本人の LLM が生成した累積主観記憶 |
| PUBLIC EVENT | 場の参加者が経験する公開済み出来事 |
| USAGE LEDGER | 実績・予約・不明利用量の会計記録 |
| BYOK | 利用者自身の API キー・契約で推論する方式 |
| APPLICATION | UI・共通接続先・全体費用上限等の管理領域 |

## 会計・復旧の補足語

| 用語 | 意味 |
|---|---|
| BASE CAPACITY / 基本活動予算容量 | 元気分母B。確定式の許容予算に対応、手動補充では変えない |
| GRANT / 付与総量 | 会計期間内の予算総量G。補充で増加、実績の消去ではない |
| PARTIAL SETTLEMENT / 部分精算 | 一実行の口座ごとに確定/Unknownが異なる状態 |
| RESULT MISSING | 本文未取得。料金精算済みでも本文成功とは限らない |
| ACCEPTED / APPLIED REVISION | pendingを含む受理対象版 / 実際に適用した対象版。全体snapshot版とは別 |
| ACCOUNTING REVIEW REQUIRED | 復元後に閲覧はできるが未解決会計の確認まで開始できないguard |

## v0.6 の表記

| 内部 | 利用者向け候補 / 意味 |
|---|---|
| WORLD / PLACE / AGENT / SOUL | 世界 / 場所 / 住人 / 人格（World / Place / Resident / Personality） |
| Initial MEMORY | これまでの思い出（Past memories）。開始前の任意入力候補 |
| theme | 話題の種を届ける（Deliver a topic seed）。会話参加ではない |
| Default LLM | デフォルトLLM。app一式または個別一式の提案 |
| Default Agent Budget | 新しい住人の活動予算。作成用template候補、残高ではない |
| Adapter | APIの種類。API契約差を吸収するmodule |
| Connection / Endpoint / Model | 登録済み接続設定 / API宛先 / 推論モデル |
| Adapter Capabilities | adapterの解析対応範囲。Tauri Capabilitiesの権限とは別 |
| Observed Capabilities | 条件/revision/日時付きの実接続観測。将来応答の保証ではない |
| Model Metadata | 価格/文脈/出力能力等、source/期限/revision付き情報 |
| Budget Mode Availability | 計数/予約/精算/全体上限から導く方式別可否と理由 |

会計・エラー・復旧・送信先は柔らかい比喩で曖昧にしない。翻訳は表示層に限定しIPC IDを翻訳しない。


## 2026-11-30: 活動予算と料金事実

活動予算=Requests/Tokensで元気を決める量。金銭保護=任意のapp/world日次/月次USD制約。Unconfigured=未選択（送信不可）、Uncapped=明示確認済みの金額制限なし、Protected=厳密金額保護。Unknown料金=nullであり0ではない。Calculated/Estimated/APIReported/VerifiedNoChargeは互いに別の取得根拠。

今回の正本: [ADR0015](../adr/0015-activity-and-money-separation.md) / R22 / IMP-028。旧3方式・料金必須の記述に優先する。


## 現在の公開行動（R27 / IMP-032）

現在の行動は壁から観察できる本人の短文であり、非公開STATE（気分/関心/意図）・既存の技術処理activityとは別。今回の[確定仕様](../design/CURRENT_ACTIVITY.md)を追加仕様とし、[機械的検証と人間の比較評価手順](../verification/current-activity/RUN_RESULTS.md)で実装・生成品質・体験評価を区別する。通常観察はアイコン付近に確定済み行動を静かに表示し、未設定は空欄、履歴で会話欄を埋めない。独立LLM/参加政策/情景/コンパクト/私的内面を追加しない。
