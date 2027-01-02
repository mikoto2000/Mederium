# #426 既知の Native 回帰失敗と現行台帳の再オープン

対象は [Issue #426](https://github.com/mikoto2000/Mederium/issues/426)。現行台帳の合成回帰を実測した候補の公開 main 基点は [`4d8069f82ef19de4bbbca33379b3229004bb6292`](https://github.com/mikoto2000/Mederium/commit/4d8069f82ef19de4bbbca33379b3229004bb6292)。ローカル検証ブランチは `codex/issue-426-native-regression`。要件・受け入れ条件の変更は0件。

2027-01-02 の利用者方針により、V1 の体験評価はクリーンスタートとし、旧利用者 DB の移行と旧版 DB 互換は今回のリリース要件から外す。現行形式のデータ保全は判定に残す。今回は現行台帳に保存した利用実績の再オープンを検証する。ワールドセット v3 の受入票・定義・記憶・選択外データの合同回帰は [#427](https://github.com/mikoto2000/Mederium/issues/427) の担当範囲。[利用者方針](https://github.com/mikoto2000/Mederium/issues/426)

## 公開結果と基点の照合

独立レビューの対象は候補 `e8bcd2148446b36898623ad5b9a5baf317cc753c`、レビュー時点の公開 main は [`573f968adb123d7291c06d2e8a7ab3ef7b21ccaa`](https://github.com/mikoto2000/Mederium/commit/573f968adb123d7291c06d2e8a7ab3ef7b21ccaa)。追補時点の公開 main は #420・#388 を含む [`2ba92a510ee9ebaadc1630356ac460994e47a04c`](https://github.com/mikoto2000/Mederium/commit/2ba92a510ee9ebaadc1630356ac460994e47a04c)。実測基点 `4d8069f` から両 main まで、対象 Native コード・試験・スキーマと R46・AC139 に差分がないことを静的に照合した。両 main での実測は未確認。

追補では文書491件と `git diff --check` が合格。両 main と共有する差分は改善台帳のみで、3方向の差分照合で競合0件。追補での Native 試験の再実行は未実施。

| 記録 | 公開されている Native 回帰 | 基点・環境 |
| --- | --- | --- |
| [#381](../issue-381/RUN_RESULTS.md) | lib 全体は単一スレッドで558成功・14失敗・37 ignored。並列回は `STATUS_STACK_BUFFER_OVERRUN` で中断。 | Windows、Rust 1.99.1。代表3件を隔離した基点 `d8500e1` でも確認。[統合報告](https://github.com/mikoto2000/Mederium/issues/381#issuecomment-8305050883) |
| [#376](../issue-376/WORLD_INDEPENDENCE_RUN_RESULTS.md) | 載せ替え前の `--tests` は556成功・14失敗・37 ignored。統合後 `fb182ea` の lib 全体は562成功・14失敗・37 ignored。 | Windows、Rust 1.99.1、合成 SQLite とオフライン loopback／fixture wire。載せ替え前は1スレッド、基点 `7700819` で同じ失敗を確認。統合後は1スレッド・`RUST_MIN_STACK=134217728`。 |
| [#380](../issue-380/RUN_RESULTS.md#所属配置の一括変更と配置参加の統合) | 候補の lib 全体は563成功・14失敗・37 ignored。統合後 `c89d8a0` の Native は所属・配置4件とコンテキスト8件が成功。 | 候補と基点 `658d352` で同系統の失敗を確認。Native 全体のスレッド数とスタック設定は公開記録に記載がない。[統合報告](https://github.com/mikoto2000/Mederium/issues/380#issuecomment-8308455725) |

後続の #417 は `resource_probe` の Native 6件と Fake IPC 139件、#423 は評価進捗表示を検証した。14件の解消と `4d8069f` の Native 全体合格は、これらの記録からは確認できない。#381 の並列実行時のプロセス中断は別の環境事象で、原因と再現条件は未確認。[PR #417](https://github.com/mikoto2000/Mederium/pull/417) · [PR #423](https://github.com/mikoto2000/Mederium/pull/423)

## 報告対象14件

互換 HTTP の公開記録は、モジュール内の12件が `accept_resource_change` の `Member` 受入れで `Conflict` になったことを示す。下表の HTTP 12件は、現行定義で場作成後に住人を配置せず `Member { present: true }` の受入れに到達する対応候補。受入れ側は配置済みで退役していない住人を要求する。この不整合は `7700819` と `4d8069f` の双方で静的に確認した。公開記録で当時の個別失敗名との一対一照合はできず、最新 main での再現・解消と実行結果は未確認。[互換 HTTP 試験](../../../crates/mederium-desktop/src/resource_driver/tests/registration_contracts.rs) · [観察仲間試験](../../../crates/mederium-desktop/src/resource_driver/tests/registration_contracts/compatible_http/companion_observation.rs) · [受入れ側の配置条件](../../../crates/mederium-desktop/src/resource_management/acceptance.rs) · [R46](../../product/REQUIREMENTS.md#r46) · [AC139](../../quality/ACCEPTANCE_CRITERIA.md#ac137-140)

HTTP の試験名には `resource_driver::tests::registration_contracts::compatible_http::` が付く。観察仲間の3件はその下の `companion_observation` モジュールにある。

| 試験名 | 報告の範囲・原因の確度 | 今回の判定 |
| --- | --- | --- |
| `approved_unauthenticated_chat_registers_stamina_and_publishes_speech_without_input_count` | Chat 登録後の観察で使う旧配置 fixture。#329 と同じ試験定義。 | 個別結果未確認 |
| `approved_compatible_responses_assesses_stamina_and_publishes_speech_without_input_count` | Responses 登録後の観察で使う同じ旧配置 fixture。 | 個別結果未確認 |
| `decision_correction_only_resends_affected_residents_in_the_same_turn` | 判断補正・通常観察の共通準備に旧配置 fixture。 | 個別結果未確認 |
| `normal_observation_retries_invalid_decision_on_a_new_execution` | 同上。無効な判断からの復旧。 | 個別結果未確認 |
| `normal_observation_stops_when_the_previous_request_has_no_terminal_evidence` | 同上。前回要求の終端証拠欠落。 | 個別結果未確認 |
| `normal_observation_stops_when_peer_closes_before_response_headers` | 同上。ヘッダー前の切断。 | 個別結果未確認 |
| `normal_observation_accounts_for_failed_utterances_before_retry` | 同上。発話失敗時の利用量計上。 | 個別結果未確認 |
| `normal_observation_follows_all_three_slots_and_distinguishes_exhaustion` | 同上。3つの処理枠と枯渇時の区別。 | 個別結果未確認 |
| `normal_observation_cancels_a_wait_or_rejects_changed_budget` | 同上。待機取消・予算条件の変化。 | 個別結果未確認 |
| `companion_observation::companion_account_only_failures_preserve_the_next_live_observation_turn` | 観察仲間と通常観察の共通準備に旧配置 fixture。 | 個別結果未確認 |
| `companion_observation::companion_user_stop_without_terminal_evidence_uses_the_shared_connection_gate` | 同上。終端証拠のない利用者停止。 | 個別結果未確認 |
| `companion_observation::companion_settlement_overflow_preserves_restart_observation_and_explicit_correction` | 観察仲間の精算超過試験の準備にも同じ旧式の `Member` 受入れがある。 | 個別結果未確認 |
| `resource_ledger::period_adjustment::tests::v75_migration_rolls_back_then_retries_without_changing_existing_facts` | 現行 DB からスキーマ行76〜78だけを削除し、最大版75を期待する。`7700819` は版81、`658d352` は版82、`4d8069f` は版83まであり、版79以降が残ることを定義から確認。 | 旧 v75 互換は今回のリリース要件外。現行利用実績の永続化は下記の別試験で扱う。 |
| `world_set::native_tests::native_definition_round_trip_omits_local_state_and_stays_stopped` | #351・#356 が記録した失敗は、新規ストアを v67 相当に巻き戻した後の再オープンでの `Storage`。その失敗回は後段の受入票の再照合と定義の再書き出しに到達していない。#356 の別 fixture では公開 SQL から作った合成 v67 の v81 移行が成功。`Storage` の内訳は未確認。 | 旧 v67 互換は今回のリリース要件外。現行ワールドセット v3 の合同保全は未確認で、#427 の判定範囲。 |

[v75 fixture](../../../crates/mederium-desktop/src/resource_ledger/period_adjustment/tests.rs) · [スキーマ定義](../../../crates/mederium-desktop/src/resource_ledger.rs) · [v67 fixture](../../../crates/mederium-desktop/src/world_set_native_tests.rs) · [#351 の結果](../issue-351/RUN_RESULTS.md) · [#356 の対照試験](../issue-356/RUN_RESULTS.md)

### #329 との重複

定義の重複は、上表の対応候補のうち Chat 登録後の500ターン試験1件。#329 は、合成 loopback が234件の応答を書き込んだ後の231ターン目で `Transport(Connect)` を記録した。235件目の判断要求を未受付のまま TCP 接続が期限に達しており、SYN が完了しなかった原因は未確定。互換 HTTP の過去報告にある観測地点は、ターンループ前の `Member` 受入れ時の `Conflict`。12件の報告と各候補の個別対応は未確認で、#329 の接続障害と同一原因と判断できる根拠はない。[#329 の検証](../issue-329/RUN_RESULTS.md#500ターン合成-http)

## 現行台帳の合成回帰

追加試験は `resource_ledger::period_adjustment::tests::current_usage_facts_survive_close_and_reopen`。既存の `idempotence_conflicts_rollback_review_and_cancellation_survive_reopen` は調整履歴と取消を比較する。今回の追加は現行形式でのスキーマ版列と、元の利用実績4項目の保存前後の比較を補う。関連は R36 と、IMP-106 の 340-D2・D5 で扱う原記録の保持。集計や表示、旧版移行の受け入れ条件は別途判定する。[要件](../../product/REQUIREMENTS.md) · [IMP-106](../../product/IMPROVEMENT_BACKLOG.md#imp-106) · [#340 の検証条件](../issue-340/RUN_RESULTS.md) · [試験定義](../../../crates/mederium-desktop/src/resource_ledger/period_adjustment/tests.rs)

一時ディレクトリに `ResourceLedger::open` で新規作成した SQLite へ、既存テストヘルパーを再利用して合成の過去記録を保存する。現行版列が1から定義上の最新版（基点では83）まで連続することと、`Known` の13トークンと報告証拠、`Unknown` の NULL 数量と空の証拠、各実行 ID を照合する。明示的に閉じ、同じファイルを現行形式で再オープンし、同じ版列と2件の全項目が残ることを確認する。旧版の移行経路と旧 fixture は静的参照のみ。

```powershell
$env:RUST_MIN_STACK = '134217728'
$issue426Test = 'resource_ledger::period_adjustment::tests::current_usage_facts_survive_close_and_reopen'
cargo +1.99.1 test --locked --offline -j 4 -p mederium-desktop --lib $issue426Test -- --exact --test-threads=1
```

Windows x64（10.0.26300）、Rust 1.99.1、ロック済みのオフライン依存で実行した。欠落の検出確認では、追加試験内の再オープン後の読取りだけを一時的に `Known` に絞った。比較で `Unknown` 1件の欠落を検出し、1件失敗・終了1。通常の読取りに戻した試験コミット `15a49a19c67103e49f16123ed3ababad888ce8ee` は1件成功・終了0。

文書検査 `python scripts/check_docs.py` は491 Markdown、台帳検査 `python -m unittest discover -s scripts -p test_backlog_contract.py -v` は12件が成功。記録した14名の試験定義が `7700819`・`d8500e1`・`658d352`・`fb182ea`・`4d8069f` の該当モジュールに存在することも静的に照合した。変更した Rust ファイルの `rustfmt --check` と `git diff --check` は成功。`cargo fmt --all -- --check` は `generation2/resident_membership.rs`、`generation2/resident_membership_tests.rs`、`memory/resource_runner/tests/resident_file_lifecycle.rs` の3ファイルで既存の整形差分を報告した。これら3ファイルは基点と同一。

## 受け入れ条件とリリース判断

| #426 の条件 | 判定 |
| --- | --- |
| 1. 最新 main、報告基点、14件の照合 | 実測基点 `4d8069f`、レビュー時点 `573f968`、追補時点 `2ba92a5` を静的に照合。互換 HTTP 12件の試験名は静的な対応候補。過去の個別失敗との一対一対応と、最新 main での再現・解消は未確認。 |
| 2. 旧仕様・環境・製品影響と #329 の比較 | 旧 fixture の不整合、並列実行の中断、TCP 接続の未確定事象を別に記録。現行データ保全や表示の製品不具合を示す証拠は今回の範囲では見つかっていない。 |
| 3. 根拠に基づく修正 | 現行台帳の合成 fixture を追加。既存14件の試験定義・実行対象と製品、移行 SQL の変更は0件。 |
| 4. 独立した非実行系回帰 | 現行台帳の版列と合成利用実績2件の保存・再オープン比較は実測基点で合格。要件外の失敗箇所は、旧 v75 fixture（76〜78だけを削除して最大版75を期待）と、旧 v67 相当ストアの再オープン。v67 の失敗回は受入票の再照合と定義の再書き出しに未到達。現行ワールドセット v3 の合同保全は未確認で、#427 の判定範囲。 |
| 5. リリース判断、独立レビュー、統合後回帰 | 独立レビューは現行台帳の保存・読取を限定 GO とし、文書の必須指摘2件を本追補で反映した。HTTP 12件が覆う互換登録・通常観察・観察仲間の合同動作は未確認。#426 全体の受け入れは未達で、V1 の Native 全体回帰を根拠とするリリース判断は NO-GO。公開 CI と統合後回帰は未確認。 |

ローカル差分レビューでは追加試験の入出力が一時 SQLite と合成レコードに限られ、製品の承認・送信・停止・再開・実行経路への差分がないことを確認した。実サービス、利用者 DB、資格情報、実 LLM、WebView2 は使用していない。依存・ライセンスの追加は0件。
