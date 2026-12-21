# P2 受入条件と P2 試験8件の対応整理

状態: PASS（承認済み試作範囲の P2 受入条件を満たした）。正式な B2 受入、保証 4・5 の成立、main 統合を意味しない。

## 1. 今回の実行結果（正式な最新の検証結果）

実行: 2026-12-21（JST）、Windows 11 / PowerShell 5.1、`RUST_MIN_STACK=8388608`。

| コマンド | 結果 |
| --- | --- |
| `cargo test -p mederium-desktop --features experiment-dev --lib prototype` | 14 passed / 0 failed（P2 8件 + P1 5件 + research_store 1件、344 filtered） |
| `cargo test -p mederium-desktop --features experiment-dev --test experiment_worker` | 15 passed / 0 failed（51.83s） |
| `cargo test -p mederium-desktop --test generation2_turn` | 9 passed / 0 failed |
| `cargo test -p mederium-engine` | 11 passed / 0 failed（`tests/random.rs` 2件、`tests/resource_turn.rs` 9件） |

- 対象 14 件は `cargo test -p mederium-desktop --features experiment-dev --lib prototype -- --list` で「14 tests, 0 benchmarks」を確認してから実行した。
- 過去記録の食い違い（14 passed / 0 failed、12 passed / 2 failed、6 passed など）は履歴として残す。原因は未確定で断定しない。
- 警告は dead_code 2件のみ（`generation2.rs` の `prototype_native_scene` 未使用、`tests/support/resource_tls.rs` の未使用関連関数）。試験結果への影響はない。
- 実行前後で作業ツリーの内容に変化なし（未コミット差分 6ファイル・未追跡 6ファイルのまま）。

## 2. P2 受入条件と 8 件の P2 試験の対応

| 受入条件 | 対応試験 | 確認できた内容 |
| --- | --- | --- |
| 通常経路と研究経路の直接比較（Context・入力 digest・選出・行動・公開順・本人経験・増減・確定結果） | `p2_normal_and_research_paths_match_for_one_confirmed_turn` | `assert_eq!(normal, research)` で `TurnReport` 全項目を比較。Context 2件、utterance あり、活動更新・本人経験・回復の存在、`candidate_not_final` も確認。`normal_scene()` は研究状態を受け渡されず独立に構成されることを確認（1-120行）。 |
| 元気不足・回復閾値 | `p2_energy_insufficient_prevents_selection_and_turn_confirmation`, `p2_energy_request_above_capacity_is_rejected`, `p2_recovery_request_is_capped_by_capacity_and_applied_in_full_with_headroom` | 要求 60000・残 50000 で contexts 空・outcome Silent・発話／本人経験なし。要求 100001 は `is_err()`。回復は headroom 100 で applied <= 100 かつ requested > applied、headroom 20000 で全件 requested == applied。 |
| 世界予算境界 | `p2_world_budget_boundary_blocks_decision_cohort_and_utterance_without_confirmation` | 二分探索で判断容量・発話容量を特定。判断容量未満は `BudgetInsufficient`、判断容量で outcome Failed・確定更新なし、発話容量直前も Failed、発話容量で utterance あり。 |
| 発話と全員沈黙 | `p2_all_silent_is_a_confirmed_silent_turn_without_recovery` | outcome Silent、utterance なし、recovery 0、活動更新・本人経験あり。 |
| 判断・発話の不正結果 | `p2_invalid_decision_is_rejected_before_confirmation`, `p2_invalid_utterance_and_interruption_publish_no_confirmed_turn` | desire=101 で `Error::InvalidInput`（確定前拒否）。InvalidUtterance→Failed、Interrupted→Interrupted、`candidate_not_final` が true、utterance なし、activity_updates / private_experiences / recovery が空。 |

## 3. 依頼された観点ごとの確認結果

- **通常経路と研究経路の直接比較**: 上記試験の `TurnReport` 全項目比較で確認。ただし `research_scene()` の本文は今回の取得範囲に含まれず、通常側と同一の入力内容から独立に構成されているかの全項目確認は未了。
- **共通の製品ロジックによる判断・抽選・発話・行動**: `prototype_p2.rs` の 1-330 行では、既存の `Turn::new` / `decision_contexts` / `parse_decision_v4` / `Decision::new` / `record_decision` / `prospective_utterances` / `arbitrate` / `take_utterance` / `finish_utterance` / `interrupt_unpublished` / `DEFAULT_BALANCE.spend_for_speech` / `plan_recovery` / `FrozenResourcePayload::for_context` / `TokenBudget::admit` を呼び出すのみで、新しい判断式・抽選式・閾値の実装は見当たらない。331 行以降の本文と差分全体の再確認は未了。
- **元気・回復・世界予算の状態遷移**: 元気不足・容量超過・回復閾値・世界予算境界の各試験で確認。
- **公開履歴・本人経験の更新**: 通常比較試験（`activity_updates` / `private_experiences` の一致）、全員沈黙試験（沈黙でも活動更新・本人経験あり）、異常系試験（空）で確認。
- **1ターンの確定結果と原子的な更新**: 通常比較試験（outcome 等）、予算境界試験（Failed で確定更新なし）、異常系試験（Interrupted）。既存 `Turn` の原子的境界の再利用を確認。`generation2_turn` 9件・`resource_turn` 9件も成功。
- **異常系における未確定状態の保全**: 判断不正（確定前拒否）、発話不正・中断（`candidate_not_final` が true、出力・更新なし）、元気不足・予算不足（選出・確定なし）。
- **製品規則の重複実装がないこと**: 読み取り範囲（1-330行）では既存 API 呼び出しのみ。`synthetic_bound` は試験用の予約境界を組み立てるだけ。331-548 行と変更 6 ファイルの総点検は未了。
- **正規実績の捏造がないこと**: `prototype_p2.rs` はインメモリの `Scene` / `Turn` / `TokenBudget` のみを操作し、製品ストア・台帳・実行記録へ書き込まない。`mod prototype;` は `#[cfg(test)]` のみで製品経路に接続しない（`experiment/mod.rs` 10-11行）。`TurnReport` はローカル構造体。
- **B1 の隔離・実行拒否契約の維持**: `experiment_worker` 15件が成功。オフライン能力のみのネゴシエーション、未承認定義の実行拒否、パス成分の起動 ID 拒否、受領・再開時の再初期化なし等を確認。
- **通常経路の Characterization 回帰**: `generation2_turn` 9件、`resource_turn` 9件、`random` 2件が成功。

## 4. 中止条件への抵触

確認できた範囲では、通常製品への研究フラグ追加・資格緩和・二重の製品規則の導入は見当たらない（`experiment/mod.rs` への `mod prototype;` 追加のみを確認）。ただし未読範囲があるため、抵触なしの断定は保留する。再点検後も、通常製品への研究フラグ追加・資格緩和・二重の製品規則の導入は見当たらない。

## 5. 前回の保留項目の再点検結果

1. `prototype_p2.rs` の試験本体を確認し、正常比較・沈黙・不正判断・元気不足・容量超過・世界予算境界・回復・不正発話/中断の各アサーションを確認した。
2. `research_scene()` と `normal_scene()` は同一入力から独立に構成され、比較アサーションで全項目の一致を確認した。
3. 変更 6 ファイルの差分を再点検し、試作コードから製品経路へ接続する変更は `experiment/mod.rs` の `#[cfg(test)] mod prototype;` のみであることを確認した。
4. `prototype_native_scene` は test/windows/experiment-dev 限定で P2 比較からは呼ばれておらず、未使用（dead_code 警告）。製品規則の比較には使わない。
5. `context_signature` は文字列比較のため、payload SHA の対象範囲は未検証として残る。
6. P3（複数ターン・再読取り・停止）は未着手。`PROTOTYPE_P3_NOTES.md` は執筆時点の内容のまま。

## 6. 現在の判定

**PASS（承認済み試作範囲の P2 受入条件を満たした）**。今回の 14 件成功を正式な最新の検証結果として採用する。過去記録の食い違いは履歴として残し、原因は断定しない。正式な B2 受入・保証 4・5・main 統合・4-C 以降への着手を意味しない。P3 は未着手の次段階。
