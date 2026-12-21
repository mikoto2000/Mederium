# Phase 4-B2 最小試作 全体報告（P1〜P3）

状態: 承認済み試作範囲（最大7人日相当）の隔離合成試験として P1〜P3 の受入条件を確認した。正式な B2 受入、保証 4・5 の成立、main 統合、4-C 以降への着手承認を意味しない。最終判断は利用者に残す。

## 1. 結論

- P1（投影・資格）、P2（元気・1ターン）、P3（複数ターン・再読取り・停止）を、test build 限定の隔離 harness で確認した。各段階の詳細は `PROTOTYPE_P1_NOTES.md`、`PROTOTYPE_P2_ACCEPTANCE_CHECK.md`、`PROTOTYPE_P3_ACCEPTANCE_CHECK.md` にある。
- 最新の検証結果: `prototype` 20 passed / 0 failed（P1 5件・P2 8件・P3 6件・research_store 1件）、`experiment_worker` 15 passed、`generation2_turn` 9 passed、`mederium-engine` 11 passed。すべて成功した。
- 既存の安全契約と B1 の隔離・実行拒否契約は維持され、通常経路の Characterization 回帰も成功した。確認した範囲では、通常製品への研究フラグ、資格緩和、製品規則の複製、正規実績の捏造は見当たらない。
- 推奨は既存 `DECISION_GATE.md` の HOLD 継続を維持し、保証 1〜3 で足りるかを利用者が確認して B2 残作業へ進むか判断すること。試作完了は B2-2 以降・4-C・main 統合の着手権限を生まない。

## 2. 変更範囲と成果物

- P1: `experiment/prototype.rs`、`mederium-engine/src/resource_turn.rs` の共通 `participation`、`generation2/scene.rs` の資格判定接続、`experiment/research_store.rs` の test 専用型付き読取り、`experiment/research_seed.rs` の test 用検証と可視性。
- P2: `experiment/prototype_p2.rs`、既存 `Turn` / `Decision` / `Energy` / `plan_recovery` / `TokenBudget` / `FrozenResourcePayload` / `parse_decision_v4` の再利用、`generation2.rs` の test 専用 `prototype_native_scene`。
- P3: `experiment/prototype_p3.rs`、`memory/h1.rs` と `memory/mod.rs` の test 専用 probe、`memory/mod.rs` の整理要否判定共通化、`experiment/research_seed.rs` の test 用 `prototype_validate`。
- 試作コードは `experiment/mod.rs` の `#[cfg(test)] mod prototype;` 配下と test 専用 probe に限定される。正規ストア・台帳・永続形式・CLI は追加していない。
- ただし `generation2/scene.rs` は製品コードで、資格判定を既存共通 `participation` へ委ねる変更である。既存の意味（Native は実評価済みなら Ready、非 Native は NotRequired）を保ち、`native_scene_requires_real_assessment_for_present_residents` をはじめ回帰試験が成功したが、正式な B2 設計レビューは別途必要である。

## 3. 保証 1〜3 の成立範囲

| 保証 | 今回確認できた範囲 | 限界・未確認 |
| --- | --- | --- |
| 保証1 同じ意味的処理 | `participation` の全入力型組み合わせ、`Turn` の判断・抽選・発話・確定、`parse_decision_v4`、`Energy` / `plan_recovery`、`TokenBudget::admit`、`FrozenResourcePayload::for_context`、H1 の `input` / `materialize` / `read`、`MemoryJob` の純粋判定を、隔離合成試験から呼んで確認した。 | 関数単位の確認であり、製品全体の全分岐を網羅したとは主張しない。Native の送信前再検証・精算・復旧は含まない。 |
| 保証2 同入力の1ターン | P2 で通常経路と研究経路の `TurnReport` 全項目（Context、digest、エネルギー、候補、発話、活動更新、本人経験、回復、確定結果）が一致した。沈黙・元気不足・容量超過・世界予算境界・回復上限・不正判断・不正発話・中断も確認した。 | `context_signature` は文字列比較で、payload SHA の対象範囲の検証は未了。実 LLM・実環境は対象外。 |
| 保証3 複数ターン | P3 で2つの正常確定ターン、前ターンの経験・活動・元気の次入力反映、初期値使い回しの負例、canonical bytes からの確定後再読取り、欠測・revision 不一致・不正出力・容量超過・予算枯渇・中断時の進捗なしと既確定成果の維持を確認した。 | in-memory の研究 `State` と `TokenBudget` のみ。永続化・再起動・Native 精算・SQLite 原子性・整理要否の実 DB 経路は未検証。 |

## 4. 中止条件・安全契約の確認

- 通常製品の実行経路に研究フラグや研究分岐を追加していない。試作モジュールと probe は `#[cfg(test)]` に限定される。
- `research_store` の型付き読取りは test 専用で、正規の利用台帳・実績・実行記録へ試験結果を追加しない。合成データであることも明示されている。
- 判断・抽選・発話・行動・元気・回復・世界予算・H1 の既存規則を研究側で再実装していない。P3 の `apply_confirmed` は研究 `State` の合成更新であり、製品確定規則そのものではない。
- B1 の隔離・実行拒否契約は `experiment_worker` 15 件の成功で維持を確認した。通常経路の Characterization は `generation2_turn` 9 件、`mederium-engine` 11 件の成功で維持を確認した。
- 未確認として残る点: H1 の整理要否を実 DB 上で要求する `require_pressure_target_in` 経路、Native 全経路の承認・予約・精算・復旧の等価性（保証4）、実環境・実 LLM（保証5）。これらについて中止条件に抵触しないとの断定はしていない。

## 5. 保守性評価

- 良い点: 共有すべき規則は既存の純粋関数・ドメイン処理に寄せ、研究側は型付き入出力と test 専用の隔離 harness に留めた。新しい永続形式・CLI・汎用分岐は増やしていない。
- 注意点: P3 の `apply_confirmed` は coordinate・clock・random・活動・元気・短記憶・公開履歴を研究 `State` に反映するため、Native の `normal_commit_in` と処理順・不変条件の整合を保つ必要がある。現時点では共有されておらず、仕様変更時に片側だけが更新されるリスクがある。
- 注意点: P2/P3 の証跡はタプルや文字列形式の `TurnReport` / `context_signature` で比較しており、項目追加時の追従が必要。payload SHA の比較対象範囲も未検証である。
- 注意点: `research_seed` の型可視性を `pub(super)` に広げ、`memory/mod.rs` の整理要否判定を小抽出し、`generation2/scene.rs` を共通 `participation` へ接続した。いずれも既存動作を保つためのものだが、製品コードに触れるため正式 B2 のレビュー対象になる。
- テスト用の合成研究 seed は `prototype_validate` で検証される必要がある。今回、第2住人の長記憶 source 所有が検証に反していたことを試験が検出し、fixture を修正した。合成 fixture の妥当性確認は今後も必須である。

## 6. 残作業の再見積もり

既存 `PROTOTYPE_PLAN.md` の「B2 残作業 8〜16 人日（試作と別）」は据え置く。実作業の人日記録はなく、コミット数や PR 数から逆算しない。今回の試作で判明した具体的な残項目は次のとおり。

1. H1 の整理要否・pressure 判定を既存 DB・既存 job 経路で接続する検証（`require_pressure_target_in` を含む）。
2. Native の承認・予約・精算・復旧・確定境界を研究経路と共有する設計と実装。保証4 が必須なら、8〜16 人日の帯を使わず再見積もりする。
3. 研究側の永続化・再起動・複数ターン拡張と異常系注入の本実装（現在は in-memory 合成状態）。
4. Native 回帰・Characterization の再確認、製品側変更（`generation2/scene.rs` など）を含む正式 B2 設計レビュー、独立レビュー対応。
5. P2/P3 の証跡比較のうち、payload SHA の対象範囲など残った確認項目の解消。

## 7. 継続判断資料（利用者判断）

| 選択肢 | 内容 | 前提・影響 |
| --- | --- | --- |
| HOLD 継続（既存推奨） | 試作結果を確認したうえで、B2 残作業へ進むかを別途判断する。 | 既存の B2 受入・HOLD 方針を維持する。 |
| 条件付きで B2 残作業へ進む | 保証 1〜3 を研究比較の十分な根拠と認め、Native 共通化・独立レビューへ進む。 | 保証4・5 は別途確認が必要。正式な B2 受入や 4-C 着手は含まない。 |
| NO GO | 保証4 が必要、または追従コストが過大な場合は B1 の隔離導入・検査で止める。 | 安全な読取りは残るが、通常製品と等価な比較実行は得られない。 |

判断ポイントは、研究のターン比較に保証 1〜3 で足りるか、保証4 が必須か、優先ユースケースは何か、正式な B2 実装・独立レビューへ進むかである。試作完了は B2-2 以降・4-C・main 統合の権限を生まない。

## 8. ドラフト PR

- ブランチ: `codex/experiment-harness-phase4-b2-prototype-min`（専用 worktree `F:\\project\\mederium\\.worktrees\\pase4-b2`）
- ドラフト PR: #205 https://github.com/mikoto2000/Mederium/pull/205（base: `codex/experiment-harness-phase4-b2`）
- 内容: P1〜P3 の test build 限定試作、B1 型付き読取り、共通 `participation` 接続、H1 test probe、受入・報告文書。
- 正式な B2 受入・main 統合・4-C 以降への着手は含めない。
