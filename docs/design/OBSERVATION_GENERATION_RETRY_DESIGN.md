# Issue #257 通常観察の生成リトライ共通化

2026-12-25 JST。設計基点は GitHub の `refs/heads/main` と一致した `262adab904f577375f186ff1d1fa0e2527a83ce0`（tree `39757f1f207cb1d71d3e8d6f192a06dd2cbd23c4`）。[#257](https://github.com/mikoto2000/Mederium/issues/257) の本文を要件の正本とする。#257・#216・#253・#254 の Issue コメントは調査時点で各0件。

## 実装候補

PR #260 を取り込んだ GitHub main の a0a256d から実装を開始した。通常観察は v66 の鎖を使い、v53 の履歴は既存の参照経路で読む。評価側との共通処理は順序・待機、ターン内の送信、凍結ドラフト、新 ID、完全応答と未送信の証拠判定。選択評価の受付・報告利用量・期限・引渡し・公開は評価側で判定する。通常の準備と記憶整理は既存の用途別契約に従う。

実装候補の検証は[受入条件別の記録](../verification/issue-257/RUN_RESULTS.md)を参照。以下の契約表と合成確認は設計基点での記録。

## 確定方針と設計基点の契約

[#216 の設計](NORMAL_TURN_GENERATION_RETRY.md) を土台とする。通常観察の発話判断と発話で、対象の失敗した生成ごとに初回1回＋追加最大3回とする。直前の失敗の適格な終端証拠が揃ってから順に10・30・60秒待つ。R39・R40 の限定補正はこの枠を使う。同じターン、同じ凍結入力、成功済み判断と当選済み話者を保持する。出力の用途検証を経て同じターンを一度だけ確定し、通常の次ターンへ進む。枯渇、終了未確認、送信条件不成立は理由を区別して既存の停止・復旧へつなぐ。

| 現行の境界 | #257 の扱い |
| --- | --- |
| [通常・評価のターンランナー](../../crates/mederium-desktop/src/resource_turn_runner.rs) は通常の `prepare_retry` と Windows の選択評価の `retry_evaluation_turn` を持つ。[通常 Native](../../crates/mederium-desktop/src/resource_driver/native.rs) が `TurnRetryPolicy::Observation` を選ぶ。 | [#253 / PR #255](https://github.com/mikoto2000/Mederium/pull/255) の順序、待機、失敗した draft だけの再送、判断・発話の成功経路を共通化する。通常観察と選択評価を明示的に選び、限定補正を使う他の入口の既定は維持する。 |
| [通常の登録](../../crates/mederium-desktop/src/generation2/turns/retry.rs) は [v53](../../crates/mederium-desktop/schema/resources_0053.sql) の単一リンクで、`Interrupted` と型付き一過性のローカル通信事実を候補にする。[評価の登録](../../crates/mederium-desktop/src/generation2/turns/evaluation_retry.rs) は評価限定リンクと受付を前提とする。 | 終了の耐久証拠、失敗分類、既知精算を独立に照合する。根・直前・番号の扱い、同一 draft の拘束、予約と送信元検証を共有する。台帳リンクの永続化と用途別の追加ゲートは既存の境界に接続する。 |
| [評価会計](../../crates/mederium-desktop/src/local_evaluation/selected_accounting.rs) の `resolved` は未送信、または報告済み量・結果・口座別精算付き応答を要求する。 `require_earlier_claims_resolved_in` と `require_transport_chain_in` は送信と再開からも参照される。 | 共有入力は個々の耐久事実とする。評価の合成判定 `resolved`、先行受付・引渡し・公開の各ゲートを維持する。通常側は、終了が確認できた実行の使用量が Unknown でも、通常の予算・精算契約を満たせば再試行できる。 |
| [現行の要件 R44](../product/REQUIREMENTS.md) と [AC128〜131](../quality/ACCEPTANCE_CRITERIA.md) は1回枠で、AC129 は Unknown のタイムアウトを許容する。#257 は終了不明なら追加の送信を止める。 | 終了未確認の送信を止める方針を優先する。AC129 の代替試験は「完了した2xx応答で用途出力が不適合、usage未報告なら Unknown を保持して後続可」と「送信後の timeout・body中断・ヘッダー前後の EOF で接続先終端が確認できなければ後続0」に分ける。矛盾の記録は [OPEN_ISSUES](../product/OPEN_ISSUES.md) に置く。 |

## 共有処理と送信判定

1. Native が進行中のターン、世界・場、住人と用途、根 ID、凍結 draft、操作世代を所有する。最初に失敗した実行を鎖の起点にする。後続失敗はその直前の実行から判定する。既に成功した判断の送信や、発話前の再抽選、再読込・再計数のためのネットワーク送信を発生させない。現在の判断、抽選、発話確定の通常経路に戻す。
2. 各実行の claim・通信終端・結果・原始 usage・有効 usage revision・必要口座の精算を別々に読む。用途に対応する既存の固定分類と送信証拠を使う。予約や例外名があるだけでは枠を進めない。用途・個体・設定の照合結果が失われた場合は既存の拒否へ進む。
3. 適格性が成立した時点から単調時計で待つ。予定番号と残時間を Native から投影する。停止・一時停止・世代失効・既存期限の到達で待機を解除する。確証待ちができるのは既存の安全な証拠取得経路があり、既存期限内で停止できる場合に限る。現行の互換接続には一般的な接続先終端の照会契約がないため、不明のままのケースは既存の停止・保全に進む。新しい問い合わせや待機上限の新設を前提にしない。
4. 待機満了後、停止、観察操作世代、所有者、世界・場・用途・住人、送信許可、接続と認証 revision、モデルと能力・定義 revision、予算期間・revision、既知未精算、コンテキスト、隔離、既存期限を再確認する。既存の clock/session と競合防止を使い、都合のよい新期間・新設定に付け替えない。登録時に同じ書き込みで直前の実行・終端・精算の証拠を再照合し、リンクと新実行の予約を確定する。`record_send_intent`、一度の `claim_dispatch`、初回 transport poll の境界でも無効化を尊重する。登録済みの枠は取消後に再発行しない。停止が送信開始に先行した場合に HTTP 0件、開始後は既存の終端と証拠保存を行う。
5. 再試行が成功したら、その葉だけを採用して通常の確定へ戻る。直前の失敗が再試行対象で追加3回を使い切った場合は固定の枯渇理由を出す。最終失敗が許可失効・予算・安全拒否・終了不明の場合は当該理由を優先する。途中の失敗・待機を発話や正常沈黙に投影せず、停止時は確定済みの会話・行動・経験・記憶と利用量を保持する。

| 直前の証拠 | 通常観察の判定 | 選択単一・比較評価の判定 |
| --- | --- | --- |
| 完全な 2xx 終端＋再生成で解消し得る用途違反、既知利用を必要口座に精算済み | 適格。既存の R39/R40 根拠がある場合だけ固定修正指示を使う。他は凍結済み入力と用途別の既存固定指示を使用。 | #253 の分類・補正と受付・精算を維持。 |
| 完全な 2xx 終端＋上記の用途違反、未報告 usage | 終了証拠と予算・会計ゲートが成立すれば適格。元実行を Unknown のまま保持し、推測量で0や報告済みにしない。 | 既存の報告 usage ゲートで停止。 |
| 既存の受領記録と `NotDispatched` で未送信を証明できる一過性障害 | 評価と同じ種類の終端事実を利用できる場合のみ候補。通常入口でその証拠を確定できない分類は従来停止。DNS・TLS・経路/peer・認証など恒久的または安全上の拒否は対象外。 | #253 の未送信受付と用途・試行上限を維持。 |
| claim 後の timeout、接続切断・ヘッダーだけ・body途中で、接続先での終端が不明 | 確証がなければ追加送信0。 `Interrupted`、ローカルキャンセル、HTTPヘッダー、推定 usage を終端証拠に昇格させない。 | 既存の未確定保全と再開ゲートを維持。 |
| 既知未精算、保存失敗、用途外、拒否・ツール要求・容量超過、`ProviderRejected`（429/5xxを含む） | 既存の停止または明示復旧。 | 現行の適格な限定記憶容量補正と用途別契約を維持。 |

### 実装案と永続化

- [`resource_turn_runner.rs`](../../crates/mederium-desktop/src/resource_turn_runner.rs) の評価ループから、固定スケジュールと次枠、停止可能な単調待機、および同一 turn の判断／発話を dispatch する部分を取り出す。クロックと停止は既存の差替え点を使う。評価の `wait_before_retry` は期限・再検証と v4 用の実測値を維持し、通常は同じ待機処理の結果を観察 DTO に使う。Rust 側の順序と回数を正本とする。新規 crate・依存は不要。
- [`resource_binding.rs`](../../crates/mederium-desktop/src/resource_binding.rs) と G2 登録から、同一の論理生成と新 ID の照合を再利用する。補正は根拠の揃った既存の固定版の一度きりの適用を維持する。補正済みの draft から再試行する場合はその版を引き継ぐ。元応答や生エラーを指示に使わない。根・直前・新IDを同一ターン・世界・住人・用途・設定に束縛し、葉のみを伸ばす。単一の根に連番1〜3、同じ子・同じ直前・分岐・穴・異なる根・既存限定補正との二重開始を拒否する。未送信で閉じた登録済み枠も履歴に含める。
- 通常側の推奨は v53 の歴史行・解消証拠を読める前進型変更と、通常用の複数リンクである。単一リンク表と評価用 `selected_evaluation_retries` に通常の新規鎖を二重登録しない。共通化するのは規則・検査・送信経路。通常は評価用 intake、試行予算、セグメント、公開 v4 の集計や reader を持たない。確定時の全先行行の正当性と採用葉、未送信 cleanup、再起動、[世界削除](../../crates/mederium-desktop/schema/purge_world.sql)、接続隔離照合、CSV・後日精算への到達性を migration と同じ変更に含める。既存 v53 の行から接続先終端を推定しない。
- [接続隔離](../../crates/mederium-desktop/src/resource_ledger/connection_holds.rs) の例外は、同一鎖内の終了が証明された対象の一過性隔離と新 ID に限定する。成功後に検証・既知精算・停止と許可の再確認が揃った場合に限り、鎖内で例外の対象となった隔離を実行ごとに解消する。無関係な隔離や終了不明の事実は維持する。複数の解消行が必要な場合は一括で確定し、失敗時は従来の復旧へ進める。R44 の成功後通常継続を保つ。
- 各 ID の報告利用量は成功・失敗を問わず、送信時の期間と既存の口座別・usage revision ごとの経路で精算する。上限到達後は新規 claim しない。後日確認は元 ID の差分だけに適用する。元気の発話控除・経験・行動・履歴の反映は採用葉からのターン確定時の一度。再起動では保留と既存履歴を保全して待機を復元せず、通常の明示開始による別ターンへ進む。

### 観察 UI

[Native の `ResourceDriverStatus` / `TurnTiming`](../../crates/mederium-desktop/src/resource_driver.rs) → [`Snapshot`](../../crates/mederium-desktop/src/application.rs) → [resourceApplication](../../ui/src/resourceApplication.ts) と [platform adapter](../../ui/src/platform/resourceTauri.ts) → [観察画面](../../ui/src/ResourceObserver.tsx) の既存経路を使う。`waiting`（次ターン間隔）と区別できる `retryWaiting` を設計案とし、次に試す番号、最大3、Native の残時間を表示する。進行中は「再試行 2 / 3」のように待機と判別できる表示へ切り替える。既存の停止操作と Pending の応答を使い、停止を受け付けたときすぐ待機表示を解除する。到着の遅い旧 snapshot を操作世代・観察 scope で捨てる。表示の更新から送信を起動しない。待機中の通常タイマーを二重表示せず、アクセシビリティ通知は状態や番号の変更に絞る。枯渇と終了未確認は既存 `lastError` と通知に固定分類で接続する。観察画面は残時間と対応に必要な固定文言を表示し、接続先の生エラー、指示、住人の内面、記憶、個別実行 ID、資格情報を出さない。

## 用途別の適用範囲

| 入口 | 今回の設計 |
| --- | --- |
| 観察中の判断・発話 | 共通処理を使用。既存の判断順序・同一話者・原子的確定を保つ。 |
| 通常の観察準備 | 送信承認付きモデル応答確認、登録時の持続力・記憶特性評価、持続力の明示復旧は各操作の送信範囲・予約・承認のまま。通常観察の自動枠は適用しない。 |
| 通常のターン前記憶整理 | 既存の通常・圧縮、目標と容量、候補昇格、元記憶保全、有限な処理と承認付き新ID復旧を使う。自動枠の拡張は、step の終端と計上、既存回数・承認との合同契約が別途決まるまで保留。 |
| 選択単一・比較評価 | [#253](../experiment-evaluation/EVALUATION_RETRY_DESIGN.md) の持続力・記憶特性・判断・発話・通常／圧縮記憶の範囲と用途別予算を維持。評価準備・記憶は共有の固定スケジュールや事実判定を利用できるが、今回の必須の接続範囲はターン。固定評価、他の Fresh ハーネス、DEV の入口に方針を広げない。 |

## #254 との重複と統合順

[#254](https://github.com/mikoto2000/Mederium/issues/254) のレビュー修正はローカル実装枝 `codex/issue-254-resume-implementation` の `3102ef0ede39342ba1aceca80c537d15f9048745` を読み取り照合した。GitHub で同名 head の PR は調査時点で0件。比較対象はこのローカル SHA。

| 交点 | 分担と回帰 |
| --- | --- |
| [評価会計](../../crates/mederium-desktop/src/local_evaluation/selected_accounting.rs) と [受付](../../crates/mederium-desktop/src/local_evaluation/selected_intake.rs) | #254 の `require_transport_chain_in(..., segment)` は現行セグメントと旧未解決を隔離し、旧セグメントの確定済み未送信鎖を保全する。#257 は個別の通信・会計事実を再利用する。セグメントをまたぐ再試行の作成・再計上を拒む。 |
| [評価準備](../../crates/mederium-desktop/src/resource_driver/selected.rs) と [台帳 open／時計](../../crates/mederium-desktop/src/resource_ledger.rs) | #254 が開始済み準備の照合、限定再 open、usage の精算時計初期化を担当。#257 は活動中の同一ターンに限定し、評価の準備 prefix、保存済みの枠・期限・時計高水位を保持する。 |
| [評価の通常確定境界](../../crates/mederium-desktop/src/local_evaluation/selected_turn_boundary.rs)、公開、reader、UI | #254 が検証済み正常ターン境界、Native 番号の欠番、途中世代・比較 A/B の引渡し、元ファイル保全、送信なしの公開補完、残り正常数に対する一次・用途・総要求枠の検証、明示再開を担当。#257 は [観察 DTO](../../ui/src/resourceApplication.ts) の競合のみ調整し、評価の再開コマンド・v4 集計・スキーマを変更しない。正常ターン境界の整合を合同回帰で確認する。 |

推奨順序は **#253（#255 統合済み）→ #254 の独立再レビュー・main 統合 → #257 の新しい実装 worktree で最新 main と照合 → 合同回帰**。#254 の再レビュー中は、#257 の合成ケース、待機 UI の契約、終端と usage の判定表を独立に確定できる。実装許可後も評価の受付・決着、共有 IPC DTO、保存 schema を接続する前に #254 の採用版を照合する。#254 に未解決指摘が残る場合、受入判定と統合はその解消後に行う。#254 のローカル修正を #257 の基点へ取り込むことは条件にしない。

## 受け入れ条件別の検証

以下の AC-1〜4 は Issue #257 のチェック欄の順。通常の「準備→観察開始→停止」、単一・比較の「確認→明示開始」を通す。Native はテスト用 SQLite と合成 transport（HTTP の要所はループバック）、注入可能な時計とカウントできる乱数を使う。正常時と失敗時で、受信 HTTP 数、ID・予約・intent・claim、確定 turn、履歴・元気・記憶、世界口座と usage revision を比較する。

| AC | 合成入力と合格証拠 |
| --- | --- |
| AC-1　対象・間隔・同一ターン | 判断と当選済み発話をそれぞれ失敗させ、第1／2／3回成功と全4回失敗を確認。開始値0で、処理時間を0に固定した場合の送信時刻は0/10/40/100秒。失敗の処理時間を注入したケースも直前の適格な終端から各10/30/60秒で、それ以前は0。三人で正常判断は各1件、乱数は抽選の一度、同一話者と draft、正常確定は一度、枯渇は正常確定0と後続送信0。R39→一般失敗→成功、R40→容量拒否、未開始・認証・429/5xx・拒否を含め、固定指示の版と4回上限を確認。Chat Completions と Responses の両形式で代表例を通す。 |
| AC-2　停止・予算・終了・精算 | 待機開始直後・最終刻・予約後・intent後・claim後初回poll前で停止、許可・設定・scope失効、予算到達を注入。操作先行時は追加 HTTP 0、claim後は未送信の証明があるものだけ解放。終端 Unknown と usage Unknown を別ケースで再現し、前者は追加0、後者は適格時に進行。補正／有効応答の既知量、複数失敗分、予算に反映した80＋20/100の追加拒否、後日元IDの精算と再処理の冪等性を確認。期間更新、計上除外、部分報告、保存・精算失敗、独立の隔離、再起動と世界削除も検証。 |
| AC-3　観察 UI | `ResourceApplication` の合成 snapshot を Playwright の観察入口へ流す。1/3、2/3、3/3 と残時間、待機満了→処理、停止直後と遅い旧 snapshot、枯渇と終了未確認の異なる理由、成功後の次ターン待機を確認。停止の command は1回、表示タイマーから command は0回。会話のスクロール、新着、通常沈黙の集約、トレイ復帰・通知と停止は既存操作を維持。Windows の隔離 WebView2 でも合成 Native と一本つなげて確認する。 |
| AC-4　評価・通常の回帰 | #253 の単一・比較の準備／判断／発話／記憶、用途別一次・累計、待機と絶対期限、終端・usage・精算と公開 v4、旧 reader・評価器、A/B 引渡しを再実行。#254 の停止→再起動→明示再開、通常ターンの境界、旧確定鎖・原本・A結果保全、未確定の拒否を合同で確認。通常の明示準備、記憶復旧、固定評価・DEV と情報境界の回帰を行う。実装 SHA・合成原本・関連文書と独立レビューを残す。 |

実装担当は AC-1/2 の Native Red、AC-3 の UI Red を小さく確認してから Green と整理を進める。具体的には既存 `normal_observation_`、`generation2::turns::retry::tests`、`local_evaluation`、`memory::resource_runner::tests`、既定の比較テスト、`python -B -m unittest discover -s scripts/tests -p 'test_*evaluation*.py'`、`npm test` と合成 Playwright を再利用する。AC129 の旧タイムアウト期待値は、上記の二ケースへ置き換える。fixture は実利用 DB・実LLM・707e・課金用経路から分離する。

## 未決事項と引継ぎ

- **終了証拠**。標準の耐久証拠だけで開始する案を推奨。通常側の `NotDispatched` を認定できる範囲は現行 Gateway／ledger と両 API 形式の合成テストで確定する。終了確認手段が持てない障害は停止する。接続先固有の終端照会・429/5xx と通常準備・記憶への自動枠拡張は別の判断を要する。
- **保存と UI の具体仕様**。#254 統合後に次の schema 番号、履歴読取と削除の互換性、固定の停止理由コード、既存 snapshot 更新間隔での残時間の精度を確定する。実装段階の独立レビューでは、停止と初回pollの競合、相互排他と世代、隔離の対象、用途違反、後付け usage、旧データ・公開範囲を重点確認する。設計上の追加依存・ライセンス変更は0件。
- **文書・台帳**。実装で R44／AC128〜131 と R03・R10・R11／AC67・R39／R40 の一回枠参照を横断更新し、R37、R38、R42、R43、R45、会計・記憶と情報境界を回帰対象にする。既存 [IMP-099](../product/IMPROVEMENT_BACKLOG.md#imp-099) は #216 の採用・実装・検証実績を保持する。#257 の採用方針、実装・検証状況は関連差分として根拠、残作業、履歴を記録し、一覧・詳細・R/AC・PRを一致させる。今回の設計は #257 の実装・検証完了として扱わない。既存の要件本文・製品仕様を更新するのは実装時の提案。

## 設計基点での合成確認

Windows x64、Rust 1.99.1。基点 `262adab` の既存製品コードと隔離 fixture で実行した。下記は #257 実装後の受入結果とは区別する。

| 実行 | 結果と確認範囲 |
| --- | --- |
| Native 重点1 | オフライン `cargo test -p mederium-desktop --lib --locked -- normal_observation_ selected_turn_retry_restores_the_same_utterance_or_exhausts_three_slots selected_unknown_keeps_claim_without_retry --test-threads=3` で7件成功。通常の旧1回枠・claim後の通信失敗と Unknown、評価の第1〜3回と枯渇、終了・量の未確定時の停止を現行入口で再現。 |
| Native 重点2 | 通常の retry 台帳、単一の発話・Unknown、比較の判断補正、同じ記憶 step、usage 未報告の引渡し拒否で11件成功。前項との重複は単一2件。 `RUST_MIN_STACK=67108864`、`--test-threads=1`。 |
| Native 合同回帰 | `local_evaluation generation2::turns::retry::tests memory::resource_runner::tests dispatch_order_covers_first_transport_poll` をオフラインで実行し、89件成功・既定の除外2件。初回の並列実行は `STATUS_STACK_BUFFER_OVERRUN` で中断したため、`RUST_MIN_STACK=67108864`、`--test-threads=1` で再実行。単一・比較、通常の再試行台帳と記憶復旧、初回 transport poll の境界を確認した。 |
| reader・UI 単体 | 評価 reader / 評価器の32件、`npm test` の66件が成功。Python の初回はサンドボックスの一時ディレクトリ権限で失敗し、一時ファイルに書き込める環境で再実行した。 |
| 合成 Chrome 操作 | main の Playwright は通常観察の準備・明示開始・停止が成功。単一・比較の2件は旧期限・旧要求枠の期待値で失敗。#254 の `b7d1247` に含まれる期限・用途別枠・待機の期待値を検証用コピーに適用して再実行し、同じ main の製品コードで3件成功。検証用コピーは `.workflow-state/issue-257-ui-recheck/`、初回の失敗コンテキストは `.workflow-state/issue-257-playwright-results/`。 |
| 文書と設計レビュー | `check_docs.py`、`check_product.py`、Git の差分検査は成功。送信と停止の優先関係、終了・Unknown・口座別精算を独立に扱うか、既存の隔離と承認を迂回しないか、公開情報を増やさないかをソースと設計で照合。 |

新しい通常観察の待機、鎖、migration と WebView2 結合、#254 採用版との合同受入、実装の独立レビューは後続工程。合成以外の利用DB・実LLM・707e・課金は対象外。
