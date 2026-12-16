# B1 の実行拒否

|入口|操作|B1 の検査|
|---|---|---|
|研究 Python クライアント、Native JSON Lines|hello、status、researchPrepare、researchInitialize、researchObserve、pause、stop、shutdown|明示した8操作だけ受理。pause／stop は状態を返す。hello は `canAdvance=false`、`realApi=false`|
|Python 通常 CLI|validate、status、pause、stop、artifacts、events、report、init、start、resume、fork、prepare、https-configuration、approve-route、credential-set、credential-revoke、approval-preview、authorize-https、preflight、connection-test、budget-status、usage-list、usage-history、usage-reconcile、register-pricing、register-allocation、allocation-update、allocation-status、monitor-allocation|既存の定義・journal と正規名前空間が前提。ResearchSeed はこの形式の試行を生成しない|
|既存 Native pipe|initialize、advance、resume、previewChange、applyChange、httpsConfiguration、approveHttpsRoute、authorizeFake、authorizeHttps、registerAllocation、registerPricingEvidence、connectionTest、preflightHttps、budgetStatus、usageList／usageHistory／usageReconcile、events、observe、observeCurrent、capturePage、checkpoint、restore|研究 pipe の許可リストで、個別 params を読み取る前に `ResearchExecutionDisabled`|
|監視・資格情報用の別起動|--allocation-control の allocationStop／allocationStatus／allocationUpdate、--credential-set、--credential-revoke|研究起動で渡せる追加引数は `--reopen` のみ。監視起動で正規名前空間に研究 trial は存在しない|
|送信経路|Fake、無予算 Fake、診断、計数、モデル一覧、HTTPS、モデル変更後・自動進行|研究 pipe は通常 Worker、外部資源・予算台帳、資格情報と送信処理を生成しない|

Native の研究分岐は通常の所有者・台帳・資格情報登録を行う分岐より前にある。Python の先行拒否から独立して、Native が許可範囲を強制する。正規試行へ再登録する手段として通常 open に独立形式を渡した場合の判定は [永続形式の実測](PERSISTENCE_FORMAT.md) を参照。 `ReadyStopped` は導入済みを意味し、研究実行の資格フラグは存在しない。

拒否前後に試行ファイル群、所有ロック、処理の増分、正規側の DB 作成を照合する。連携先を呼ぶ分岐が存在しないことのコード確認と、個別アクセスの計測結果は [IR-06 の実入口と正負の計測](IR06_EVIDENCE.md) を参照。名前解決と G2 計数準備は通信送信・計数 claim と別に計測する。隔離された intent／staging に対する準備と初期化の拒否は、[隔離導入の状態契約](INITIALIZATION_AND_RECOVERY.md)に従う。通常 DEV の `--definition-contract` は静的な契約名を返す。OS 保管へ至らない UUID 束縛や、許可された処理の診断は副作用の集計から区別する。
