# Phase 3a — さんばか600正常ターン実験の計画

**設計確定（2026-12-12）。** [採用条件と実装契約](BASELINE_DECISIONS.md)が現行の判断。以下はレビュー済み fc37f08 時点の計画・根拠で、実利用の許可は Phase 3b で別に取得する。

**設計確定 PASS、E1〜E4のオフライン実装検証 PASS、実験開始 NOT READY。** D01〜D17 の採用値、差分採取後の容量、署名付き利用権、実験開始前の承認は [確定条件](BASELINE_DECISIONS.md) と [実装後の運転手順](BASELINE_RUNBOOK.md) にまとめた。[PR #134](https://github.com/mikoto2000/Mederium/pull/134) の実験用ビルドで合成3名・600正常ターンを完走した。75件の確定ジョブ、27観測、2 checkpointを照合し、両区間の利用権を解放した。実環境の送信・課金・実接続は各0件。[ビルドと検証結果](https://github.com/mikoto2000/Mederium/blob/codex/experiment-baseline-e1-e4/docs/experiment-harness-baseline/VERIFICATION.md)

## 計画レビュー時の根拠

**計画策定は PASS。** 基準製品 d919e77 で、さんばか3名を空の記憶・経験から動かす探索的な単一試行を提案する。前半500は OpenAI、後半100は707e。既存資料の照合で定義の有力な出典、現行 worker で再現できない条件、後半の採取・タイムアウトのリスクを特定した。利用者には [判断台帳](DECISIONS_REQUIRED.md) の具体条件をレビューしていただきたい。

|区分|今回の結論・資料|
|---|---|
|シナリオ|[設定・定義・過去比較](EXPERIMENT_PLAN.md)。旧「いつもの日常／ラウンジ」の定義・3人のSOULの参照hashを同定。再利用・送信許諾は保留|
|モデル・経路|[モデル選定](MODEL_SELECTION.md)・[実環境](ENVIRONMENT_READINESS.md)。mini固定版、707e DeepSeek候補。既知の707e経路はHTTP。TLS化だけでは整理専用非推論設定を再現できない|
|金額・時間|[費用・所要時間](COST_ESTIMATION.md)。OpenAI 500ターン $7.49 / $26.58 / $51.57。全試行の上限候補 $65・90M token・5,000要求・48h。所要約31–41h。各操作24h上限に合わせ、同じモデルのまま250で区切る|
|運転|[資源](RESOURCE_PLAN.md)・[承認後の手順](RUNBOOK.md)。全区間 monitored-shared、監視欠測で停止。独立したPython ownerが進行し、管理者がmonitor/lease更新、境界で運用者が確認|
|証拠|[観測](OBSERVATION_PLAN.md)・[容量](ARTIFACT_CAPACITY.md)。定期24、切替比較2、完全checkpoint2。全期間の公開本文・全確定jobを狙う。標準153ページ、高ストレス401ページで上限256を超える|
|評価|[事前採点計画](EVALUATION_PLAN.md)。全件集計と固定窓の人手採点。人格・会話・記憶の品質、切替後の連続性、基盤の成功を独立判定|
|可否と根拠|[A/B/C分類・修正範囲](BLOCKERS.md)・[根拠一覧](SOURCES.md)。開始条件・部分欠測の取り扱いは実験開始前に決定する|

### 定義案と検証

[未承認の実験定義](proposal-unapproved.json) は Phase 2 v1 の未承認例に倣った提案。科学上の区間は500と600、CLIの操作境界は250/500/600。製品版・私的定義出典・評価計画は提案の補助情報、実行用の厳格な setup のキーではない。[確定手順](RUNBOOK.md)で新たにDTOと根拠を組み立てる。実行時スキーマは詳細な評価尺度・保持日数・発行元の監視収集・用途別reasoningを表現しない。

リポジトリ直下からのオフライン再確認用コマンド。

```powershell
python -B -m scripts.experiment_harness validate docs/experiment-harness-phase3a/proposal-unapproved.json
python -B docs/experiment-harness-phase3a/check_proposal.py
python -B docs/experiment-harness-phase3a/estimate.py
python -B -m scripts.experiment_harness validate scripts/experiment_harness/examples/fake-600.json
python -B scripts/check_docs.py
```

提案の validate は想定どおり終了3 / ExternalUseDisabled。mode だけ https に書き換えたものも終了3 / InvalidDefinition。構造検査と匿名3住人・2モデル・3区間の合成HTTPS定義は validate 終了0、予定観測24＋2とcheckpoint2を確認。合成データで上限案の料金式も検査し、1回上限を1マイクロドル下げたときは InvalidPricing。既存 Fake 定義の validate と HTTPS 定義単体テストも成功。文書検査は302ファイルで PASS。合成値は OS 一時領域のみ、検査は validate に限定。費用・時間・容量の三ケースは同梱スクリプトで再現できる。モデルの配備・送信契約・請求上界・実機 performance の検証は3b以降の承認事項。

**安全性と変更範囲。** 関連する EH-D01〜06、R1〜14 は既存の設計と受入証跡を参照。製品・スキーマ・安全制御・依存関係の変更は0件。Python標準ライブラリのみ。通常DBの変更/複製、実workerの準備、資格情報の取得、サーバーの操作は行っていない。Gitの対象は計画、保護されたJSON、オフライン計算・検証。**実LLM・有料API・実計数・モデル一覧・接続確認はいずれも0件。** Phase 3bは条件承認と環境準備、3cは実行、3dは評価。次の段階へ移るには個別の依頼と実行許可が必要。
