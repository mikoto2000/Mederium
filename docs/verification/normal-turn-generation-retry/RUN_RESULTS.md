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

自己レビューで、例外条件は元の永続通信・隔離と新 ID のリンクだけを参照し、成功後の解消は元の Transport 一件に限ることを確認した。既存の認証・経路・peer 照合、リダイレクト拒否、HTTP クライアントの自動再送禁止を維持した。初版のログ・診断の変更は固定補正版と実行 ID の参照。追加レビュー後の依存宣言は下記に記録する。

#210 の実装との結合、DEV 診断 feature、既存データを移す試験、全ワークスペース回帰、独立レビュー、CI、PR は未確認。起動スクリプトの試行は専用 worktree の一時出力への書き込み権限と Windows の Python 文字コードで停止した。

レビュー前の push・main へのマージは行っていない。専用 worktree とローカルブランチを保持する。


## 独立レビュー指摘への修正

### AC128 ヘッダー前の切断

- Red `673eddc41c7f751cb4c2738aa7959c4bc585e27b`（tree `06132c9648afbdf31290d9f48cfc9af0e7365e7b`）。`RUST_MIN_STACK=33554432` で `cargo test -p mederium-desktop --lib --locked --offline normal_observation_retries_when_peer_closes_before_response_headers -- --nocapture`。1件が期待どおり失敗。ループバックが POST 全体を読み終え、応答ヘッダーなしで FIN を送った後、通常観察は `Transport(Connect)` で `failed` になった。
- Green `2046f4f5ef679feed886cdc3a2bc428cede4a779`（tree `4fc02c13b58b389756c7bb0443621717129ff6a9`）。同じスタック設定で `cargo test -p mederium-desktop --lib --locked --offline -- normal_observation_ request_setup_failures_remain_connect_failures --test-threads=4 --nocapture`。6件成功・失敗0、14.68秒。新しい AC128 試験では Responses の判断と Chat Completions の発話の双方で、元実行の `ConnectionInterrupted`、ヘッダー未受信、利用量 Unknown と口座精算行の不在、同一ターンでの新 ID 一回、同じ wire、正常確定を確認。新しい接続境界試験は合成 DNS エラー、TCP 接続拒否、TLS 確立中の切断を `Connect` に分類することを確認した。
- 同じバイナリ `target/debug/deps/mederium_desktop-064b12a1da6a0967.exe`（SHA-256 `5cbac2fb12e2755fbc03f6ff023d43d67bf9356c1d57ab9387ff325e151937b8`）で追加19件が成功・失敗0、39.30秒。初版の追加17件のフィルターと、`models_get_sends_no_body_and_never_follows_redirects_or_publishes_secret_echo`、`invalidated_dispatch_does_not_connect_or_resume_a_pending_read` を使用。Fresh、両 API の現行応答確認、R39/R40、別実行の隔離、再起動・予算・停止を再確認した。429/503 の回帰は Green の通常観察テストに含む。

reqwest 0.13.5 の原因チェーンを Hyper 1.13.0 の公開エラー型で判定する。このバージョンは既存の lock と reqwest の接続処理で使用済みで、ライセンスは MIT。既に選択されている `client`・`http1` feature を直接宣言した。依存パッケージの追加・更新はない。`cargo tree -p mederium-desktop --locked --offline -i hyper --depth 2` で同じバージョンを照合した。従来の `ConnectionInterrupted` と既存の SQL 判定を再利用し、通信失敗の種類以外の再試行ゲートは変更していない。

### R44 の隔離と空発話

後続結果の成功と必要な既知精算を確認し、同一ターンで設定・許可・停止状態の再検証を通過した後、元の一過性 `Transport` 一件の解消を記録する。元の Unknown と他の隔離を保持し、残りの通常送信は既存の承認と予算に従う。成功後も手動応答確認を必須にする案は、同じ接続で残りの判断が必要なターンを止め、AC128〜129 の継続契約を変えるため、利用者判断を要する。R44 の既存実装の範囲を[設計](../../design/NORMAL_TURN_GENERATION_RETRY.md)・[要件](../../product/REQUIREMENTS.md)・[未決事項](../../product/OPEN_ISSUES.md)に揃えた。空本文は当該実行の失敗とし、進行中の通常観察だけが同じ話者の新 ID で一度再生成できる。


### IMP-099 の統合準備と再実行

公開済みの #242 の IMP-098 を維持し、未統合だった #216 の仮番号に未使用の IMP-099 を採番した。#222 と #216 の未決事項を両方保持し、基点 `55508ab66ab0ebd468590785628230d58b7742b2` に載せ直した。同じ基点に載せ直したレビュー修正前の比較点は `1ef025a770c6de9b70fa800549231dff255600e1`。

再実行の HEAD は `bd72211cf4b3ab51dc2a60cb77df3353d59e77ac`、tree は `ae45ec26b1647f73796f2a02be2df068f106529d`。Cargo で再構築したテストバイナリの SHA-256 は `f91cb2e3a37813676bcccba28c6bcdcb60f29424db156fbc49d6d5fbb16401ce`。

- 4スレッドでの初回再実行では `comparison_decision_corrections_use_the_whole_turn_allowance_once_per_resident` が40秒の期限に達し、一時ファイルの削除でも Windows の共有違反が発生してプロセスが中断した。
- 同じバイナリで当該試験を単独再実行し、1件成功・失敗0、27.92秒、終了コード0。続けて対象25件を1スレッドで実行し、25件成功・失敗0、124.62秒、終了コード0。試験結果またはタイムアウト閾値を変更せず再検証した。

```powershell
$env:RUST_MIN_STACK='33554432'
$filters = @(
  'normal_observation_',
  'request_setup_failures_remain_connect_failures',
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
  'generation2::world_deletion_tests::',
  'models_get_sends_no_body_and_never_follows_redirects_or_publishes_secret_echo',
  'invalidated_dispatch_does_not_connect_or_resume_a_pending_read'
)
& target/debug/deps/mederium_desktop-064b12a1da6a0967.exe @filters --test-threads=1 --nocapture
```

文書検査、製品境界検査、台帳検査器の回帰12件、Rust 整形、差分検査も通過。選択した基点より後の main 更新、#210 との結合、DEV feature、既存の製品データを使う移行と全ワークスペース回帰は未確認。独立再レビューを待つため push・PR 作成・マージは保留。


## 本人決定と #210 の結合待ち

2026-12-24 23:16:44 JST、本人は「成功後は次のターンも通常継続（おすすめ）」を選択した。後続の有効応答と必要な既知精算を保存し、同一ターンが進行中で設定・許可・停止条件を再検証できた時点で、元実行の一過性 `Transport` 一件の解消を記録する。次のターンと、再起動後に明示開始したターンは通常の許可・認証・予算・停止条件に従う。元実行の Unknown と別実行の隔離を保持し、Unknown を 0 に確定しない。再起動は自動送信の契機にならない。仕様の適用範囲は [R44](../../product/REQUIREMENTS.md#r44) と[設計](../../design/NORMAL_TURN_GENERATION_RETRY.md)に反映した。

現行の明示応答確認は Chat Completions と Responses の両方を合成検証する。#210 の専用形式確認の結合は基点に未実装のため未確認。同 Issue の統合後、形式確認の利用量が Unknown の場合に停止することと、通常観察の一回再生成で既存の応答形式から切り替わらないことを追加で結合検証する。

## 本人決定の反映後に行った合成回帰

検証基点は #212・#218・#244・#211 を含む main `dd19a5081eb5f734605c798c167b779d788e67b6`。最終の実行時 HEAD は `16d22f283513afeb73a8a530f833ac3c1456414e`、tree は `9483469661bc038a36dd2b0ef5811af52dc638df`。Windows 上で差し替えた通信・時計・乱数と一時 SQLite を使用した。実 LLM、実観察、利用者の DB は使用していない。

| 対象 | 結果 |
| --- | --- |
| AC128〜131 と関連 Native | 独立再レビューと同じ25件が成功。通常観察の形式違反・本文中断・ヘッダー前の切断・タイムアウト、R39/R40 の一枠、既知精算・Unknown、再送拒否条件、Fresh と現行の両形式の応答確認を含む。 |
| 次ターンと再起動 | `successful_retry_allows_the_next_turn_and_explicit_start_after_restart` が成功。既知精算前には元の隔離を解消できず、精算後は元の一過性の隔離を解消できる。次ターンの準備、再オープン時の `Paused` と元 Unknown、明示開始後のターン準備、起動・準備時の追加送信 claim なしを確認した。 |
| 履歴付き v52→v53 | `schema_53_preserves_existing_turn_corrections_unknown_usage_and_connection_holds` が成功。R39 型の旧補正リンク、既知の世界・元気精算、別実行の Unknown と隔離を保持し、旧補正済み実行の新しい再生成枠の重複を拒否する。SQLite 外部キーの整合性を確認した。 |
| Rust 全 workspace | 590件成功、失敗0件、既定除外28件、終了コード0。対象 Native 25件と履歴・再起動の試験を含む。 |
| 診断 DEV | 17件成功、失敗0件、補助入口1件は既定除外、終了コード0。診断の有効・無効・書き込み失敗、予算・明示停止、通常観察の一回再生成、移行と再起動を含む。 |
| 起動・登録評価 DEV | 7件成功、失敗0件、終了コード0。#212 の起動、#211 の登録評価の組合せ・利用量 Unknown と未精算での停止を合成確認した。 |
| UI と静的検査 | `npm run build` と `npm test` 成功（58件、失敗0件）。文書・製品境界・Rust 整形・差分検査も成功。 |

先行の全 workspace 実行では `sqlite_body_updates_survive_reopening` と `obsolete_approvals_are_archived_outside_active_storage` が `Storage` で失敗した。既存の旧スキーマ再現 fixture が v53 のオブジェクトを残していたため、v52 の巻き戻しより先に v53 の view・trigger・table を外すよう修正した。最終の全 workspace 再実行では両件とも成功した。


#211 統合前の基点 `1fd78d56550e3dee5a256184400114d081297d05` では全 workspace 590件、診断 DEV 17件が成功した。#211 を取り込んだ直後は、分割されたモデル送信準備に再生成の元実行コンテキストが渡らず `E0425` でコンパイルが停止した。`16d22f2` で通常観察の文脈を明示的に渡し、登録評価の準備には通常の接続ゲートを適用した。

```powershell
$env:RUST_MIN_STACK='33554432'
cargo test --workspace --locked --offline --no-fail-fast -- --test-threads=1
cargo test -p mederium-desktop --lib --features diagnostic-dev,custom-protocol,tauri/test --locked --offline -- startup_lifecycle_ --test-threads=1
$filters = @(
  'current_native_trace_on_off_and_actual_writer_failure_preserve_results_accounts_rng_and_clock',
  'current_native_model_revision_budget_dormant_renewal_and_explicit_stop_keep_distinct_state',
  'resource_diagnostic_tests::', 'normal_observation_',
  'successful_retry_allows_the_next_turn_and_explicit_start_after_restart', 'schema_53'
)
& target/debug/deps/mederium_desktop-a5f1a0694c967bfc.exe @filters --test-threads=1
npm run build
npm test
```

#210 の形式確認はこの基点に含まれない。統合後に合成応答で Unknown 時の停止と通常観察の再生成時に形式を切り替えないことを検証する。今回の差分の独立再確認、PR・CI、main 統合と統合後回帰は残作業。

## #210 統合後の結合検証

主ブランチ `dd19a5081eb5f734605c798c167b779d788e67b6` を共通基点として、独立再レビュー済みの #216 `53d478a33f5b61ffdbbdbeab13d308b3f3c98982` と #210 `9cf69804cec5a17683b67c87de89af7bb8a0f86d` を一時作業ツリーで結合した。`OPEN_ISSUES` の両節を保持した。実行時 HEAD は `7cbef653c2ccf758c3465f57109c2a8e859b3a47`、tree は `e19a0384d703358bed72b943233ceaab3c63be9c`。

| 結合確認 | 合成回帰の結果 |
| --- | --- |
| #210 の形式確認 | `format_check_stops_on_unknown_overrun_transport_or_unproven_rejection` など9件。Responses が受理された場合と、型付き非対応を返した場合の両方で、利用量が Unknown なら初回送信で停止する。Chat Completions へ切り替えず、候補を作らず、ConnectionTest の留保を維持する。 |
| #216 の通常観察 | `normal_observation_retries_invalid_decision_on_a_new_execution`、`normal_observation_retries_transient_failures_with_unknown_usage`、`normal_observation_retries_when_peer_closes_before_response_headers` など。Chat Completions と Responses の双方で失敗元と同じ形式のエンドポイントを使用し、新 ID と凍結入力を照合した。429/503 の送信拒否、Fresh の停止条件、既存の明示応答確認も通過した。 |
| 登録評価・会計・再起動 | 診断 DEV の起動・登録評価と IPC 境界、通常観察成功後の次ターンと明示開始、既存履歴付き v52→v53 を確認した。統合テストは `generation2_recovery` 5件、`resource_execution_storage` 41件、`resource_registration` 2件が成功した。 |

`cargo test --lib` の `diagnostic-dev,custom-protocol,tauri/test` 付き関連フィルターは45件、同じ feature の3統合テストは48件、`npm test` は58件成功した。失敗0件。`npm run build`、文書・製品境界・整形・差分検査も通過した。

[PR #248](https://github.com/mikoto2000/Mederium/pull/248) で #210 が統合された main `469bd3e54e16d4189e0e9072773431a725723ba9` の tree は検証した #210 候補と同一だった。#216 は統合確定後にこの main へ載せ直した。記録追記前の PR 候補 `d800621a2d2814db049f6c327b49ba3b951029fa` と一時候補のファイル差分は `OPEN_ISSUES` の節順と空行に限られる。実 LLM、実観察、利用者 DB、結合後の全 workspace 回帰、ブラウザー E2E、リモート CI は今回の確認に含まれない。
