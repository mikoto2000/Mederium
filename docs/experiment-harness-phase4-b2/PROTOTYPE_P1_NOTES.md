# Phase 4-B2 Prototype P1 Working Notes

Status: VERIFIED (P1 acceptance tests passed; P2-P3 and full B2 acceptance remain pending)
Scope: P1（本人投影・資格判定）の最小成立性試作。保証4/5やB2正式受入の完了主張ではない。

## 確認済みの既存契約（保存済み本文・差分から）

- `mederium-engine::resource_turn::participation(ParticipationInput)` が共通の参加資格判定。
  - 入力は `Presence` / `Ability` / `InferenceReadiness` の型付き値。
  - 確定フラグ（`can_decide` 等）を入力にすると共通判定を迂回するため禁止。
  - `Present` かつ `Assessed | ResearchAssigned` かつ `Ready | NotRequired` のときだけ `can_decide` / `can_speak` が真。
- 通常経路の `generation2/scene.rs::load_in` は、在席・評価状態・推論準備状態を型付き値へ写してから共通 `participation` を呼び、その結果を `Resident` に設定している。
- `resource_turn::Scene` / `Resident` は公開フィールドを持ち、`Context` は `agent_id` / `name` / `soul` / `world` / `place` / `current_activity` / `participants` / `fatigue` / `experiences` / `own_decision` を持つ。
- `Turn::new(scene)` は住人を ID 順に並べ、`can_decide` が立つ住人だけを選択する。`decision_contexts()` は選択済み住人ごとの `Context` を返す。
- B1 研究ストアは `research_store::prototype_read()` で確定済み研究状態を読み出せるが、返却型は `(serde_json::Value, serde_json::Value)` であり、研究状態の内部型をそのまま公開していない。
- `research_seed` は `LIMIT` / `SCHEMA` / `CAPABILITY`、`Envelope` / `Artifact`、`canonical` / `hash` を `pub(super)` で公開している。内部の `State` / `Resident` 等の公開範囲は未確認。
- `experiment/mod.rs` は `#[cfg(test)] mod prototype;` を宣言しているが、`experiment/prototype.rs` はまだ存在しない。このため現時点の WIP は中間状態であり、ビルド成功の記録はない。

## P1 の最小実装境界（提案）

1. `experiment/prototype.rs` にテスト専用の投影アダプタを置く。
2. 研究側の typed state から `mederium_engine::resource_turn::Scene` / `Resident` を組み立てる。
3. 在席・能力評価・推論準備は、来歴付きの型付き入力として共通 `participation` に渡す。通常経路から計算済みの `can_decide` / `can_speak` をコピーしない。
4. `Turn::decision_contexts()` を使い、本人の可視経験が保存順のまま `Context.experiences` に載り、他住人の `Self` が混入しないことを確かめる。
5. 負例として、欠席・未評価・欠測・所有者不明・推論不能を用意し、いずれも資格が立たないことを確認する。
6. 通常経路の Characterization Test に触れず、研究側の隔離テストだけを追加する。

## 現在のブロッカー / 次に確認する一点

- `research_seed` の内部型が sibling の `prototype.rs` から参照できるか（`pub(super)` か private か）が未確認。
  - 参照できる場合: `Envelope` から直接 typed state を取り出し、製品側のドメイン型へ変換する。
  - 参照できない場合: `research_seed.rs` に最小の `pub(super)` 読み取りビューを追加するか、`prototype_read` の返却を typed view に置き換える必要がある。
  - いずれの場合も、製品規則の複製や汎用ストアの追加はしない。
- 上記確認後、`experiment/prototype.rs` の P1 テストを先に書き、失敗を確認してから最小実装へ進む。

## まだ主張できないこと

- P1/P2/P3 の受入完了、保証1〜3の成立、ビルド/テスト成功、独立レビュー完了。
- 研究状態からの通常製品実績・整理 job・過去ターン・会計実績の生成。
- Native 全経路の承認・予約・精算・復旧の等価性。

## P1 実施結果（2026-12-19、隔離単体試験）

- `experiment/prototype.rs` を追加し、`research_seed::State` から `EffectiveState` / `EffectiveResident` / `EffectiveProvenance` を型付きで構築する経路を実装した。
  - 所有者は `SoulOwner`、来歴は `EffectiveProvenance`、可視 SOUL／名前／経験本文と分離した。
  - 在席は `participant_order` から `Presence`、評価来歴は `abilityOrigin` から `Ability`、研究単独ターンの準備状態は `InferenceReadiness::NotRequired` とした。
  - 資格判定は `qualify()` が既存の `mederium_engine::resource_turn::participation` を呼び、その結果だけを `Resident` に載せる。通常経路の資格フラグは入力にしていない。
  - 可視経験は「長期要約 → 本人の短期経験（保存順） → 公開履歴」の順で `Experience` に写し、`Turn::decision_contexts()` で本人ごとの `Context` を確認した。
  - 欠席住人は Scene へ入れず、未評価／未知能力は `can_decide=false`、未知所有者・欠測は `Error::InvalidInput` で拒否する。
- B1 の `research_store::Store::prototype_read()` は `Value` ではなく検証済みの `research_seed::State` と receipt を返すよう変更し、研究ストア再開後の型付き読取り試験を追加した。
- テスト結果: `cargo test -p mederium-desktop --features experiment-dev --lib prototype` が成功（6 passed）。
  - P1 投影・所有者分離・経験順序、共通 `participation` の全型組み合わせ、欠席・未評価、未知所有者・欠測、他住人 SOUL／本人経験の非混入、B1 型付き読取りを確認。
- 未完了: P2（元気・回復・1ターン確定）、P3（複数ターン・再読取り・停止）、Characterization／回帰、報告書・ドラフト PR。
- 限界: 上記は隔離された合成単体試験の証拠であり、Native 全体の承認・予約・精算・復旧の等価性や実環境等価性を意味しない。


## P1 受入確認（2026-12-19、再開時点）

- 対象: P1「本人投影・資格判定」のみ。P2/P3 には進んでいない。
- 実行コマンド: `cargo test -p mederium-desktop --features experiment-dev --lib prototype`
- 実行結果: `6 passed; 0 failed`（`experiment::prototype` 5件、`experiment::research_store::tests::prototype_read_returns_the_typed_verified_b1_state` 1件）。
- 受入条件との対応:
  - B1 の型付き読取り: `research_store.rs` の test 専用 `prototype_read()` が `research_seed::State` と receipt を返し、試験で確認済み。
  - 型付き実効状態と所有者・来歴分離: `EffectiveResident` は `SoulOwner` / `EffectiveProvenance` / 表示本文を別フィールドで保持し、所有 ID・SOUL・来歴の非混入を試験で確認済み。
  - 本人経験と順序: 長期要約、本人短期経験、公開履歴の順を `Turn::decision_contexts()` で確認済み。
  - 参加・発言資格: `qualify()` が既存の `mederium_engine::resource_turn::participation` を呼び、`Presence` / `Ability` / `InferenceReadiness` の全組み合わせで `can_decide` / `can_speak` を検証済み。
  - 負例: 欠席、未評価相当、能力・準備状態の不明／欠測、所有者不明、住人欠測、他住人 SOUL の非混入を試験で確認済み。
  - 資格フラグのコピー禁止: `EffectiveResident` に計算済み資格フラグを持たせず、`project_scene()` が毎回 `qualify()` を呼ぶ構造になっている。
- 限界: 隔離合成単体試験の結果であり、P2/P3、Characterization／回帰全体、試作報告書、ドラフト PR は未完了。保証4/5や正式 B2 受入の完了主張ではない。
