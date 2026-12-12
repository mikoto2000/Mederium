# 根拠・調査範囲

設計確定後の追加証拠は、旧基線に対する実装差分、固定バイナリSHA、3名の合成600ターン、独立集計と署名付き資源台帳。#132 の main マージ b85062f はBaselineのビルド入力に含めない。[オフライン検証](https://github.com/mikoto2000/Mederium/blob/codex/experiment-baseline-e1-e4/docs/experiment-harness-baseline/VERIFICATION.md)

**設計確定（2026-12-12）。** [採用条件と実装契約](BASELINE_DECISIONS.md)が現行の判断。以下はレビュー済み fc37f08 時点の計画・根拠で、実利用の許可は Phase 3b で別に取得する。

基点確認 2026-12-12 JST。origin/main を fetch、PR の merged 状態と base=main、merge commit、parent/祖先・レビュー済みツリーとの差分を確認。取得時の main は d919e7740997135b3b6f77bb6822d9ea05bcd9c0。54f61819adefc10b89bf232cde11305978b623c2 のツリーとの差分は空。[PR #123](https://github.com/mikoto2000/Mederium/pull/123)・[固定コミット](https://github.com/mikoto2000/Mederium/commit/d919e7740997135b3b6f77bb6822d9ea05bcd9c0)

|対象|出典・確認方法|境界|
|---|---|---|
|EH-D01〜06、レビューR1〜14|[Phase 0 決定](../experiment-harness-phase0/DECISIONS_REQUIRED.md)、[Phase 0 レビュー](../experiment-harness-phase0/REVIEW_RESPONSE.md)、[Phase 1 レビュー](../experiment-harness-phase1/REVIEW_RESPONSE.md)、[Phase 2 レビュー](../experiment-harness-phase2/REVIEW_RESPONSE.md)、[引継ぎ](../experiment-harness-phase2/HANDOVER_PHASE3.md)|採用済み共通契約、実モデルの個別許可は未発行|
|運転/料金/資源|[CLI](../experiment-harness-phase2/CLI_REFERENCE.md)、[送信](../experiment-harness-phase2/REAL_TRANSPORT.md)、[精算](../experiment-harness-phase2/BUDGET_AND_SETTLEMENT.md)、[復旧](../experiment-harness-phase2/JOURNAL_AND_RECOVERY.md)、[安全性レビュー](../experiment-harness-phase2/SECURITY_REVIEW.md)|本試行固有の上限は提案|
|600Fakeと容量|[検証報告](../experiment-harness-phase2/VERIFICATION.md)、[Fake定義](../../scripts/experiment_harness/examples/fake-600.json)、[未承認例](../../scripts/experiment_harness/examples/phase3-unapproved.json)、手元の PR #123 完了試行 report の数値と合成成果物のサイズのみ照合|captures 54件946,581 B、観測26件28,434 B、500/600 DB 7,565,312 / 8,486,912 B、外部 run.sqlite 9,293,824 B。通常利用DBの読み取り・複製なし|
|試算・観察|[既往の319ターンまでの報告](../verification/CONVERSATION_EXPERIENCE_V2.md)、[住人記憶容量の既存集計](../design/memory-capacity/DESIGN_EVALUATION.md)、[元気](../design/ENERGY_WORLD_TOKENS.md)|上記の測定が示す既存ベンチ用 p3/isolated/real-lounge の保存済みDBを mode=ro&immutable=1・query_only で照合。3名のカタログ版・本文hash・持続力、resource_effective_usage の両成分 Reported と timing の集約のみ。未承認本文やDBを出力・転記しない|
|LAN / DGX|[過去のLAN記録](../verification/phase-0/LAN_SUPPLEMENT.md)、[用途別設定](../design/PURPOSE_REASONING.md)、管理用既存資料 memory-summary-ab-2026-12-11/p2/REPORT.md と experiments/runtime-inventory.jsonl の backend/モデル/窓・試験集計を参照|2026-12-11時点の記録。GPUや推論サーバーの現在値、2台目、HTTPS、実施日の競合は未照会|
|現在の作業|開始時に git worktree list と既存checkoutの status を確認。ローカル main は取得時 origin/main に82コミット遅れ、未追跡のレビュー文書あり。住人固有容量（3e-1/3e-2等）、他モデル・Phase 0 の作業ツリーが並存|元checkout・他者の資料を変更せず、計画用worktreeのみ使用。ローカルで確認した該当名の製品workerはなし。遠隔ジョブや他ユーザーの稼働状況は未確定|
|実装照合|[進行と検証](../../scripts/experiment_harness/mederium.py)、[区間進行制御](../../scripts/experiment_harness/campaign.py)、[worker設定](../../crates/mederium-desktop/src/experiment/https.rs)、[本文](../../crates/mederium-desktop/src/experiment/capture.rs)、[artifact](../../crates/mederium-desktop/src/experiment/artifacts.rs)、[時刻](../../crates/mederium-domain/src/resources/world.rs)|費用・容量は別途仮定を明記|

公式サイト閲覧は2026-12-12 10:15頃 JST。アカウントの API・モデル一覧・実機への呼出しは行っていない。料金ページには複数tierがあるため、下記の各モデルページの標準テキスト単価と区分を一次根拠とした。3bの契約登録には当日有効な原資料を再保存し、確認者・時刻・原バイトdigestを記録する。

- mini の固定 ID・窓・速度の説明・料金・対応 endpoint/機能。[OpenAI GPT-5.4 mini](https://developers.openai.com/api/docs/models/gpt-5.4-mini)
- 代替の固定 ID・窓・長文脈の階段料金・地域加算。[OpenAI GPT-5.4](https://developers.openai.com/api/docs/models/gpt-5.4)
- Standard/地域/追加課金、reasoning を含む総出力、store オプションと組織の保持条件。[料金](https://developers.openai.com/api/docs/pricing)・[Responses](https://developers.openai.com/api/reference/python/resources/responses/methods/create)・[データ管理](https://developers.openai.com/api/docs/guides/your-data)
- 入力計数形式と無課金の根拠。[Counting tokens](https://developers.openai.com/api/docs/guides/token-counting)・[公式ヘルプ](https://help.openai.com/en/articles/4936856-understanding-and-counting-tokens)
- 代替自営モデルの公開仕様。実環境の導入・運用確認は別途。[Qwen3-32B](https://huggingface.co/Qwen/Qwen3-32B)
