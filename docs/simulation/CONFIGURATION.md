# 設定仕様

## Phase 0 結果と候補値

[V09](../verification/phase-0/V09-CONTEXT-AND-ONBOARDING.md)の合成入力は3名27633/20名27830bytes。他者SOULを入力しないため人数より本人定義/履歴が支配的。token実測ではなく、最大人数/Markdown/発話/出力/記憶/要約の値を確定する根拠には不足する。モデル別実入力検証を優先する。初期最大並列は1を推奨（負荷未測定）、増加はP3性能評価後。180秒/100ターン/20%は維持する。

設定の所有者を一意にする。MVP は階層上書きなし。WORLD.md / PLACE.md は任意の背景テキスト（採用案）、SOUL.md は人格定義。技術的な制約を Markdown から変更できない。

| 所有者 | 項目 | 既定・方針 |
|---|---|---|
| WORLD | 名前、説明、WORLD.md | 任意の背景 |
| WORLD | ターン間隔 | 180秒（確定） |
| WORLD | 最大記憶ターン数 | 100（確定） |
| WORLD | 記憶圧縮割合 | 20%（確定） |
| WORLD | 生記憶・累積要約トークン上限 | モデルに応じて設計 |
| WORLD | 調停・参加規則 | 重み付きランダム、元気率。MVP固定案 |
| WORLD | 日次・月次金銭予算、最大並列推論 | ユーザー設定、数値未決 |
| PLACE | 名前、説明、PLACE.md、参加者 | 場固有の背景、予算や LLM は持たない |
| AGENT | 名前、概要、SOUL.md、任意アバター | 人格 |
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
