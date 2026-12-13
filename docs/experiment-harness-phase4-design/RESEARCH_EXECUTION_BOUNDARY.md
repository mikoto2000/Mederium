# 研究用 DB の実行資格

P4A-IR-02 の確定契約。永続形式と来歴を検証した後の **ReadyStopped は状態の準備完了**。実験開始、進行、通信には、版付きの研究実験契約、当該操作の実行 capability、対象 trial と計画の一致を別に求める。DB の受理、worker 起動、操作受理、最終送信で未対応・欠落・不一致を拒否する。旧 DEV worker、通常版、制御が未完成の worker は運転不可。フラグ・利用者設定・再起動・復元・worker の交換による解除は不可。研究用の必須予約を最終送信で照合し、無予算 Fake へのフォールバックを拒否する。

## 段階別の操作許可

[Python CLI](../../scripts/experiment_harness/__main__.py#L60) と [DEV Worker::handle／hello](../../crates/mederium-desktop/src/experiment/mod.rs#L717) を対応付ける。Python は早期拒否し、Native は直接 pipe でも同じ操作を拒否する。自動進行・モデル変更後の進行も同じ検査に従う。[資格情報・接続前検査](../../crates/mederium-desktop/src/experiment/https.rs#L208) と [Fake／実送信分岐](../../crates/mederium-desktop/src/transport.rs#L522) を含める。

|入口・操作|B1|B2|C|D|F 基本|G 基本|H|
|---|---|---|---|---|---|---|---|
|型検証、隔離導入・来歴、status／観測等の読取り、保全、pause／stop／shutdown|許可|許可|許可|許可|許可|許可|許可|
|通常 DEV の start／resume、advance／resume、自動進行、applyChange と変更後の進行|拒否|拒否|拒否|拒否|拒否|拒否|拒否|
|prepare 内の通信準備、approve-route／approveHttpsRoute、credential-set／revoke、秘密・OS 保管の読取り|拒否|拒否|拒否|拒否|拒否|拒否|拒否|
|既存 DEV の authorizeFake／authorizeHttps、registerAllocation／registerPricingEvidence、allocation-update|拒否|拒否|拒否|拒否|拒否|拒否|拒否|
|合成 grant 発行・lease 取得と更新（テスト専用の偽発行元）|対象外|対象外|対象外|合成予約試験のみ|合成発行元試験のみ|合成試験のみ|合成試験のみ|
|connection-test／connectionTest、preflight／preflightHttps、実計数・モデル一覧・診断通信|拒否|拒否|拒否|拒否|拒否|拒否|拒否|
|旧 Fake 経路・無予算 Fake|拒否|拒否|拒否|拒否|拒否|拒否|拒否|
|隔離テスト専用のドメイン処理と合成応答|対象外|等価性のみ|分岐・固定入力・復旧のみ|予算・最終予約の試験のみ|停止・会計・終了証拠の試験のみ|成果物・完全性の試験のみ|MVP 統合試験のみ|
|正規 checkpoint／restore・CLI fork による研究 DB の作成・運転|拒否|拒否|拒否|拒否|拒否|拒否|拒否|
|研究専用の分岐・導入済み試行の復旧|対象外|対象外|合成試験のみ|合成試験のみ|合成試験のみ|合成試験のみ|統合試験のみ|

読取り・保全は秘密参照や grant 発行につながる既存設定照会を含めない。既存会計の調停・解放が必要な場合は所定の証拠と権限で処理し、進行権を発行しない。保全用の非実行成果物から通常 restore／fork を許さない。研究 checkpoint の復元は、専用版・来歴・入力・会計の検査が揃うまで拒否する。正規の既存試行には従来の契約を適用する。

B1〜C の研究状態は通常 DEV CLI から運転できない。B2 の合成応答は製品ドメインの等価性試験に限定する。D〜H も段階に必要な制御が揃った合成環境・テスト専用経路で検証する。D 完了で一般利用を解禁せず、F の停止・終了証拠と G の完全性を必要とする統合運転を先に公開しない。H の技術 PASS と運用承認は独立。実サービスへの適用は別途の設計・検証・利用者承認を要する。

## B1 の実装との対応

[実装版の操作表](../experiment-harness-phase4-b1/EXECUTION_DENIAL.md) に、研究 pipe の許可リスト、既存 CLI と Native の操作名、別起動の監視・資格情報操作、各拒否点を記録した。将来段階の許可条件は上表に従う。

## 禁止操作の受入

B1〜D で Python と Native の直接入口を負例にし、版の差し替え、旧 worker、無予算 Fake、再起動・復元・fork、改変設定や capability 欠落を含める。拒否時の模擬受信・実通信、不正な G2 execution、外部予約、未承認 grant／lease、意図しない正常進捗、資格情報の読取り・登録、意図しない製品状態変更はすべて0。拒否記録と必要な診断ログは許可する。許可されたテスト専用経路は別の正例で、段階に応じて合成応答・操作 receipt・正規の予約や採取を照合する。
