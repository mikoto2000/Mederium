# Issue #210 API形式確認の実装・検証

2026-12-24 JST。基点は GitHub の main とローカル origin/main を照合した `e13529ba452d7abeac67cced957f15a2dba018fc`（tree `27f724ea62c11448ce8c125a2370c6a9afd8826f`）。#209 は PR #239 が同基点でマージされ、Issue はクローズ済み。#210 はオープン、取得時のコメントは0件。 [#209](https://github.com/mikoto2000/Mederium/issues/209) · [PR #239](https://github.com/mikoto2000/Mederium/pull/239) · [#210](https://github.com/mikoto2000/Mederium/issues/210)

設計原本は `6825e09843c2c44ace68ee8043d65031094bec33:docs/design/responses-api-compatibility/MODEL_FORMAT_CHECK.md`。Git blob は `a0985de5bc3ed568712c2572c5e48c1fe9414d4a`、Git 格納バイトの SHA-256 は `5a008c348b5e1aeaa767220f0ae4d8258cea272eba6bd0491d3de544cbd03706`。

## 実装の判断

- 既存の固定 probe と ConnectionTest 勘定を使い、確認ポリシー版 `model-format-check-v1` を送信根拠に含める。実行ごとに予約、承認、ID、永続 claim を持つ。選択されなかった枝には承認を発行しない。
- 世界が作成済みの停止／一時停止中に明示承認で実行する。各試行の予約上限はコンテキスト容量、要求する出力上限は登録済みの値。公式入力計数は呼び出さない。
- 有効な結果を同じプロフィールの未編集欄へ提案し、保存時に経路・資格情報・設定の版を再照合する。候補はプロセス内に保持する。実行・利用量・保留は既存 DB に記録する。
- 製品用に確認できた実接続先別の形式非対応の判定規則はない。型付き非対応から Chat Completions へ進む経路は Fake 専用の根拠で検証した。通常版は形式を確認できない場合に手動選択へ案内する。 [未決事項](../../product/OPEN_ISSUES.md#issue-210-model-format-check)

## 設計受け入れ項目

| 項目 | 結果 |
| --- | --- |
| 最大2生成・排他的分岐・別ID | 先行 Responses、Responses→Chat、Responses→Responses none を検証。合成ワイヤで各形式の上限、モデル、固定入力、推論強度の有無を確認し、DB の claim 数・ID・予約と突合した。loopback で `POST /v1/responses` と合成入力を確認した。 |
| Unknown・送信不明・残存生成で停止 | 欠落／部分使用量、タイムアウト、超過、精算書込み失敗、初回精算後の版変更で追加 POST は0件。原始使用量と精算前の保留を維持した。新しい時計セッション、取消済み・推論無効の操作を拒否した。再起動後の復旧は通常 Native 回帰を使用した。 |
| 明示承認・通常観察 | #209 の一覧候補と手入力の両方から登録。画面表示、一覧、登録、確認内容表示で生成 IPC は0件。送信は明示承認後の専用 IPC 1件。通常観察の失敗を注入する既存の decision_correction_only_resends_affected_residents_in_the_same_turn で、loopback の全 POST を設定済みの Responses に固定し、別形式への送信がないことを確認した。世界会計・発話・記憶も通常回帰を実行した。 |
| 両形式・誤分類防止 | Fake の型付き対象一致、対象違い、汎用404/405、401/403、429、503、Chat 応答不適合を検証。型付き非対応でも確定精算が必要。実接続先の非対応エラーは未検証。 |
| none と初期値 | 明示0、未報告、null、正値、不正値、拒否、打切り、Unknown を検証。適合・確定した明示0で記憶整理だけ非推論。保存後の記憶整理のペイロードで none を確認し、発話判断・会話生成は既定だった。 |
| 対象変更・保存値・会計の分離 | 送信承認の更新による候補の失効、保存済み Responses の保持、手動選択を検証した。確認結果と試行ごとの利用量を別に表示する。通知されない配備変更の自動検出と実 WebView2 での資格情報変更の通し操作は未検証。 |
| 既存契約・情報境界 | R08/R09/R16/R33、AC16/28/46/95/111/112 の関連範囲。専用 Tauri コマンドと既存の経路認証・固定 transport を使用。世界・場・住人・記憶は固定入力に含めない。結果 DTO は固定理由と利用量を返す。既存の秘密・TLS・会計は通常回帰を使用した。独立レビューは未実施。 |

## Red → Green

先行テスト `format_check_reviews_two_bounded_attempts_without_a_saved_contract` は、未実装の `prepare_model_format_check` により Rust E0599 で失敗した。Native ワイヤ回帰では新規プロンプト版が互換 probe の DB 制約に合わず、5件が送信前の予約段階で失敗した。固定入力のプロンプト版を既存の互換 probe と共有し、確認ポリシー版を送信根拠に分離した。DB マイグレーションと外部依存の追加は0件。

- `format_check_reviews_two_bounded_attempts_without_a_saved_contract`
- `format_check_posts_only_the_fixed_input_to_an_approved_loopback_responses_path`
- `format_check_responses_first_and_chat_only_after_settled_typed_rejection`
- `format_check_stops_on_unknown_overrun_transport_or_unproven_rejection`
- `format_check_none_uses_only_explicit_zero_and_preserves_first_result`
- `format_check_driver_requires_a_current_review_and_rejects_old_binding`
- `format_check_revalidates_after_first_settlement_and_rejects_a_new_clock_session`
- `format_check_does_not_send_again_when_known_usage_cannot_be_settled`

## 初回候補 cdbfa7b の実行結果

- Rust のワークスペース試験は583件成功、既定の ignored 28件。既存の500ターン Chat Completions 合成試験を含む。Native の追加8件はすべて成功。通常版の `cargo check --offline --locked -p mederium-desktop --features app-shell` と診断版の `--features diagnostic-dev` の確認も成功。Windows の通常回帰は `RUST_MIN_STACK=16777216`、テストスレッド4で実行した。
- `npm test` は57件、`npm run build` は成功。Chrome の Playwright は60件成功。追加の5件は一覧候補からの登録と形式確認（500px）、手入力からの登録と形式確認（1182px）、Unknown のときの保存値保持、取消と経路承認改訂での候補失効、送信中に経路承認が変わった場合の遅延結果の破棄。ブラウザーからの通信は専用 loopback Vite に限定し、Native IPC は Fake を使用した。
- `python scripts/check_product.py`、`python scripts/check_docs.py`、`python scripts/test_backlog_contract.py`（12件）、`python scripts/test_tauri_startup.py`（4件）、`git diff --check` は成功。
- 検証原本の SHA-256 は Native テスト `6ef7225a6ab4a4acd56d31d09893fa3c22e48259697e3ea0646f175032b6f7d1`、ブラウザーテスト `9b104b1384df832bede0ffdfa40d7fa7e30b379e65034070ae37e6ecf20693ad`。

## 初回候補での未検証事項

実LLM、外部サービスへの生成、有料API、利用者DBは使用0件。実サービス互換性・課金・実モデルの推論実装・実モデル長時間運転・他OSは未検証。#210 専用の同時2クライアントと送信直後の強制再起動の通し試験は未実施。独立レビュー、push、PR、main 統合と統合後回帰は保留。


## 独立レビュー指摘への修正

対象は `cdbfa7bf62f6f55258ca5bbd5ad9000ee75cb88a`。レビュー原本は `01a2a85c-0400-71d3-93d4-d220a74fc7bb` の `issue-210-independent-tests.patch`（SHA-256 `79204179a3317fe64ed3659a92c9009ddc364a0d99935371eb7817f28445fd24`）。#212 を含む main `f6f553492e34faff01efeb0c326a94a1d49bfcd8`（tree `fe06f73037733ca94535bb58e5df7aa3f1454c25`）を取り込み、OPEN_ISSUES は #210・#212・#222 の記録を保全した。

| 指摘 | Red と修正 |
| --- | --- |
| P1 実測の非推論を記憶整理に限定 | 原本の Native 試験では発話判断・会話／行動生成に非推論を含む設定が保存され、ブラウザでも実測根拠付きで保存できた。Native のモデル設定検証は実測根拠で発話判断または会話／行動生成に推論強度を指定すると拒否する。画面も用途で候補を制限する。別の強度を手動確認する操作で実測の非推論を手動確認に繰り越さない。接続先の仕様で非推論を個別に確認した場合の手動設定は既存経路を使う。 |
| P2 通常版の実行可能な上限を表示 | Red では Chat Completions の追加確認チェックが表示された。接続先別の非対応判定規則が確認できるまで、通常版の画面・IPC・試行計画から Chat の選択を外した。Responses の確認は最大1回で、利用者が非推論確認を選んだ場合だけ最大2回。判定不能時は手動選択へ案内する。Fake 専用の型付きエラーと排他的分岐の検証を継続する。 |

原本の初回 POST 中断・再オープン試験は Red の段階から成功した。恒久試験では独立した一時 DB だけを使い、二重オープンの拒否、初回 claim 1件、Unknown の保留、再オープン後の追加 POST 0件を照合する。Native の用途制限試験は確認結果を使う保存と保存済み設定の通常更新を扱う。ブラウザー試験は記憶整理の候補、発話判断・会話／行動生成の候補不在、別の強度を確認した後の非推論の未確認状態、明示的な手動確認による保存を照合する。

### 最終回帰

- `cargo test --offline --locked --workspace -- --test-threads=4` は46スイートで587件成功、失敗0、既定の除外28件。追加分を含む形式確認10件、従来の500ターン Chat Completions 合成試験、通常観察の失敗時経路、単回応答確認、記憶整理・精算・停止復旧の回帰を含む。Rust 1.99.1、`RUST_MIN_STACK=16777216`。
- `format_check_independent_scope_is_summary_only` は実測根拠による発話判断と会話／行動生成への非推論指定をそれぞれ拒否し、記憶整理のみの保存を許可した。候補を伴わない通常更新での流用も拒否した。
- `format_check_independent_abandoned_first_post_is_not_replayed` はループバックの初回 POST 1件を捕捉し、別オープンと旧承認を拒否した。再オープン後は claim 1件、原始使用量 Unknown、利用量の保留を保持し、追加 POST は0件。
- `npm test` は57件成功、`npm run build` は成功。Playwright は62件成功。P1 の `independent format evidence is offered only for memory` と P2 の `production format review offers only the optional none trial` に加え、#209 の候補選択・手入力両方を含む。
- 恒久回帰ソースの SHA-256 は Native `4b833d97dfca352dca43d7a7b4845b630e436e97c8d112f50a987eb8551c2776`、Playwright `2f95d68ec17ee2c276427cf51f86975642898513d70ad68e36d9c10ad40cd55c`。
- Tauri の `app-shell,tauri/test` で #212 の `startup_lifecycle` 4件と `actual_registry` 2件が成功。新規・停止済み・中断済みのチェックポイントを隔離 DB の再オープンで照合し、明示した記憶特性評価はループバックで1回だけ送信・精算した。単回応答確認と精算・記憶整理の回帰はワークスペース試験に含む。 [#212 の起動試験](../../../crates/mederium-desktop/tests/support/startup_lifecycle.rs)
- Tauri 通常版と診断版のオフライン型・コンパイル検査、製品境界、文書、改善台帳（12件）、Rust と対象 UI ファイルの整形、差分の空白検査が成功。

実サービス、外部 LLM、有料API、利用者DBの使用は0件。実接続先の型付き非対応根拠、実 WebView2、他OS、実モデルでの使用量・応答品質、独立再レビューと統合後回帰は未確認。


## #218 統合後の再検証

独立再レビューでは `f597fb25f1cf34365d7b31224bfbd8c4106a535e` の P1・P2 の解消が確認された。委譲元の報告は Native 72件、UI単体57件、Chrome 23件の成功。仮統合で UI単体58件、Chrome 30件、UIビルド、文書・台帳検査も成功した。この記録の以下の結果は実際の専用ブランチで再実行した。

最新 main は `0967aad73336342f6c6f68fa74c2dbb2a0bfef79`（tree `c8befffb809b2ea3c9c10e8886c726574c71862b`）。#218 の PR #245 と #212 の PR #241 を含む。統合・検証対象は `9ccaf4dcb6c7d8e7bd19f50c2a28af1cc860a6df`（tree `d252773e8eb8eb30f0860cf9033d82825be2ef26`）。唯一の競合は OPEN_ISSUES で、#218 の履歴窓と #210 の形式非対応判断の記録を両方残した。改善台帳は両方の記録を取り込んだ。 [#218 の検証](../observation-paging/RUN_RESULTS.md) · [#212 の検証](../startup-lifecycle/RUN_RESULTS.md)

非共有の変更ファイルは #210 側20件、main 側23件が統合前と同一。`git diff -w -U0 | git patch-id --stable` による #210 の全差分は取り込み前後とも `56da45c36e0726a000f70e4d63079f995984e5cc`。main 側の `crates ui scripts verification` の差分も取り込み前後とも `4d27400f167efd299638004f9d2f8843e17e1ac1`。#218 の公開履歴照会と #210 の形式確認の許可リストは通常版・診断版に両方ある。

| 対象 | 統合候補での結果 |
| --- | --- |
| UI と #209・#210 | UI単体58件、通常ビルド、Chrome 69件が成功。登録・形式確認の23件で、候補・手入力、停止後の遅延応答、明示承認、保存値、P1・P2 を確認した。 |
| #218 | Chrome のページ送り・再試行・読取中の新着・幅と高さの変更・最新への復帰7件。公開履歴に関する Native と Tauri の結果は下記。 |
| 製品構造・文書 | 製品境界、Markdown 386件、改善台帳12件、Rust整形、差分の空白検査が成功。 |

- Rust は `cargo test --offline --locked --workspace -- --test-threads=4` で46スイート588件成功、失敗0、既定の除外28件。#210 の形式確認10件、停止後の claim 再送0件と Unknown 保留、単回応答確認と口座別精算、通常観察の500ターン合成試験を含む。#218 は `resource_player` 4件のうち `observer_limits_latest_history_after_filtering_private_events` で非公開行の除外、直近窓、カーソルによる過去取得を確認した。
- Tauri は `cargo test --offline --locked -p mederium-desktop --features app-shell,custom-protocol,tauri/test --lib application:: -- --test-threads=2` で11件成功。`actual_registry` 2件は実際の登録済みコマンドを MockRuntime で検査し、公開履歴の読み取り、入力拒否、ブラウザー条件と操作版を確認した。#212 の `startup_lifecycle` 4件は停止・一時停止の再起動後の復元と、明示した記憶特性評価の単回送信・精算を確認した。診断版は `cargo check --offline --locked -p mederium-desktop --features diagnostic-dev` でコンパイル検査が成功した。
- `npm run format:check` も成功。Rust、Tauri、Playwright のローカル実行ログの SHA-256 は順に `414719c9d42399d6b83fb432d9ffb81bc933108700e9fac502aaf9b4cdf1554b`、`f60f8755ad5b7ac6741ab4ecb1848030dd5588918b96e070be5bd47e545b3dcc`、`1aec207656e20f260c84b1e13d4d47007b2603c471015c7aecd4fae80ad0f4f9`。

独立レビュー原本の SHA-256 は `79204179a3317fe64ed3659a92c9009ddc364a0d99935371eb7817f28445fd24`。統合時の合成ワイヤテストは `4b833d97dfca352dca43d7a7b4845b630e436e97c8d112f50a987eb8551c2776`、登録・形式確認の Chrome 原本は `2f95d68ec17ee2c276427cf51f86975642898513d70ad68e36d9c10ad40cd55c`、両 Issue の共通合成 fixture は `24d3d00853b753db17a4903cb3a899bb416cdbbfaaa403aa2e05975dd6a08b50`。

実 API、外部 LLM、有料API、利用者 DB の使用は0件。実接続先の非対応判定、実 WebView2 上での手動操作、実モデルの課金・長時間評価、他OSは未確認。統合した候補の独立再レビュー、PR、統合後の main 回帰は後続工程。
