# 設定仕様

> 2026-12-01 C0後継契約: [元気・世界トークン予算](../design/ENERGY_WORLD_TOKENS.md)。ADR0020/R29〜32/AC77〜94。世界の活気3段階と明示token cap/cycle/alertを設定。住人capacity/回復率は内部暫定定数で通常設定へ出さず、旧住人予算/料金/Requestsを撤去する。 C0時点の製品は未切替であり、旧仕様の対象部分は履歴として区別する。

## Phase 0 結果と候補値

[V09](../verification/phase-0/V09-CONTEXT-AND-ONBOARDING.md)の合成入力は3名27633/20名27830bytes。他者SOULを入力しないため人数より本人定義/履歴が支配的。token実測ではなく、最大人数/Markdown/発話/出力/記憶/要約の値を確定する根拠には不足する。モデル別実入力検証を優先する。初期最大並列は1を推奨（負荷未測定）、増加はP3性能評価後。会話間隔180秒を維持する。記憶はPhase 3eの容量ベースの設定に従う。

設定の所有者を一意にする。MVP はWORLD/PLACEの階層上書きなし。app default一式の明示bindingは末尾の提案として扱う。WORLD.md / PLACE.md は任意の背景テキスト（採用案）、SOUL.md は人格定義。技術的な制約を Markdown から変更できない。

| 所有者 | 項目 | 既定・方針 |
|---|---|---|
| WORLD | 名前、説明、WORLD.md | 任意の背景 |
| WORLD | ターン間隔 | 180秒（確定） |
| WORLD | 短期記憶容量 | 12,000推定トークン（試験初期値） |
| WORLD | 長期記憶容量 | 6,000推定トークン（試験初期値） |
| WORLD | 生記憶・累積要約トークン上限 | モデルに応じて設計 |
| WORLD | 調停・参加規則 | 重み付きランダム、元気率。MVP固定案 |
| WORLD | 日次・月次金銭予算、最大並列推論 | ユーザー設定、数値未決 |
| PLACE | 名前、説明、PLACE.md、参加者 | 場固有の背景、予算や LLM は持たない |
| AGENT | 名前、概要、SOUL.md（任意アバターは未採用候補） | 人格 |
| AGENT | 接続先ID、モデル、temperature、最大出力 | モデル依存、同じモデルで判断/発話/要約 |
| AGENT | 予算方式、基本活動予算容量（許容予算）、補充方式 | 金銭/トークン/回数、日次/月次/手動。付与総量とは別 |
| APPLICATION | 接続先名称、プロバイダー、URL、認証方式、タイムアウト、並列上限 | APIキーはOSキーストア |
| APPLICATION | 全体金銭上限、補充timezone | 詳細未決 |
| APPLICATION | 言語、外観、フォント、再起動、保存先 | 日英・テーマ・一時停止復元を提案 |

元気・利用量・記憶・抽選結果・現在の活動状態は設定ではなく派生値/状態。設定変更の反映は原則次ターン。秘密の送信先変更は再確認が必要。設定の入力範囲・型・バリデーションは基本設計で定義する。

## 外部レビュー後の設定細則

| 所有者 | 追加/具体化 | 正本と反映 |
|---|---|---|
| APPLICATION接続profile | context/output上限、token見積り方式/出典/確度、単価/通貨/課金条件、無課金自己管理localの確認、JSON形式、推論parameter対応 | API取得・provider資料・利用者手動を区別。LLM_INTEGRATIONの方式別必須条件。profile revision変更は次境界 |
| APPLICATION接続 | 接続/読取/全体timeoutとLAN許可/キー例外/IP・network binding | LLM_INTEGRATION/SECURITY。timer値はP0候補、URL/network変更は再確認 |
| AGENT予算 | 基本容量B、補充は現期間grantへ加算 | Bを元気分母とし、補充/容量変更/周期更新を別操作。BUDGET_ACCOUNTING |
| APPLICATION/WORLD | 通常の全体予算日/月1組とリンク設定 | appが正本、world初期同額。通常保存は一括更新、高度設定でworld分離可能。暗黙無制限なし |

手動能力入力は自動取得不能の補完で、正確性の保証ではない。無課金確認と価格不明は別。タイムアウト候補値の確定はV02/V10後。保留変更は対象別accepted/applied revisionを持ち、無関係なテーマ/別設定をグローバルrevisionで拒否しない。DATA_MODELを参照する。

第2回レビュー補足: 同梱モデルprofileは出典/日時/検証区分/revisionを保持し、通常UIは選択で補完、欠落だけ高度設定。VerifiedNoChargeは明示確認・出典で判定し、無認証/local/metadata欠落から自動判定しない。金銭0は無制限でない。

## defaults設計候補（ADR0014 / Q42〜44、未採用）

app singletonに`default_model_profile_id`と推論parameter一式/revision、`new_agent_budget_template`（unit、B、refill mode/周期、template revision）を持つ。接続のauth/timeout/並列/network許可はConnection所有のまま。既存Agent.model_profile_idを個別指定として保持し、新規bindingの概念は`InheritApplication`または`Custom { model_profile_id, parameters }`。部分継承/多段継承/用途別モデルは設けない。

LLM defaultは動的解決し、実turn開始でeffective profile/parameter/price/binding/default revisionを固定。同一agentの判断/発話/要約は同じ設定。変更previewに対象人数・有効値・文脈/出力/料金/予算非互換を示す。保存は管理安全境界、実行中turnには反映しない。推奨は非互換設定も明示確認して保存し該当agentをConfigurationBlockedにする方式。他の活動可能者の進行は既存規則、全員不能はPaused。未解決会計guardや接続test leaseが許さない編集は拒否/保留する。

予算defaultは新規agentの明示作成時に確認してコピーし、同一transactionでtemplate revision/独立budget設定を保存。draft保存では口座付与しない。有限初回付与は既存の作成承認として別途明示し、template保存そのものでは付与しない。既存agentのB/G/C/H/available/Unknown/補充履歴/元気は変更しない。数値既定なし、利用者が方式/容量/補充を選ぶ。app/world金銭上限は別。

未設定/非互換はdraft可・実行不可、理由を通知。勝手なmodel fallback/方式変換/補充/圧縮なし。既存agentを無条件inheritへ変換しない。app defaultの変更と個別口座の単位変更は別操作。


## 2026-11-30: 活動方式・初期設定の改訂

活動方式はRequests/Tokensのみ。新規推奨Requests、容量100/手動は設定の初期値で、既存住人への再付与ではない。接続確認は別の有限回数枠。アプリdefault LLM/新住人budget templateは計画を維持し、LLM継承先を変更すると互換性を再検証、非互換を通知し方式・元気・履歴を自動変換しない。新default容量変更を既存へ適用しない。金額保護は独立方針で未設定と上限なしを区別する。

今回の正本: [ADR0015](../adr/0015-activity-and-money-separation.md) / R22 / IMP-028。旧3方式・料金必須の記述に優先する。


## AOD候補の設定原則

公開行動の64文字/256bytes・Keep/Set・初期unknown等は[設計値の候補](../design/AMBIENT_OBSERVATION_DESIGN.md)で、採用済み既定値や通常版の新しい設定項目ではない。利用者に行動更新間隔/発話確率/内部分類値を設定させない。沈黙入力除外の切替も今回作らない。元気/活動/任意金額保護/ターン間隔/記憶の現行設定は維持する。


## R28: 確認時刻と変更項目別の再確認

料金・能力の資料期限による失効は[ADR0017](../adr/0017-fact-scoped-model-confirmation.md)で置換する。確認時刻をnativeで記録し、旧期限は互換読込だけ。変更factsに応じた能力/料金の確認と固定codeによる具体的修正案内を追加し、旧spec/receiptを保持する。予算時計/短い承認TTL/Unknown/会計ガードは変更しない。[検証](../verification/model-confirmation/RUN_RESULTS.md)。


2026-12-01 IMP-044: WORLD/SOUL本文は初回登録Accepted以後不変。PLACE/管理情報の設定更新は可能。[登録境界](../design/IMMUTABLE_DEFINITIONS.md)を優先する。
