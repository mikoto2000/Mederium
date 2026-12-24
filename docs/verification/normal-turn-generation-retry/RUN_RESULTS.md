# Issue #216 通常観察中の生成リトライ検証

基点は `origin/main` の `f23b7bbf258a687ae2e2ebb99c8541b82bd963e5`。専用ブランチは `codex/issue-216-turn-retry`。設計 `a262abafacce8e1b234cdef8b3b9fd959e02a0d6` を取り込み、検証候補の基点を `6369824d93156600164c077032c711d660f8d9ea` に更新した。載せ直し後の設計は `7ab3ce3`。

## TDD

- Red `45719d5`（載せ直し後 `2566f5b`）。Windows Rust テストの既定スタックではスタック超過。ビルド済みテストを `RUST_MIN_STACK=33554432` で再実行し、無効な判断の初回実行だけでターンが失敗することを確認した。
- Green。2026-12-24 に現行コードの Native 合成テスト21件が通過。既存 target を再利用し、コンパイルの競合解消後にデスクトップ crate を再ビルドした。

## 独立した静的・SQL 検証

- `python scripts/check_docs.py`、`python scripts/check_product.py` は成功。
- Python の合成インメモリ SQLite で前進マイグレーション 53 件を順に適用し、再試行元ビューの参照と外部キー整合を確認。
- 実装の再試行元ビューと接続隔離 SQL を抽出し、合成行だけで分類 9 件と隔離境界 6 件を確認。2xx の形式違反・途中終了と、一過性のタイムアウト・2xx ヘッダー後の本文中断を候補とする。出所不明の `Connect`、peer 不一致、拒否、429、5xx は対象外。別実行の隔離は例外や解消の対象に含まれない。

## 対象範囲

通常観察だけが新しい一回リトライを選択する。Fresh 評価とオフライン実験は従来の限定補正を使う。#210 の形式確認は基点に未実装のため、現行の明示承認付き接続応答確認を検証対象とする。実 LLM、製品 DB、実観察は対象外。


## 受け入れ条件と実行証跡

Native 実行時の HEAD は `5b42c3fd455de6ed38f105f087a005eda58bf072`、tree は `d5f8faf505e6be1c6b3d8ce8602adcf711a3591c`。基点は `6369824d93156600164c077032c711d660f8d9ea`。対象バイナリは `target/debug/deps/mederium_desktop-f6429a86d9940562.exe`、SHA-256 は `599a34f4471f72dae168e3e10151d840d24d12cf55f315827a9dabb4d7981417`。

コード候補 `258922da939a5b7e3642c9584dbf52ef53d040e2`（tree `46e6473736c32af8c41af957bc6498dd8013b1ab`）に対する `rustc --test --emit=metadata` も終了コード0。

| 条件 | 通過した試験名 | 確認した証跡 |
| --- | --- | --- |
| AC128 | `normal_observation_retries_invalid_decision_on_a_new_execution` | 判断・発話の形式違反と途中終了、同一ターン内の新 ID、凍結済み入力と発話の抽選回数。R39/R40 の固定補正も含む。 |
| AC129 | `normal_observation_retries_transient_failures_with_unknown_usage` | 判断・発話の合成タイムアウトと、ループバックでヘッダーを受信した後の本文中断。元実行の Unknown、架空の口座精算行の不在、後続の成功を照合。 |
| AC130 | `normal_observation_accounts_for_failed_utterances_before_retry` <br> `retry_rechecks_known_unsettled_usage_and_preserves_late_accounting_by_execution` | 失敗した発話で上限に達する場合は追加送信なし。上限未満での事後計上、既知未精算の claim 拒否、元実行への後日数量の追記・冪等精算。 |
| AC131 | `normal_observation_never_sends_a_third_attempt_or_retries_http_rejection` <br> `retry_claim_rechecks_stop_sending_consent_connection_and_model_after_intent` <br> `a_retry_link_cannot_authorize_an_unrelated_hold_and_restart_closes_its_slot` | 送信直前の停止・許可失効・接続／モデル変更・予算到達、claim 後の未送信証拠、第三試行と429/503の追加送信の不在、別実行の隔離、再起動での中断。 |

### Fresh 評価と関連回帰

以下の14件が通過した。

- Fresh の開始と分離、形式違反、Unknown、予算・停止境界の5件。
  - `selected_fresh_reconfirms_and_projects_two_distinct_trials`
  - `selected_fresh_does_not_retry_a_generic_invalid_decision`
  - `selected_unknown_keeps_claim_without_retry`
  - `selected_stops_before_next_send_after_reported_overrun`
  - `selected_stop_at_the_wire_boundary_distinguishes_unsent_from_unknown`
- #221 の連続 Fresh で、Unknown 時の次試行の遮断と従来の限定補正の3件。
  - `comparison_unknown_blocks_next_trial_and_restart`
  - `comparison_does_not_handoff_a_valid_response_without_usage`
  - `comparison_decision_corrections_use_the_whole_turn_allowance_once_per_resident`
- 現行の明示承認付き応答確認を Chat Completions と Responses で通す1件。
  - `compatible_recovery_keeps_unknown_and_retries_stamina_for_both_formats`
- 従来の発話判断の限定補正と、後日精算から接続隔離を作らないことの2件。
  - `decision_correction_only_resends_affected_residents_in_the_same_turn`
  - `late_usage_correction_does_not_create_connection_isolation`
- 世界削除と再起動・隔離境界の3件。
  - `deletion_rolls_back_on_failure_and_reopen_only_sees_the_retired_id`
  - `scoped_double_delete_and_preexisting_writes_cannot_reach_a_new_world`
  - `stopped_world_deletion_keeps_app_settings_and_gives_the_next_samples_fresh_ids`

### 実行コマンド

```powershell
$env:RUST_MIN_STACK='33554432'
cargo test -p mederium-desktop --lib --locked --offline normal_observation_ -- --nocapture
$filters = @(
  'generation2::turns::retry::tests::',
  'selected_fresh_reconfirms_and_projects_two_distinct_trials',
  'selected_fresh_does_not_retry_a_generic_invalid_decision',
  'selected_unknown_keeps_claim_without_retry',
  'selected_stops_before_next_send_after_reported_overrun',
  'selected_stop_at_the_wire_boundary_distinguishes_unsent_from_unknown',
  'comparison_unknown_blocks_next_trial_and_restart',
  'comparison_does_not_handoff_a_valid_response_without_usage',
  'comparison_decision_corrections_use_the_whole_turn_allowance_once_per_resident',
  'compatible_recovery_keeps_unknown_and_retries_stamina_for_both_formats',
  'decision_correction_only_resends_affected_residents_in_the_same_turn',
  'resource_ledger::connection_holds::',
  'generation2::world_deletion_tests::'
)
& target/debug/deps/mederium_desktop-f6429a86d9940562.exe @filters --test-threads=4 --nocapture
```

- Cargo はビルド53.93秒、実行11.17秒、4件成功・失敗0、終了コード0。
- 同じバイナリの追加実行は37.97秒、17件成功・失敗0、終了コード0。
- ビルド待機中に Red 時点の別内容のバイナリで実行した比較基準3件も成功。現 HEAD の21件には含めない。
- #213 統合後の基点 `4fb07e77c4459e08364f6ff5933b4874c65090a1` に載せ直した。文書競合では #213 と #216 の記録を両方保持した。載せ直し後の実行時 HEAD は `cccace4dcd496f43675a5156831269fb7264cb4d`、tree は `e8e1082a4e4586eef5611d578e0ab5ffdb4af519`。先の実行時 HEAD から Cargo のマニフェスト・ロックファイル、`crates`、`scripts` の差分が空であることを確認し、同じバイナリの `$filters` に `normal_observation_` を加えて再実行した。46.08秒、21件成功・失敗0、終了コード0。

## 自己レビューと未確認事項

自己レビューで、例外条件は元の永続通信・隔離と新 ID のリンクだけを参照し、成功後の解消は元の Transport 一件に限ることを確認した。既存の認証・経路・peer 照合、リダイレクト拒否、HTTP クライアントの自動再送禁止を維持した。ログ・診断の変更は固定補正版と実行 ID の参照で、依存関係の追加はない。

#210 の実装との結合、DEV 診断 feature、既存データを移す試験、全ワークスペース回帰、独立レビュー、CI、PR は未確認。起動スクリプトの試行は専用 worktree の一時出力への書き込み権限と Windows の Python 文字コードで停止した。

レビュー前の push・main へのマージは行っていない。専用 worktree とローカルブランチを保持する。
