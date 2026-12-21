# Phase 4-B2 P2 調査中間記録

## 状態

- P2 は未実装。以下の既存コード調査だけを保存した。テスト・受入完了を意味しない。
- P1 は別記録の隔離単体試験 6 件成功で、P2 の前提となる型付き `EffectiveState` / `Scene` 経路を確認済み。

## 確認した既存契約（パスと行範囲）

- `crates/mederium-engine/src/resource_turn.rs:330-507`
  - `Turn::arbitrate(draw)` は評価完了後だけ抽選し、`required_failed` を `Outcome::Failed`、勝者なしを `Outcome::Silent`、勝者ありを `Arbitrated` にする。`pending_speaker()` は勝者識別だけを返す。
  - `take_utterance()` は `Arbitrated` の勝者だけを `Generating` に進める。`finish_utterance(Result<String, Error>)` は既存の `validated_speaker_utterance` を通し、成功なら `Spoken`、失敗なら `Failed`、本文なしは公開されない。
  - `normal` な `Spoken | Silent` だけが `activity_updates()` と `private_experiences()` を持つ。失敗・中断は通常の公開事実を出さない。
  - `private_experiences()` は本人判断と当落だけを本人用経験にし、エネルギーや評価種別を混ぜない。
- `crates/mederium-engine/src/resource_turn.rs:1-330`（既存確認分）
  - 資格は `participation(ParticipationInput)` の型付き入力だけで決まり、`record_decision` / `refresh_candidate` は初期資格との AND を維持する。研究側でフラグをコピーする余地はない。
- `crates/mederium-domain/src/resources/recovery.rs:1-105`
  - 既存 `plan_recovery()` は `ResidentEnergy { id, energy, present, kind }`、話者、`Vigor`、`RecoveryOutcome` からターン末尾の回復を一括計算する。通常・失敗・中断を区別し、話者と欠席者を除外する。永続化や時計は持たない。
- `crates/mederium-desktop/src/resource_decision_contract.rs:180-300`
  - 既存 `parse_decision_v4()` は JSON 上限・秘密語混入・desire 範囲・reason 長・活動種別/本文の整合を検証し、`ParsedDecision`（wants/desire/reason/ActivityUpdate）を返す。製品規則を複製せず再利用する候補。
- `crates/mederium-desktop/src/generation2/turns.rs:260-820, 820-1120`
  - `ActiveTurn` は不変の静的 fingerprint、住人の初期レベル/容量、公開待ち、`Vigor`、選択集合、予約、`Turn` 機械を保持する。
  - `begin_turn` は資格・エネルギー admission・世界予算の予約を経て `Turn::new` を作る。予算不足・休眠・容量超過は通常の確定成果にしない。
  - `reserve_turn_utterance` は当選者だけを予約し、決定プロンプトとの不変事実を照合する。
  - `commit_turn_checked` は二重確定を proposal hash で検出し、通常時だけ `normal_commit_in` を実行する。途中の cancellation は tentative 変更を rollback して `Interrupted` に落とす。
  - `normal_commit_in` は静的事実・精算済み実行・当選者・無推論 witness を確認し、公開履歴、活動更新、本人経験、発話または沈黙、容量計測、回復を同一トランザクションで扱う。
- `crates/mederium-desktop/src/resource_turn_runner.rs:1-394`
  - 通常経路は決定 cohort → 検証済み decision → 発話候補の refresh → 全候補 weight → 1 回の抽選 → 当選者のみ発話生成 → `finish_utterance` → `commit_turn_checked` の順。失敗時は未公開として `fail_unpublished` / `interrupt_unpublished` を経る。
- `crates/mederium-desktop/src/memory/snapshot.rs:1-240`
  - 公開経験の射影、容量計測、短長記憶の容量は既存 `MemoryUnits` / source 契約を使用する。研究用の別会計を作らず、合成試験でも正規台帳へ書かない。

## P2 実装に必要な残作業

1. テスト専用ハーネスで、固定時計・固定抽選列・合成応答を明示入力にし、通常経路と研究経路で同じ `Turn` と既存検証関数を使う。
2. 決定前の元気 admission、`parse_decision_v4`、`record_decision`/`refresh_candidate`、単一抽選、`take_utterance`/`finish_utterance`、`plan_recovery` を順に通す。途中候補を確定結果にしない。
3. 世界予算に対応する試行内の合成状態は、正規の予算・実績台帳を作らず、隔離した in-memory 試行状態として扱う。Native の予約・精算・復旧を再現したとは主張しない。
4. 正常確定 1 ターンの比較対象（公開順、発話・沈黙、活動、本人経験、元気と回復）を固定し、失敗・中断では通常確定を出さない負例を追加する。
5. 未確定出力、欠測、revision 不一致、不正 JSON、範囲外 desire、長すぎる reason、秘密語混入を拒否する試験を追加する。

## 未確認・制約

- P2 の実装・コンパイル・テスト結果は未取得。
- Native 全経路の承認・予約・精算・復旧の等価性（保証4）と実環境・実LLMの等価性（保証5）は対象外であり、この調査から成立を主張しない。
- 正規実績の捏造、製品の安全契約緩和、製品規則の複製、広範囲な研究分岐、原子的更新に対応する結果の不検証のいずれかが必要になった時点で停止する。


## 再開時点の部分確認（実装・試験は未実施）

- 確認済みの共通処理境界:
  - `mederium-engine::resource_turn` は `Turn::decision_contexts` / `record_decision` / `refresh_candidate` / `arbitrate` / `take_utterance` / `finish_utterance` / `activity_updates` / `private_experiences` を公開し、最終結果は `outcome` と `utterance` で返す。処理途中は `Evaluating` / `Arbitrated` / `Generating` のままで、確定結果として扱わない。
  - `mederium-domain::resources::energy::Energy` は `admission` / `reserve` / `settle` / `recover` を、`recovery::plan_recovery` は同じ凍結場面の住人・発話者・Vigor・RecoveryOutcome から回復計画を作る。
  - `resource_decision_contract::parse_decision_v4` は既存の JSON 検証・秘密語混入・desire/reason/activity 検証を一括で行い、`ParsedDecision::into_parts` を返す。
  - `resource_payload::FrozenResourcePayload` と `resource_binding::bind_payload` が既存のワイヤ組立境界。ただし P2 harness からどこまで呼べるかは本文未確認。
- 今回の再開単位では追加のコード編集・ビルド・試験を実施していない。P1 の 6 件成功は P1 ノートに保存された既存記録であり、P2 の実装・受入完了ではない。
- 未確認のまま残る正確なギャップ:
  - `experiment/prototype.rs` の全本文（P1 型とテストの完全な定義）。
  - `FrozenResourcePayload::for_context` / `context_payload` と `bind_payload` の引数・必要モデル契約、および試作で再現するワイヤ組立の最小入力。
  - 試行内の世界予算状態を既存の予算境界へどう写すか（実台帳・予約・精算を作らない隔離型の設計）。
  - 通常経路と研究経路の比較で使う既存 Native fixture または共通ハーネス境界。


## P2 実施設計の再開記録（2026-12-20、コード変更前）

- 再利用方針: `mederium-engine::resource_turn::Turn`、`mederium-domain::resources::energy::{Energy, EnergyBalance}`、`mederium-domain::resources::recovery::plan_recovery`、`mederium-domain::resources::world::TokenBudget`、`resource_payload::FrozenResourcePayload`、`resource_decision_contract::parse_decision_v4` を使う。
- 研究状態だけを期待値として通常側へ注入しない。通常側は型付き `Scene` を独立に構成し、研究側は B1 `State` から `effective_from_state` / `project_scene` で構成した `Scene` を使う。両者を別々の `Turn` 実行へ渡し、同じ固定入力（時計相当値・抽選列・合成応答）で比較する。
- 1ターンの処理順は、元気 admission → 決定文の既存検証 → `record_decision` / `refresh_candidate` → 単一抽選 → 発話候補取得・本文検証・`finish_utterance` → 回復計画とする。`prospective_utterances()` の途中候補は確定結果にしない。
- 世界予算は `TokenBudget` を隔離 in-memory の試行状態として使い、Native の台帳・予約・精算の永続化を再現しない。既存ドメイン規則の呼び出しだけで判定し、製品規則を複製しない。
- `prototype_native_scene` は SQLite の Native 状態読取りを前提にするため、P2 の合成入力だけで完結する隔離ハーネスでは使わない候補とする。利用有無は実装・検証後に根拠付きで確定する。

## P2 partial assessment (consolidated, 2026-12-20)

Status: P2 harness implemented; last recorded run `cargo test -p mederium-desktop --features experiment-dev --lib prototype` exited 101 with 12 passed / 2 failed / 344 filtered. P1 5 tests + B1 read test 1 passed in that run. P2 acceptance is NOT complete.

### Evidence actually visible in the resumed work unit
- `crates/mederium-desktop/src/experiment/prototype_p2.rs` 485-543 (test tail: `p2_recovery_request_is_capped_by_capacity_and_applied_in_full_with_headroom` at ~513, `p2_invalid_utterance_and_interruption_publish_no_confirmed_turn`), excerpts at ~150/200/330/430; full 1-330 body was delivered earlier but is not visible in this work unit.
- `crates/mederium-desktop/src/resource_turn_runner.rs` 130-204 (native `run_resource_turn_profiled` from signal check through `store.begin_turn`; does not contain the reservation/settlement section).
- Failure record: assertion at `prototype_p2.rs:446:5` (binary-search `after_decisions.outcome` expected "Failed", got "Spoken"); assertion at `prototype_p2.rs:513:5` (roomy headroom=10_000, some grant has requested != applied).

### Intermediate findings (hypotheses, not confirmed)
- H1 [budget boundary]: `run_turn_with_budget_ending` admits per-context decision bounds via `TokenBudget::admit` and later admits the utterance bound. Saved API facts: `admit(&self,..)` returns `Admission::Ready { hold }` and does not mutate `held`. If the harness does not carry the admitted decision holds into the synthetic budget state, capacity equal to the minimal decision-cohort admission lets the smaller single-utterance bound be admitted again, so the turn finalizes as "Spoken" instead of blocking the utterance. Native semantics accumulate reservations until settlement. Fix direction: reflect booked holds in the synthetic `TokenBudget` state between admissions (reuse existing world-budget API; no fabricated ledger/accounting records). Edit sites and exact API are unverified.
- H2 [recovery headroom]: with capacities level3=100_000 / level4=120_000, normal own recovery Moderate bp = normal_recovery_bp[1] = 500 gives 100000*500/10000 = 5000 <= 10_000. ID2's post-decision activity kind is Rest; if `rest_recovery_bp[Moderate] >= 834`, ID2's requested recovery (120000 * bp / 10000) exceeds headroom 10_000 and applied is capped at 10_000, producing requested != applied. 'other' recovery requires a different present Maintenance resident, and post-decision kinds are Normal and Rest, so other=0. Whether the test expectation (headroom 10_000) or the harness is wrong is undecided.

### Assessed vs unread / exact remaining gaps
- Unread in this work unit: `prototype_p2.rs` 1-330 (harness body and helpers), `energy.rs` balance constant values (`rest_recovery_bp`, `normal_recovery_bp`, `other_maintenance_bp`), `usage.rs` `ReservationBound`/`TokenBudget` signatures, `resource_turn_runner.rs` reservation/settlement code (1-129, 205-331), speaker identity for draw=1, P3 gate inputs.
- Not yet verified: cause confirmation for both failures, any code edit, any re-run after edit, P2 acceptance judgement, P3, report/PR.
- No product-code change, no test rerun, no review completion, and no acceptance claim was made in this work unit.


## P2実装の部分照合（再開時点・受入未確定）

対象: `crates/mederium-desktop/src/experiment/prototype_p2.rs` version `91030cd901b0f1625d769be86a79328edc1374233a175afd96afc4cb23ec028c` 1〜548行。読み取り済みであり、P2受入済み・レビュー完了ではない。

### 確認できた内容
- `normal_scene()`（64〜84行）と `research_scene()`（407〜410行）は別々に構成した `Scene` を作り、どちらも同じ `run_turn` 系ヘルパへ渡して独立に処理している（416〜422行で `TurnReport` を比較）。通常経路の結果を研究経路へ注入する構造ではない。
- 判断・抽選・発話・確定は、既存の `Turn::decision_contexts`、`FrozenResourcePayload::for_context`、`parse_decision_v4`、`TokenBudget::admit`、`Turn::record_decision`、`Turn::arbitrate`、`Turn::take_utterance`、`Turn::finish_utterance`、`Turn::interrupt_unpublished` を再利用している（218〜286行）。
- 元気は `Energy::reserve`、`DEFAULT_BALANCE.spend_for_speech`、`plan_recovery` を再利用している（210〜218、298〜337行）。
- `candidate_not_final` は `arbitrate` 前に `turn.outcome().is_none() && turn.utterance().is_none()` として記録している（232行）。
- 既読の試験は、通常／研究の1確定ターン一致、全員沈黙、不正判断、元気不足、容量超過、世界予算の境界、回復上限・全額適用、不正発話・中断時の未確定を扱っている（415〜547行）。

### 未完了・要確認の照合項目
- `normal_scene()` と `research_scene()` の全入力が等価であることの明示的確認はなく、確認できているのは両経路の `TurnReport` 一致まで。入力の独立比較・期待値の固定は別途必要。
- `FIXED_CLOCK_TICK`（17、331行）はレポート値として記録されるが、実際の時計として既存処理へ渡されているかは未確認。単なる定数記録なら時計契約の証拠にならない。
- 異常系試験は主に `normal_scene()` のみを実行しており、同じ異常入力で通常／研究両経路を比較したかは未確認。
- 世界予算は `TokenBudget` の境界試験だが、通常／研究の両経路での同一拒否・同一確定結果の比較は未確認。
- `ResidentEnergy` と `energy_after` の再構成（298〜322行）が既存の状態更新・確定オーケストレーションの再利用といえるか、製品規則の重複実装に当たらないかの確認が未完了。
- `prototype_native_scene` は本ファイル内で未使用。P2の通常経路比較に有効利用できるか、整理すべきかの判断は未完了。
- `candidate_not_final` は確定ターンでも `true` になるため、最終結果が未確定であることを示すフラグではなく、抽選前の候補段階を記録した値として意味を明確にする必要がある。

上記は部分照合の記録であり、P2のPASS／PARTIAL／FAIL判定はまだ行っていない。


## P2 境界評価メモ（2026-12-20、途中評価）

対象: `crates/mederium-desktop/src/experiment/prototype_p2.rs` version `91030cd901b0f1625d769be86a79328edc1374233a175afd96afc4cb23ec028c` の107–294行。

確認できたこと（この範囲の読取りに基づく）:
- `run_turn_with_budget_ending` は引数の `Scene` から `Turn::new(scene)` を作り、通常経路の結果を研究経路へ注入する処理ではない。
- 資源消費は既存の `Energy::reserve`、抽選・発話確定は既存の `Turn` の `arbitrate`、`take_utterance`、`finish_utterance`、`interrupt_unpublished` を呼んでいる。判断は `FrozenResourcePayload::for_context`、`TokenBudget::admit`、`parse_decision_v4`、`Decision::new`、`record_decision` を経由する。
- `candidate_not_final` は `arbitrate` 前に `turn.outcome().is_none() && turn.utterance().is_none()` を評価して保存した値であり、確定後の最終状態フラグではない。通常確定したターンでも `true` になり得るため、受入時は「抽選前の途中候補が未確定だったことを示す評価値」として扱い、最終未確定を意味する名前・解釈のまま判定しない。
- 世界予算は `Policy::Capped { capacity: 1_000_000, cycle: Cycle::Manual }` の隔離した `TokenBudget` で扱っており、この範囲だけから Native の台帳・予約・精算の再現や保証4・5の成立は主張できない。

未評価・残る確認:
- 294行より後の確定結果取り出しと、試験全体が異常系・予算境界・回復・発話中断を通常／研究の両経路でどこまで比較しているかは未評価。
- `candidate_not_final` の意図を試験・受入文書でどう扱うかは未確定であり、これだけを理由に P2 を PASS／FAIL としない。
- 現時点の P2 受入判定は `HOLD／IN_PROGRESS` のまま。`PROTOTYPE_P2_ACCEPTANCE_CHECK.md` の更新と最終判定は未実施。
