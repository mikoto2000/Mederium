# 原因と影響範囲

起点は #134 のマージコミット `389b42dd8868381ba60b177f113007e43c77aaf7`。#132で通常製品がWORLDのターン数・整理割合を廃止した時に、実験CLIと合成定義が旧契約のまま残った。旧2項目を残すとPythonは通り、Native initializeの未知項目検査でInvalidInputになる。削除してdigestを更新しても旧Pythonの必須項目検査が失敗する。同じクライアントに2つの入力修正を順に適用しても両側を同時に通せない。これは #133 の計画資料や実サービスの障害とは独立して再現する。

### 修正前の14失敗・2エラー

下表の名前は `scripts/tests` の unittest メソッド名から共通の `test_` を除いたもの。すべて実workerの初期化で先に止まった。修正後は各テストが本来の境界まで進んで成功した。

| 試験 | 修正前に観測した結果・修正後に検証する事項 |
| --- | --- |
| short_handoff | 割当登録がInvalidInput。短区間の停止・切替・分岐・台帳照合 |
| missing_socket_usage_keeps_full_hold_after_reopen | prepareが失敗。usage欠落後の予約保留と再open |
| no_network_credential_rotation_and_revocation | 同上。送信を伴わない資格情報更新・失効 |
| partial_provider_usage_requires_a_statement_before_releasing_tokens | 同上。部分usageと根拠付き調停 |
| real_cli_tls_dispatch_and_confirmed_settlement | 同上。ループバックTLSと確定費用。初期評価1要求を会計に追加 |
| summary_only_reasoning_contract_over_tls | 同上。新容量を通常の会話経験で満たし、Summaryだけにeffort=none |
| summary_reasoning_violation_preserves_usage_and_previous_memory | 同上。違反候補を不採用としusageと元ヘッドを保全 |
| issuer_binding_replay_and_drain | 割当登録が失敗。署名・再生・drainの拒否条件 |
| operator_pin_primary_document_and_immutable_terms | 価格根拠の登録前に失敗。一次資料と固定条件の検査 |
| baseline_capture_recovers_a_lost_page_receipt_without_duplicate_files | 予定した異常終了点に到達せずexit 3。再取得・重複排除 |
| failed_model_change_preserves_the_first_checkpoint_and_refuses_progress | 最初の停止まで進めず。変更失敗時の保存・進行拒否 |
| mailbox_pauses_without_a_second_worker | ownerが即時終了。停止要求・単一worker |
| multiphase_worker_collection_and_stopped_fork | 初回startが失敗。イベント・成果物・checkpoint・分岐 |
| process_loss_reopens_same_trial_and_reconciles_operation | プロセス喪失を注入する前に終了。同一試行のreceipt回復 |
| monitor_process_publishes_durable_native_refusal_before_owner_runs | **error**。登録中のinitializeからHarnessError。monitor先行停止の永続化 |
| fake_budget_stops_before_a_second_dispatch | **error**。初期化エラー応答にstateがなくKeyError。最終予約による送信前停止 |

### WORLDを直した後に残る問題

- 実験用初期化は、全住人にProvisionalと固定値12,000/6,000を直接書き込んでいた。製品の移行用暫定容量を新規の実験住人にも付与し、記憶力評価の本人性・採否・利用記録を検証できなかった。DEVの直接書き込みを廃止し、停止中に製品のdraft・consent・reserve・execute・結果確定を使う。空の経験・長期記憶で開始し、既に評価済みの住人を再課金しない。未確定・Unknownを新規承認扱いにしない。
- Fake応答とTLSサーバーに記憶力評価の構造化応答が必要になった。合成応答はレベルと根拠を返し、製品が容量に変換する。失敗時には容量を採用せず、受け取ったusageを記録する。発話判断理由・会話の合成素材で短期容量に達するようにした。DBに試験用の容量・ジョブ・経験を注入しない。
- 境界観測は以前も本人の可視経験と確定ヘッドから使用量を測っていたが、容量の出所・revisionを復元できなかった。residentMemoryのobservationVersion 2に、同じ読取トランザクションから `capacity.{short,long,origin,revision,tableVersion}` を追加した。初回評価前はnullと欠測理由。空の記憶量0と区別する。通常の25ターン境界では確定容量が必須。
- 本人の可視経験について1ターンごとにUTF-8バイト数を4で割り切上げて合算する尺度、長期ヘッドのUTF-8サイズ・推定量・digest、元気、記憶revisionは引き継ぐ。整理の発動理由と選択範囲、長期容量に収める過程は旧方式と異なる。整理件数・発話率・消費量を旧試行の定数としてassertしない。
- 事後監査には、旧試行の「確定75件」「CP500で60件」「最初のjobは1ページ」という仮定も残っていた。現行試行で再現し、G2の確定job ID・イベントの出典manifest・採取結果の集合を直接比較するよう修正した。複数ページの場合も部分欠落を検出する。
- PLACE、SOUL本文、モデル切替、元気と持続力、世界の予算の意味は製品の正本に従う。目的別推論・最終予約・停止・発行元署名・期限・採取上限・元出典検査のアルゴリズムを変更する必要はなかった。イベントと公開範囲、利用量/Unknown、既存receipt、ページとcheckpointの形式も維持する。

旧製品に固定した実験と現行製品での回帰結果は別々に記録する。[固定Baselineと引き継ぎ](BASELINE_PROTECTION.md)
