# 旧Memory試験の現行G2保護への対応

R29〜32/AC77〜94、IMP-043/026/031。旧memory_storage.rsの26試験はMock scalar/旧住人金額・回数口座の仕様を含む。通常の生成/計数/精算は現行resource worker/recovery/ledgerが所有し、generic Memory planner・原文coverage・head CASは引き続き使う。

旧ファイルの名前は下表と削除前Git履歴で保全する。件数の減少を合格扱いせず、金額専用assertを新製品へ戻さない。SQLで作る100turn履歴やNoModelWorkは保存/非通信の境界fixtureであり、C5の500正常ターンへ数えない。

| 旧試験 | 現行の保護/試験 |
|---|---|
| `lost_selected_attempt_requires_explicit_recovery_after_reopen` | generation2の再起動時Paused/送信復旧、resource_recoveryの新ID・旧Unknown保持、PR53の実DB head失敗/reopen |
| `hundred_turn_snapshot_selects_twenty_without_deleting_or_leaking` | 新planner_contractsの100→20 snapshot・他住人非公開・原文100保持 |
| `below_threshold_needs_no_job_but_token_pressure_can_select_early` | 新planner_contractsの閾値未満/pressure、生成/計数/世界消費なし |
| `oversized_background_without_compressible_memory_is_a_visible_configuration_block` | resource_gatewayのlocal_resource_tls_pressureとsource fit、本文の切捨て/元Memory以外の圧縮を禁止 |
| `accepted_staging_commits_one_head_and_never_reinjects_old_raw` | resource_runner finite_workersとPR53 head失敗/reopen/activeMemory二重注入なし |
| `explicit_new_attempt_excludes_late_old_text_but_preserves_both_fees` | resource_recoveryのold Unknown保持・finite_recoveryの承認head限定。旧feeは世界/Eの独立精算へ置換 |
| `missing_or_reordered_source_coverage_cannot_become_active` | PR53 coverage unitの全原文/順序/重複/UTF8/hash検査 |
| `intermediate_provenance_merges_cover_all_originals_in_order` | PR53 provenance DAGの正常中間要約と不正generation/ordinal/depth/cycle、finite recoveryのstaging保全 |
| `failure_in_last_commit_rolls_back_head_but_retains_accepted_staging` | PR53 head書込失敗後の原文/Accepted stage/精算保全と実DB reopen |
| `received_candidate_survives_crash_without_a_second_generation` | finite recoveryの受信candidate中断・Known後処理だけの再利用、PR53 head reopen |
| `durable_frontier_split_and_stage_replacement_use_revision_cas` | 新planner_contractsのsplit revision CAS/Prepared後の書換拒否。stage adoptionはcurrent finite_workers |
| `measurement_wait_preserves_received_candidate_but_no_progress_requires_new_attempt` | finite recoveryのKnown candidate後処理/追加生成なし、finite metadata cap。失敗分類と候補保全は同じshared plannerを保持 |
| `generic_memory_runner_commits_subjective_summary_with_one_billed_generation` | current resource_runner finite_workersが同じgeneric plannerから主観要約/両headを確定 |
| `runner_rejects_stale_agent_configuration_before_any_model_operation` | 新planner_contractsで住人変更後のモデル操作前Conflict/原文保全 |
| `changed_place_fences_the_old_job_without_erasing_history` | 新planner_contractsで場変更後のモデル操作前Conflict/原文保全 |
| `runner_advances_empty_interrupted_turns_without_generation` | 新planner_contractsで完了済み無経験turnを計数/生成/精算なしにhead更新 |
| `runner_resumes_received_body_after_count_budget_wait_without_regeneration` | finite recoveryのKnown受信bodyの後処理のみ再開・Unknown candidate不採用 |
| `runner_splits_context_then_merges_but_never_renews_exhausted_step_cap` | current finite recovery generation/metadata capとdomain memory_rulesのturn grouping/Unicode split/finite limits |
| `known_unsent_budget_wait_reuses_only_the_unused_attempt_after_grant` | current all_personal_energy_delaysの後半で元attempt/countだけ再利用、resource ledger claim一回限り |
| `approved_finite_generation_reuses_staging_and_replay_cannot_reset_caps_twice` | resource_recoveryのdurable activation一回/上限replay禁止とfinite worker staging保全 |
| `finite_continuation_postprocesses_saved_candidate_without_another_generation` | finite recoveryのKnown bodyのみ後処理・新生成なし/旧Unknown candidate拒否 |
| `continuation_retains_old_unknown_and_late_old_fee_cannot_replace_the_new_head` | finite_recovery_commits_only_its_approved_head_and_keeps_old_world_and_energy_unknown、旧金銭feeは廃止 |
| `expired_or_changed_review_cannot_renew_caps_and_reevaluation_preserves_memory` | resource_recovery activationの時計/失効/予算変更、stale review、現在modelへの再評価と旧原文保全 |
| `failed_recovery_receipt_rolls_back_generation_limits_and_frontier` | resource_recovery reevaluation_snapshot_failure_rolls_back_supersession_and_can_be_reapproved |
| `oversized_persisted_job_is_rejected_before_loading_but_can_be_reevaluated` | 新planner_contractsの64MiB超source読込拒否、Continue拒否、明示Reevaluateで旧source/head保持の新snapshot |
| `completed_summary_can_miss_size_goal_without_a_smaller_generation_ceiling` | domain memory_rulesのadvisory50% goal/finite output ceilingとresource_payloadのgoal本文。旧scalar/Mock価格assertは撤去 |


## 継続する境界

原文・前head・受信candidate・Accepted staging・既知の世界/E精算・Unknown保留を維持する。復旧review/approveは停止状態・現在model/route/credential/clock/budget/sourceに結び、承認だけで通常生成を開始しない。同一execution IDの自動再送を許可しない。今回の変更は有料APIを呼ばない。

保存sourceが読込上限を超える場合、現行G2の再評価reviewもGateClosedになる不足を新試験でRed確認した。Reevaluateは古いDAGを採用しないため旧job/source/frontierのmetadataだけを照合し、承認時に現在の原文から新しい有限snapshotを作る。Continueは本文hash/範囲/上限を従来どおり検証する。元の巨大sourceは削除・切捨てせず、headも置換しない。新snapshot失敗時は既存の原子的rollbackを維持する。
