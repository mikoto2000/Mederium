# 資源の割当・監視

**設計確定（2026-12-12）。** [採用条件と実装契約](BASELINE_DECISIONS.md)が現行の判断。以下はレビュー済み fc37f08 時点の計画・根拠で、実利用の許可は Phase 3b で別に取得する。

採用は monitored-shared。監視間隔60秒、観測TTL 180秒、利用権6時間、更新開始は失効60分前まで。発行元が署名した観測・更新・drainを独立監視CLIが台帳に反映する。オペレーターの夜間手入力は不要。実際の発行元・負荷の取得手段・夜間当番とOS権限の設定はPhase 3bで確認する。

|モード|成立に必要な証拠|本試行での利点と制約|
|---|---|---|
|exclusive|dedicated-enforced、非協調クライアントも含め排除できる予約/スケジューラの一次証拠|競合を除けるが、既存ベンチマークと同時使用不可。台帳に行がないことだけでは発行不可|
|monitored-shared|shared-authorized、監視・欠測条件・共有許可|推奨。品質中心の長期観察に合う。処理時間・timeout は共有負荷とともに解釈|
|unrestricted|unrestricted-authorized、発行元の明示許可、既存排他を尊重|運用は軽いが既存利用との競合・欠測を説明しにくい|

現行 validator は全 grant の mode を plan.resources.mode と一致させる。クラウドも monitored-shared を選び、OpenAI 全体ではなく専用 project の rate limit・quota の競合範囲を管理する。サーバー事業者内部の負荷は観測不能。ローカルは同じGPU/ホスト/バックエンドの queue、メモリ・同時実行枠を共有する全クライアントを対象にする。キー例 `openai-project-simulation`、`gx10-707e-gpu`、`gx10-707e-inference` は候補。実機ID・他名/別ポートの同一資源を管理者が照合し、既存予約と同じキー体系にする。

|ライフサイクル|運用案|
|---|---|
|発行|クラウドは project 管理者、707eは DGX 管理者。experiment・trial・route・キー・allocation・lease UUID・validUntilMs・競合可否を記した UTF-8 原資料。正規 terms digest と原バイト SHA-256 を別に確認|
|有効期間|6時間を候補、期限の60分前までに発行元が再確認・renew。区間1/2は同一プロバイダーでも別 grant、前区間の drain 後に次の割当。48時間の実験期限より先の送信は不可|
|観測|既存の読取専用 host/GPU/queue/benchmark 実行台帳・管理者の運転記録、OpenAI project の quota/429/共有予定。秘密・本文を含まない利用状況、待ち時間、競合同時刻、送信先別の実績を採る。管理者の許可された監視手段と時刻同期が前提|
|鮮度|60秒ごとに採取し3分間だけ current を有効にする案。観測の observed_ms / valid_until_ms と competition を発行側が記録し observe で更新。欠落は missing + reason、allowMonitoringGap=false。次回予約拒否。イベントの時刻と結合し競合あり/なし/不明を別集計|
|競合時|共用許可範囲かつ監視正常なら記録して継続。排他予約、負荷逸脱、監視期限切れ、owner喪失は停止。既存ベンチは本台帳へ参加する前提を置かず、発行側の予約表＋実利用で確認。他ジョブの停止・再起動は行わない|
|解放|外部の当該実験の in-flight/queue がゼロ、ログ/事業者明細と最後の execution・時刻が対応する drain 証拠を発行元から取得。単なるクライアント timeout を終了証拠にしない。通常 release、失効・owner-lost は未決保留の照合後 reconcile-release。expectedRevision と同じ operation ID の冪等性を維持|

Python の owner が進行する。issuer 側の既存監視運用が、署名相当の承認された原資料と毎回の terms digest を供給できることが必要。ハーネス自体は GPU の監視値を採集せず、共有時刻を自動更新しない。夜間に当番または管理者側の独立した既設収集/更新手段がない場合、短時間で失効するので開始を保留する。監視操作の経路は既存の allocation-update を使う。[操作例](RUNBOOK.md)・[Phase 2 契約](../experiment-harness-phase2/REAL_TRANSPORT.md)
