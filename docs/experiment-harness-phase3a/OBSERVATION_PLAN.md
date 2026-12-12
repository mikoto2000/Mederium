# 収集仕様と完全性判定

**設計確定（2026-12-12）。** [採用条件と実装契約](BASELINE_DECISIONS.md)が現行の判断。以下はレビュー済み fc37f08 時点の計画・根拠で、実利用の許可は Phase 3b で別に取得する。

初期・定期24件・切替前後2件の合計27件を正常完走時の照合対象とする。初期持続力評価前の元気は未生成と記録する。以後は各境界で登録住人全員の版・元気・現在の短期／長期使用量・digestを照合する。異常停止時は別IDを発行し、取得不能時は直近の安全な観測を示す。500/600の完全checkpointと、確定時に凍結した全jobの出典・前後本文を使う。

|時点|予約・成果物|照合|
|---|---|---|
|開始時|製品・worker hash、定義 digest、3住人、初期持続力/元気、空の経験・要約、各モデル/用途・契約 revision、許可した項目と期間|原資料と設定の照合、初期値が未観測なら明記|
|25,50,…,600|計24境界を凍結し各 advance 前に該当予定を worker へ登録（10+10+4）|確定時の completedTurns、lastTurnNumber、eventWatermark、recordedAt、住人ごとの profileId/raw/capacity/compactedThrough、job の状態・対象数・素材文字数。予定と receipts を全件照合|
|絶対250|同じモデル・試行の技術境界。ここまでの観測・イベント、負荷と空き容量を保全|予定の再登録・本文の重複採取を避ける|
|絶対500|ReadyStopped、完全 checkpoint と全公開/整理資料。変更前/後の observeCurrent を予定観測と別に保存|lastTurnNumber・住人元気/容量・記憶進捗・job一致、全3名のprofileだけが計画どおり変化、runIntent=false|
|絶対600|ReadyStopped、完全 checkpoint、累積本文・イベント・report|500を上書きせず、manifest の世代・互換ビルド・hash・境界・watermark・journal receipt を再検証|

**観測の粒度。** 短期は未整理経験、長期は現行累積要約の意味で用いる。予定観測の residents/memoryJobs と、watermark 以下の turn・usage・profile/event（モデルID・revision、処理秒、入力・出力・欠測）を合わせる。jobs 内の文字数はその job の素材量で、各住人の現在の短期総 bytes・全経験数・現 head 全文とは異なる。snapshot の抜粋や最新128 job は完全履歴に使えない。500/600では検証済み checkpoint の**コピー**の read-only 集計で resident別未整理件数、要約 bytes、経験総数を確認する。途中境界を後日推定するときは不変 source/sequence と coverage を立証できる項目のみ。25ごとの正確な短期/長期量・経験数を必須にする条件には、境界で同一 transaction の有限集約値を返す追加対応が要る。

**公開会話・行動。** 各 capturePage で scope=completedTurns、同じ固定終端・approvalRef を保ち after cursor で最後まで取得。Place 可視の正常ターンの本文、発話者、行動更新を eventId/sequence/turnId/actorId で結合し、正常沈黙は turnCommitted で確認。ターン順・物理番号・欠落・sourceCount・省略数・終端・digest を照合。500と600の共通部分は原本と digest を維持し評価表では stable ID で重複を除く。失敗/中断を沈黙に変換しない。

**記憶整理。** memoryStarted/status の全 jobId を台帳化。Committed/Superseded に PreviousSummary、順序付き Experience、可能な AfterSummary を capturePage で取得。初回に前要約がないことと欠損を区別。job/agent/sourceRevision、step の executionId、モデル/設定版、入力・出力の情報源と usageRevision、通信、elapsedMs、終了理由を結ぶ。時間の合計は観測された生成時間であり、jobの待ち/全実時間と分ける。前要約＋経験と後要約の UTF-8 bytes、後/前、必要なら同一計数方式の token 比を記す。分母0・部分・reasoning未報告は NA。失敗・未確定・Superseded の理由や生成後本文が得られない場合は状態と欠測理由を残す。

後要約は現 head または次 revision の PreviousSummary から解決される。Committed で両方失われれば sourceComplete=false。Superseded では sourceComplete=true でも AfterSummary の存在は別検査。全ページの cursor・sourceComplete・省略・job status と構造を個々に照合する。後の整理で消えるケースは500/600だけの収集で回復できない。全件を確実に保全するには確定時に有限の不変参照/差分アーカイブと再取得・重複排除が必要。現CLIの途中 pause は任意 job の自動採取を行わず、毎25ターンの累積全件再取得はページを使い尽くす。欠測を許容する探索案か、確定時保全の追加実装かを開始前に決める。[本文解決](../../crates/mederium-desktop/src/experiment/capture.rs)・[収集処理](../../scripts/experiment_harness/mederium.py)

profile は owner epoch ごとに任意採取し、許可された範囲で rotation 前に確定ファイルと digest を私有保管。診断なしでも executionUsage の elapsedMs / usage 欠測数を残す。識別可能な原文・SOUL・内部記憶・鍵・会話の抜粋を PR に転送しない。
