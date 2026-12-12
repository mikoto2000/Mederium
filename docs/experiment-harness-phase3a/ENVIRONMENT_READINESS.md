# 接続と実環境の適合性

**設計確定（2026-12-12）。** [採用条件と実装契約](BASELINE_DECISIONS.md)が現行の判断。以下はレビュー済み fc37f08 時点の計画・根拠で、実利用の許可は Phase 3b で別に取得する。

実験workerの用途設定と署名付き監視は隔離環境で検証する。707eのTLS、モデル配備、usage、発行元のqueue/in-flight観測およびdrain証明は未確認。既設TLSを優先し、必要時には同一ホストで固定upstreamへのTLS終端を管理者に準備してもらう。

2026-12-12 時点。公開資料と保存済み記録の読み取りに限定した。707e の12月11日の inventory は TensorFold、CUDA、port 8888、モデルと窓を記録。以前の LAN 試験は HTTP/認証なし・自己管理で、架空入力のみ対象。過去の認証・用途許可は本実験に継承しない。実際の listener、DNS、証明書、経路、現行モデル、稼働ジョブ、同時使用可否は管理者確認待ち。もう一台の DGX も同じ確認を要する。[過去の環境とモデル](MODEL_SELECTION.md)

|案|必要な構成・運用|判断|
|---|---|---|
|A 既設 HTTPS|管理者が提供する URL、固定候補 IP:port・interface、DNS と SAN、信頼鎖、認証方式。非 stream Responses と usage が同じモデルから返ることを仕様で確認|最優先。存在を確認できていない|
|B 管理下の HTTPS リバースプロキシ|同じ推論ホストで TLS 終端し、固定 loopback の既存 upstream のみへ中継。受信側を実験端末に制限。別機への平文転送は本案の範囲外|現記録の HTTP 経路に適す。構築・管理者承認は将来工程|
|C worker 追加対応|TLS以外で残る DTO/adapter・用途別設定、観測不足を別途レビュー。HTTP例外や証明書検証省略は導入しない|HTTPSだけで解決したとみなさない|

B の構成案は実験専用 FQDN/port、SAN付きサーバー証明書と組織CA（必要時 routePolicy.caPem は公開証明書のみ）、秘密鍵はプロキシ運用者専用。CONNECT/任意 upstream、system proxy、リダイレクト、自動 retry、外部 fallback、本文ログ、キャッシュ、body書換えを禁止。必要な POST の `/v1/responses` のみに限定。公式の exact 入力計数をローカルへ偽装しない。専用 bearer が必要な場合は OS の実験名前空間から取り、upstreamへ不要な資格情報を渡さない。転送・証明書更新・IP変更時は停止して route revision と証拠を再承認。1 MiB 以下の有限本文、非 stream、キャンセル・タイムアウト後の drain、TLS hostname/peer一致、反復送信なしを受入条件とする。

公式経路ではプロジェクトと `https://api.openai.com/v1`、モデル、制限、routePolicy の IP リスト・期限を固定。DNS変化は再承認、宛先入替による継続不可。PinnedTransport は OS 観測、接続先、TLS検証と最終 dispatch 直前の有限予約を束縛する。固定接続テストの成功だけでは Summary・usage・モデル品質・外部料金を証明できない。[実送信境界](../experiment-harness-phase2/REAL_TRANSPORT.md)

**確認が必要な差分。** 707e のベンチは SSE/500秒・50,000出力希望、worker は store=false/stream=false で登録済み設定がなければ総120秒、body idle 30秒・最大応答1 MiB。生成タイムアウトや reasoning を実験の HTTPS DTO で調整する項目はない。非 stream で長時間ヘッダー/本文を待つとどうなるか、当該モード・制限での既存管理記録を取得する。旧ラウンジの当該三名の generation timing は整理46件中33件が120秒超（中央値166.95秒）。成功だけを選んだ分布ではなく、timeout・共有・既定推論等を含む。したがって現在の制限での全件成功は前提にできない。現モデル用の none、課金総出力、usage の両成分、対応するコンテキスト上限と過去ベンチの実効設定を対照する。設定が必須で現 worker が表現できなければ C。プロキシで SSE の変換・reasoning 挿入や再送を行う案は対象外。[worker 設定](../../crates/mederium-desktop/src/experiment/https.rs)・[生成経路](../../crates/mederium-desktop/src/resource_gateway.rs)

送信対象は用途ごとに許可する。判断は world/place/SOUL・参加者・現在行動・記憶・経験、発話は ownDecision 等、整理は本人の ownMemorySource、計数には同じ私的入力が届き得る。実 wire の全 top-level キーと用途（Stamina/Decision/Utterance/Summary と該当 Count:…）をレビューし、対象範囲が狭い場合は送信前拒否。Responses の store=false と提供者の不正利用監視・組織別保持契約は別に判断。通常データ・本物のキーを資料に含めない。[データ管理](https://developers.openai.com/api/docs/guides/your-data)
