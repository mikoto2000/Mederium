# P3 受入条件と P3 試験6件の対応整理

状態: PASS（承認済み試作範囲の P3 受入条件を満たした）。正式な B2 受入、保証 4・5 の成立、main 統合、4-C 以降への着手を意味しない。

## 1. 今回の実行結果（正式な最新の検証結果）

実行: 2026-12-21（JST）、Windows 11 / PowerShell 5.1、`RUST_MIN_STACK=8388608`。

| コマンド | 結果 |
| --- | --- |
| `cargo test -p mederium-desktop --features experiment-dev --lib prototype` | 20 passed / 0 failed（P1 5件 + P2 8件 + P3 6件 + research_store 1件、344 filtered） |
| `cargo test -p mederium-desktop --features experiment-dev --test experiment_worker` | 15 passed / 0 failed（52.37s） |
| `cargo test -p mederium-desktop --test generation2_turn` | 9 passed / 0 failed |
| `cargo test -p mederium-engine` | 11 passed / 0 failed（`tests/random.rs` 2件、`tests/resource_turn.rs` 9件） |

- 警告は dead_code 2件のみ（`generation2.rs` の `prototype_native_scene` 未使用、`tests/support/resource_tls.rs` の未使用ヘルパー）。試験結果への影響はない。
- 過去記録の食い違いは履歴として残し、原因は未確定のまま断定しない。

## 2. P3 受入条件と 6 件の P3 試験の対応

| P3 受入条件 | 対応試験 | 確認できた内容 |
| --- | --- | --- |
| 最低2つの正常確定ターンで、前ターンの経験・活動・元気が次入力へ反映される。初期値の使い回しを負例にする。 | `p3_two_confirmed_turns_use_updated_state_for_the_next_input`, `p3_committed_state_rereads_from_canonical_bytes_and_drives_turn_two` | 2ターンとも `Spoken` で確定し、coordinate・clock・random・活動・元気・本人経験・公開履歴が更新された。第2ターンの入力に新しい活動、`合成更新:` の本人経験、第1ターンの公開発話が反映され、`energy_before` も変化した。初期状態のままの次回入力は第1ターンと一致し第2ターンとは不一致（初期値使い回しの負例）。確定後、canonical bytes から復元した状態でも次ターン入力とレポートが一致した。 |
| P2 で更新した研究用状態を第2ターン以降の唯一の参照先とする。 | 上記、`p3_injected_failures_stop_without_progress_and_preserve_prior_commit` | `TrialState` は `self.seed` のみから `effective_from_state` / `project_scene` を構成し、初期状態を直接参照しない。 |
| H1 の既存容量と通常／圧迫の整理要否へ接続候補を検証。 | `p3_h1_capacity_pressure_and_revision_reuse_existing_rules`, `p3_memory_capacity_exhaustion_blocks_progress_and_keeps_state` | 既存 `input` / `materialize` / `read` の往復、容量不足の `MemoryCapacityExceeded`、through 外候補の `Storage`、不正評価の `InvalidInput`、`MemoryJob` の `is_h1` / `requires_pressure_target` / `check_summary_revision`、短記憶容量超過で `MemoryCapacityExceeded` となり状態不変であることを確認した。 |
| 合成試行内で欠測・revision 不一致・失敗を注入。 | `p3_missing_state_and_revision_mismatch_are_rejected_without_progress`, `p3_injected_failures_stop_without_progress_and_preserve_prior_commit` | 住人欠測、contract revision 不一致、`memory_revision > coordinate`、不正 desire、合成応答の欠測、容量超過の元気要求、世界予算枯渇、不正発話、中断、短記憶容量超過を注入し、いずれも新規確定なし・snapshot 不変を確認した。 |
| 整理必須、未確定根拠、不正出力、想定外処理は新規正常進捗なし。 | 上記 | 整理必須は既存 `requires_pressure_target` と容量超過で確認。未確定根拠は through 外候補の再読取り拒否。不正出力は ratings / decision の拒否。想定外は応答欠測・元気容量超過・予算枯渇などで `Err` かつ未確定。 |
| 失敗前に確定した成果と、保持すべき合成根拠は維持する。 | `p3_injected_failures_stop_without_progress_and_preserve_prior_commit` | 第1ターン確定後の snapshot を baseline とし、全失敗後も seed・coordinate・confirmed_turns・committed_len・budget が一致した。その後、正常な第2ターンへ進めることを確認した。 |
| 中断点は状態変更前・確定直前・確定後の再読取りを含む。 | 上記、`p3_committed_state_rereads_from_canonical_bytes_and_drives_turn_two` | 状態変更前（prepare の検証・予算失敗）、確定直前（InvalidUtterance / Interrupted では commit されない）、確定後（canonical bytes 再読取り → restore → validate → effective / project）を確認した。 |

## 3. 実装した P3 harness の境界

- `prototype_p3.rs` の `TrialState` は、研究 `State`、隔離 in-memory の `TokenBudget` 状態、確定ターン記録だけを保持する。正規ストア・台帳・実際の token 精算は持たない。
- `prepare_trial_turn` は研究状態を既存 `research_seed::prototype_validate` で検証してから、`effective_from_state` / `project_scene` で既存 `Scene` を作り、P2 の `run_turn_with_budget_evidence` を呼ぶ。
- `commit_trial_turn` は `Spoken` / `Silent` の確定時だけ `apply_confirmed` を呼び、研究 `State` の coordinate・clock・random・活動・元気・本人経験・公開履歴を更新する。確定失敗時は `self.seed` を書き換えない。
- `apply_confirmed` は更新後に既存の研究 seed 検証、`effective_from_state`、`project_scene` を再実行し、確定後の再読取りとして扱う。
- H1 接続の probe は `memory::h1::prototype_probe::round_trip`（既存 `input` / `materialize` / `read` を呼ぶ）と `memory::prototype_probe::job`（既存 `MemoryJob` の `is_h1` / `requires_pressure_target` / `require_current_summary_revision` を呼ぶ）だけで、候補・根拠・checksum・revision・整理要否のヒューリスティックを再実装していない。
- P2 の合成状態ヘルパー `two_agent_state()` にあった第2住人の長記憶 source 所有の不整合を、試験用の追加 source で修正した。既存の可視本文・経験順・比較結果は変えていない。

## 4. 未検証・限界

- `MemoryJob::require_pressure_target_in` の SQLite トランザクション経路（既存 DB・pressure target を使用する部分）は実行していない。確認したのは整理要否を決める既存の純粋判定 `requires_pressure_target()` と `check_summary_revision()` までである。正規台帳や架空 job は作っていない。
- P3 の状態更新は in-memory の研究 `State` と `TokenBudget` に限る。Native の予約・精算・復旧・永続化・再起動を挟む等価性（保証4）は確認しておらず、世界予算の hold も精算せずに累積する合成状態である。
- 中断注入は harness の状態変更前・commit 直前・commit 後の再読取りを対象とし、SQLite の原子性・プロセスクラッシュ・電源断からの復旧は注入していない。
- 実モデル・実環境の等価性（保証5）は対象外。
- `apply_confirmed` は研究試行用の合成状態更新であり、Native の `normal_commit_in` を共有していない。製品規則の複製は確認範囲では見当たらないが、Native 確定処理との整合維持は今後の課題である。
- `prototype_native_scene` は未使用のままで、dead_code 警告が残る。P2/P3 の比較には使っていない。

## 5. 現在の判定

**PASS（承認済み試作範囲の P3 受入条件を満たした）**。正式な B2 受入、保証 4・5、main 統合、4-C 以降への着手承認を意味しない。試作全体の整理は `PROTOTYPE_REPORT.md` を参照。
