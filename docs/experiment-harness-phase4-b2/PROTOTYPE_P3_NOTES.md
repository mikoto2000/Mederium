# Phase 4-B2 P3 調査メモ（H1 記憶整理要否）

## 状態

- P3 は未実装・未検証。以下は既存コードの読み取りで確認した契約と、実装に必要な未確認箇所だけを記録する。
- P2 も未実装。既存の `PROTOTYPE_P2_NOTES.md` は設計調査であり、受入完了ではない。

## 今回確認した既存処理

- `crates/mederium-desktop/src/memory/mod.rs:1-220`
  - `MemoryJob::is_h1()` は `self.context.prompt_revision == h1::REVISION` で判定する。
  - `require_pressure_target_in()` は `is_h1() && options().token_pressure` のときだけ `generation2::require_memory_pressure_target_in` を呼ぶ。
  - `MemoryContext` は `prompt_revision` と `h1_candidates` を保持し、`MemoryJob` は固定済み source、容量、head revision を保持する。
- `crates/mederium-desktop/src/memory/h1.rs:1-240`
  - `REVISION = "resource-memory-h1-v1"`、`SYSTEM`、`SELECTION` は既存 H1 契約。
  - `check_output_budget()` は固定モデル・URL・候補数に対する出力 token 下限を既存モデル情報で検証する。
  - `Candidate { turn, parent, text, origins }` と `Origin { event, subject }` が記憶根拠を型で保持する。
  - `ratings()` は期待 ID の完全一致・重複拒否・1..=5 の重要度を検証する。
  - `input()` は候補を ID と本文の JSON 配列にする。
  - `materialize()` は既存の `mederium_domain::memory::h1::select` / `render` を使い、結果が容量内か確認し、選択 block の範囲・checksum・origins を `Entry` に記録する。
  - `read()` は見出し形式・連続範囲・checksum・通過 turn・episode 順を検証する。`covers_all()` は非 staging source の全範囲・順序・hash を照合する。
  - `head_candidates()` は head の結果または空 summary の初期状态だけを許し、欠測時は `GateClosed` にする。
- `crates/mederium-desktop/src/memory/snapshot.rs:1-240`
  - `project()` は `Place` の公開イベントと `Self` の本人判断・発話権だけを既存 allowlist として射影する。
  - `measure_turn_in()` は確定 turn の経験だけを `MemoryUnits` で計測する。未確定の候補を記憶入力にしない。
- `crates/mederium-domain/src/resources/recovery.rs:1-105` と `generation2/turns.rs:820-1120`
  - 通常確定は既存の活動・本人経験・公開発話/沈黙・容量計測・回復を一つのトランザクションで行う。失敗・中断は通常の記憶入力や回復を確定しない。

## 未確認・残作業

1. `memory/h1.rs:241` 以降の `result_in` 以降と、`require_memory_pressure_target_in` の呼び出し元・圧力判定入口は未読。H1 の記憶整理要否を研究側から既存処理へ委ねるための正確な公開境界はまだ確定していない。
2. P2/P3 の隔離ハーネス（固定時計・固定抽選列・合成応答・世界予算に対応する試行内状態）は未実装。
3. 複数ターンの正常確定、初期値再利用の検出、未確定根拠・欠測・revision 不一致・不正出力の拒否、失敗前の確定保全、再読取りと停止は未検証。
4. Characterization／回帰試験、段階記録、試作報告書、ドラフト PR は未実施。

## 制約

- 上記は既存コードの読み取り結果であり、レビュー済み・受入済み・Native 全経路の等価性の証拠ではない。
- H1 の候補・根拠・checksum・revision を研究側で複製せず、既存 `memory::h1` とドメイン処理を再利用する必要がある。

## 追加確認（H1 圧力・記憶整理要否の既存入口）

- `crates/mederium-desktop/src/memory/mod.rs:39-45` と `memory/resource.rs:55,181`
  - H1 の `token_pressure` 時だけ `require_pressure_target_in` が圧力対象を要求し、resource side も `job.is_h1() && job.options().token_pressure` を条件に既存処理を切り替える。
  - したがって研究側で整理要否のヒューリスティックを再実装せず、`MemoryJobOptions.token_pressure`・`MemoryContext.prompt_revision`・既存 pressure 判定へ委ねる必要がある。
- `crates/mederium-desktop/src/memory/snapshot.rs:329,378,390,393`
  - 既存 snapshot は `h1 && options.token_pressure`、`!options.token_pressure`、再評価フラグ、空 summary と pressure の組み合わせで初期候補・圧力 snapshot の扱いを分岐している。
  - 整理要否を単純な容量比較や候補数で研究側が判定すると既存分岐と乖離する。
- `crates/mederium-desktop/src/memory/commit.rs:260,269` と `memory/h1.rs:311`
  - 容量超過は既存 `Error::MemoryCapacityExceeded`、token pressure は既存 `job.options().token_pressure`、H1 の選択可能性は `capacity.short / 2` を含む既存判定で扱われる。
  - H1 の材料化は `memory/h1.rs:130-149` の既存 `materialize()` が容量・選択結果を検証する。
- `crates/mederium-desktop/src/memory/resource_runner/tests/h1_contracts.rs` と `planner_contracts.rs` に既存の pressure 正負例があることは検索で確認したが、本文は未読。

## 未確認のまま残る点

- P3 ハーネスから既存 H1 判定・pressure 入口を呼ぶための正確な crate 内公開関数と入力構築手順は未確定。`memory/resource.rs` の `require_pressure_target_in` と `snapshot.rs:300` 以降の呼び出し関係を読む必要がある。
- H1 の整理要否を研究側テストで確認するには、既存 `MemoryJob` / `MemoryContext` / 候補・snapshot をどう隔離合成するかを決める必要があり、正規台帳や架空 job を作ってはならない。
- P2/P3 の実装、テスト実行、Characterization、報告書、ドラフト PR は未完了。上記は読み取りに基づく設計上の制約であり、受入完了ではない。


## 現状（2026-12-21 時点・P3 実装後）

- P2 は承認済み試作範囲で PASS（`PROTOTYPE_P2_ACCEPTANCE_CHECK.md`）。正式な B2 受入・保証 4・5・main 統合とは別。
- P3 は隔離 harness と 6 件の試験を実装し、`cargo test -p mederium-desktop --features experiment-dev --lib prototype` で 20 passed / 0 failed（P3 6 件を含む）を確認した。詳細と未検証範囲は `PROTOTYPE_P3_ACCEPTANCE_CHECK.md`。
- 実装した P3 harness は `prototype_p3.rs` の `TrialState` / `apply_confirmed` で、P2 の `run_turn_with_budget_evidence` を再利用し、確定ターンのみを研究 `State` へ反映する。H1 は既存 `input` / `materialize` / `read` と `MemoryJob` の純粋判定だけを test 専用 probe から呼ぶ。
- 未検証: `require_pressure_target_in` の SQLite トランザクション経路、Native の予約・精算・復旧との等価性（保証4）、実環境・実 LLM（保証5）、永続化・再起動を挟む複数ターン。正規台帳や架空 job は作っていない。
- P2 の合成状態ヘルパー `two_agent_state()` は、第2住人の長記憶 source 所有が研究 seed 検証に反していたため、第2住人所有の合成 source を追加して修正した（試験専用・既存の可視内容は不変）。
- 試作全体の整理は `PROTOTYPE_REPORT.md` に記録する。進め方は本方針どおり、既存 `memory::h1` とドメイン処理を再利用し、候補・根拠・checksum・revision や整理要否のヒューリスティックを研究側で複製しない。正規台帳や架空 job を作らない。
