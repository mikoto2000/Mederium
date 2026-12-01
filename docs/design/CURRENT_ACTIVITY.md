# IMP-032 現在の公開行動: 詳細設計・影響分析

> 2026-12-01 C0後継契約: [元気・世界トークン予算](ENERGY_WORLD_TOKENS.md)。ADR0020/R29〜32/AC77〜94。decision-v3/utterance-v2は履歴。後継v4/v3でactivityKindを加え、null pairで本文・kindを継続。同じ本文のkindだけ変更は拒否。正常atomic確定と他者公開snapshot境界を維持。 C0時点の製品は未切替であり、旧仕様の対象部分は履歴として区別する。

2026-12-01 / Phase 4.5 / R27 / AC59〜63。正本依頼は[CURRENT_ACTIVITY_TASK](../development/CURRENT_ACTIVITY_TASK.md)。基点main `864e8c2`（PR27）。既存P1〜4の統合状況は[POST_ALPHA_IMPACT](../development/POST_ALPHA_IMPACT.md)と[計画](../development/IMPLEMENTATION_PLAN.md)を参照。今回の許可はIMP-032製品実装のみで、実LLM/有料API/ローカルモデル推論は行わない。

## 採用する契約

既存decision-v2の閉じた3key JSON（wantsToSpeak:bool / speakingDesire:整数0..100 / reason:短い架空の理由）をdecision-v3の4keyへ更新。必須currentActivityはnullまたは文字列。nullは継続で未設定なら未設定のまま。文字列は前後空白なし、1〜64 Unicode scalar、UTF-8最大256 byte、制御文字/山括弧/日本語の台詞括弧を拒否。追加key/欠落/型違い/既存のreason・desire違反は判断全体を不採用にする。コードフェンスの救済や自動再送なし。旧3keyを新判断として受理しない。接続確認はconnection-test-v2の独立した従来3key契約を維持し、過去の保存済み自己判断にcurrentActivityがなくても読める。

optionalは欠落と継続が紛らわしいため不採用。現在値の再送は長文の繰り返し・微妙な言い換えを増やすため不採用。先行AODのKeep/Set object案はネストとtagが増えるため採用せず、必須nullableを採用。既存providerはJSON schema強制APIではなく同じnative parserで検証しており、API固有の新機能は要求しない。[実装schema](decision-current-activity-v3.schema.json)。

## データ・確定境界

AgentInput.current_activity / Decision.current_activity / AgentContext.current_activityはOption<String>。AgentContext.participantsは確定済みの名前と行動だけで、他者のSOUL/元気/理由/意思/記憶を含めない。現在値はキャラクター編集用JSONと分離したSQLite current_activities(agent_id PK/FK, text, turn_id FK)へ保存。既存の技術activityは非serializeのまま、AgentView.currentActivityだけを追加する。

0037 migrationは新規tableと一意indexのみ。既存住人は行なし=未設定、推論/人格/予算/記憶の変更なし。既存migration照合とtransactionを再利用する。人格/モデル編集・入退席・一時停止/停止でも現在値は保持。削除はFK cascadeで掃除できるが既存履歴による削除制約は維持する。再参加は現在snapshotのみ観察し、不在中イベントを追補しない。

Driverが排他下で在席者の保存済み現在値をsnapshotへ取り込み、全判断へ同じsnapshotを渡す。回答順で他者の未確定値は変わらない。当選者の発話入力だけは本人の提案値（nullなら旧値）を有効行動とし、他者は旧snapshotのまま。utterance-v2は行動と整合した一発話を要求し、発話からの行動再抽出/別LLM/追加状態機構を作らない。話すなら起きるなど両立する行動を判断段階で選ぶよう指示する。

TurnMachine.activity_updatesは正常完了（spoken/silent）時の検証済み差分のみ返す。false/落選でも更新し、複数人更新可能。null/同一文字列/不参加/不正判断は維持。全判断失敗、発話生成失敗、ターン中断は既存の正常終端方針に合わせ公開変更をしない。最後の行動は技術エラーで捏造しない。正常結果とLLMのusage/口座別精算は分離したまま。

commit_simulation_turn_inのBEGIN IMMEDIATE内で現在値、ActivityChanged公開イベント、在席者のagent_experiences、従来の発話または沈黙、terminal_resultを一括保存。receiptに行動差分を含め、同じ結果の再確定はno-op、別結果はConflict。一意index(turn_id,subject_agent_id)で二重イベントも防ぐ。失敗rollback後はUIが読む保存値も変わらない。powerチェック付きcommitは中断して公開しない。

## 経験・記憶・情報境界

ActivityChangedは「名前: 新しい行動」という事実だけ。開始/終了の追加推測やreasonを入れない。在席者（本人含む）にのみ公開経験を投影し、不在者へは投影しない。現在値は毎ターン入力するが継続イベントは作らない。既存active memoryのsource選択・bytes計測・圧縮・DEV read-only投影のallowlistへActivityChangedを加える。元の記憶head/coverage/CAS/Unknown/有限復旧を維持する。

通常DTOは行動だけ公開。本人の内面・理由・MEMORY/抽選は既存境界内。表示はReact text、HTML解釈なし。自然言語の意味的な内面漏洩/他者強制/設備矛盾は構造検証だけで保証できず、判断promptで禁止し人間の評価を必要とする。世界や他者の状態へ行動本文を命令として適用しない。機械的な意味分類器や秘密を照合する新LLMは追加しない。

## UI・観測・費用

通常観察の住人アイコン→名前→元気→現在行動。未設定は空欄、固定3行の領域で跳ねを抑え、長文は折返し/省略とtitle、人数増加は住人帯の上限高とscrollで対応。通知/アニメ/行動ボタン/直接操作なし。行動履歴は通常チャットを埋めず、内部公開履歴と経験に保存する。コンパクトモードは実装しない。

既存DEV記憶検査はActivityChangedの経験を読める。判断前は保存snapshot、提案はSelf SpeakingIntentDeclared.currentActivity、差分採用はterminal_result.activitiesとActivityChanged、当落は従来のSelf eventで診断できる。未検証の応答本文を新規保存しない。不正判断の行動は記録/公開しない。全DEV画面/JSONLはIMP-006/007の残件。将来trace契約はbefore/proposed/keep-or-change/adopted-or-rejected/rejectionCategory/outcome/won/committed/projectionRecipients/usage（idと列挙型のみ、秘密なし）で、invalid proposal本文を公開しない。観測用LLM/乱数は使わない。

行動専用LLM呼出し/予算口座は0。既存判断1回のまま、回数計上も1回。現在行動/在席者のsnapshot/差分経験とpromptの分だけtokenは増える。上限は1人最大64文字・256byte、経験は変更時だけ。言い換えは完全一致以外は変更扱いであり、意味同値判定の推論はしない。元気による参加抽選は現行のままで、低元気では更新が疎になり、元気0では生成せず旧値が残る。LLMを呼ばないtoken実測の代わりに固定入力のUTF-8量を[検証](../verification/current-activity/RUN_RESULTS.md)へ記録する。実token/自然さ/長時間満足度は別途明示許可による評価が必要。

ZIP製品機能は未実装。将来のportable形式では論理agent.currentActivity nullableとActivityChanged/経験参照を版付きで保持、SQLite table名や実行環境に依存させない。full復元は現在値と履歴の整合を検証、templateは未設定にし、API鍵/アクセストークン/ストレージ資格情報は含めない。

IMP-009/011/029/031/033の採否・着手は変更しない。沈黙イベントの保存/経験/判断/発話/圧縮の入力、最大一発話、元気/活動予算/金銭保護/Unknown/自動再送禁止は維持する。
