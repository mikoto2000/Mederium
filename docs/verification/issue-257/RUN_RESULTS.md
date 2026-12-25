# Issue #257 隔離検証と独立レビュー引継ぎ

2026-12-25 JST。GitHub main と一致した基点は a0a256d524993e42cdd77994e7f651f16f608215。実装は fb8ff46ebffb09311a07e150c7e7102227451be1（tree 8acb3d862e78a8bf0274af6283e228064af62543）。追加の WebView2／移行 fixture は 8b1db88522359ac0585dfdf228616f81716f64aa。要件は R44・AC128〜131、関連は R03/R10/R11・AC67、R39・R40、R43・R45、IMP-099。狙いと用途の境界は[設計](../../design/OBSERVATION_GENERATION_RETRY_DESIGN.md)を参照。

| 受入条件 | 合成試験 |
| --- | --- |
| AC128 — 回数・時間・同一ターン | Native の観察開始から Fake を流し、判断と発話の第1・2・3再試行で成功し、4回失敗で停止するケースを実行。10・30・60秒の Native 待機と満了前の送信数を比較する。正常判断・話者の凍結済み入力・抽選回数を保存し、成功後は通常の次ターンを確認する。Chat Completions と Responses を使用。 |
| AC129 — 前要求の証拠 | 完全な不適合応答の使用量 Unknown と、送信後の timeout・ヘッダー前 EOF・応答本文中断の Unknown を比較する。終了を確認できない場合は追加0件。証明済みの未送信3件を SQLite で再現して、必要な精算・他の安全隔離・成功後の隔離解除と正常確定を確認する。 |
| AC130 — 精算 | 合成 POST の確定量と World 口座の差額を実行ごとに比較する。予算到達で追加 claim 0件。既存の有効 usage revision、後日精算、利用量の履歴と CSV、既知未精算の遮断を回帰する。 |
| AC131 — 停止・回帰 | 待機中の Stop と予算設定 revision の変更は追加送信0件。Chrome で 1/3〜3/3・残時間・次のターン表示・理由・停止前に始まった遅延 snapshot を確認した。WebView2 では本番 IPC で Native の 1/3、成功後の次ターン待機、画面からの停止と再起動を確認した。選択単一・比較評価の #253/#254、記憶復旧、トレイと集計を回帰する。 |

## 試験コマンドと原本

専用 worktree と新規のメモリ／一時 SQLite、ループバック HTTP、合成応答を使用。実 LLM、有料 API、707e、実利用 DB・設定への操作は0件。検証ログは作業元の .workflow-state に保存する。

| 検証 | コマンド／ログ |
| --- | --- |
| Native Red | cargo test -p mederium-desktop --lib --locked --offline normal_observation_stops_when_the_previous_request_has_no_terminal_evidence -- --test-threads=1。旧コードは timeout 後に spoken を確定し、期待した failed に反した。issue-257-red-native.log。 |
| UI Red | npm run test:resources-e2e -- -g "observation shows the native retry" --workers=1。旧コードには再試行タイマーが表示されなかった。issue-257-red-ui.log。 |
| Rust workspace | Windows x64、Rust 1.99.1、RUST_MIN_STACK=67108864。デスクトップ単体453件（既定除外30件）、全デスクトップ統合199件、ドメイン・エンジン72件（既定除外1件）。合計724件成功。最初の cargo test --workspace --locked --offline -- --test-threads=1 は旧スキーマ巻き戻し fixture が v66 を残し移行試験で停止。既存 fixture に v66 の巻き戻しを追加し、全デスクトップ統合（全 tests/*.rs を --test で指定）、ドメイン・エンジン、デスクトップ doc-test を分けて再実行した。issue-257-workspace.log、issue-257-integrations.log、issue-257-domain-engine.log、issue-257-desktop-doc-tests.log。 |
| Windows シェル | cargo test --offline --locked -p mederium-desktop --lib --features app-shell,custom-protocol,tauri/test application::tray::windows_test::windows_owned_tray_smoke -- --ignored --exact --nocapture --test-threads=1。MEDERIUM_IMP096_TRAY_ACCOUNTING=unknown と MEDERIUM_ISSUE257_WEBVIEW=1 を別々に実行して成功。前者は終了未確認を保持し再起動で追加送信0件、後者は本番 IPC で再試行待ち時に1送信、同一ターン成功時に累計2送信、画面から停止後に追加0件。両方の一時フォルダーを削除済み。試験 exe の既定アイコン警告あり。別途、同一シェル構成の Native 受入7件も成功。issue-257-windows-smoke.log、issue-257-webview-integrated.log、issue-257-windows-acceptance.log。 |
| 診断 DEV | cargo test -p mederium-desktop --lib --features diagnostic-dev,custom-protocol,tauri/test --locked --offline -- normal_observation_ observation_resolves_only_the_proven_unsent_issues_in_its_chain diagnostic::tests --test-threads=1。12件成功。issue-257-diagnostic.log。 |
| UI | npm test 67件、npm run build、最終差分の npm run test:resources-e2e -- --workers=1 81件成功。issue-257-npm.log、issue-257-build-ui.log、issue-257-playwright-final.log、issue-257-stale-ui.log。 |
| 評価 reader | python -B -m unittest discover -s scripts/tests -p 'test_*evaluation*.py'。34件成功。issue-257-evaluation-reader.log。 |
| 静的検査 | cargo fmt --all -- --check、git diff --check、python -B scripts/check_docs.py、python -B scripts/check_product.py、npm run format:check、python -B scripts/test_tauri_startup.py（4件）成功。 |

## セキュリティ確認と残作業

Native が凍結済み入力、同じ住人と用途、連続した鎖、新規予約を拘束する。既存の送信許可・経路・peer・資格情報・予算・一度の claim・初回 transport poll のフェンスを使う。新規依存、ライセンス変更、IPC コマンド、権限付与、診断の公開項目追加は0件。表示へ投影する情報は回数・残り時間・固定理由。v53 の履歴と精算は読み続け、v66 は新しい観察鎖を記録する。再試行鎖の失敗と後続実行は報告利用量を使い、利用量が報告されなかった要求の結果が確定していても、その利用量は Unknown として保持する。

独立レビューでは鎖の終端、設定・停止の競合、証明済み未送信だけの隔離例外、既知量の精算、旧履歴と世界削除、観察 DTO の公開範囲を照合する。独立レビュー、PR、CI、main 統合と統合後回帰は保留。実 API・macOS・Linux は未検証。

## 独立レビュー指摘への修正

初回候補 `72129918bc53a2f4f33ee91f947b1d5c7fb2b481` の必須2件を `ba5cd050b2b29e26c09cb6bf62274c032c8e2eba` で修正した。上段の Rust 724件・GUI 全体は初回候補の検証。以下が修正後の対象再検証。

- **AC129・AC130**。Responses の計数範囲は既存のパーサーで決める。公式形式の合成応答を使い、キャッシュ書き込みの TTL 内訳が欠けた初回・追加試行について、報告総量 `1950` を実行 ID の原報告として保持し、有効な使用量は Unknown のままにした。完全な報告だけを World 口座へ精算し、期間グラフの確定値、保留表示、利用量照会、CSV まで照合した。保留中は世界削除が拒否されることを確認した。
- **AC131**。通常観察の再試行はドライバーの同期境界を取得して、停止状態の再確認から初回 wire poll が戻るまで保持する。claim と送信 intent の記録後、Stop が先行した場合の追加送信は0件。未送信証拠を残し、使用量を追加しない。通信が先行した場合は初回 poll が同じ境界を所有し、応答待ちへ入る前に解放することを Fake wire 上で確認した。
- v66 の証明済み未送信から復旧した世界を削除し、観察の再試行リンクを削除した後も、有効な精算と3件の隔離解消証拠を参照できることを確認した。

| 確認 | 結果とログ原本 |
| --- | --- |
| 修正前の Red | `cargo test -p mederium-desktop --lib --locked --offline observation_retry_boundary -- --test-threads=1`。初回 poll の Stop 境界と部分報告の Unknown が失敗。claim 後の Stop の対照試験は成功。`issue-257-rereview-red.log`。 |
| 修正後の Native | 44件成功、長期計測1件は既定除外。通常観察の再試行、世界削除、送信開始境界、会計・グラフと CSV、#253 の単一・比較評価の再試行、#254 の明示再開、記憶復旧を対象に実行。`issue-257-rereview-native.log`。 |
| #242 の統合 | `cargo test -p mederium-desktop --test resource_execution_storage --locked --offline -- world_chart_reads_settlement_time_and_signed_corrections --test-threads=1`。精算時刻と訂正値の1件成功。`issue-257-rereview-chart.log`。 |
| 静的検査 | `cargo fmt --all -- --check`、`git diff --check`、`python -B scripts/check_docs.py`、`python -B scripts/check_product.py`。 |

Native の修正後に使ったフィルター。各ビルドは1ジョブとし、重い別ビルドと重ならない時点で開始した。

```text
cargo test -p mederium-desktop --lib --locked --offline -- observation_retry_boundary normal_observation_ generation2::turns::retry::tests world_deletion_tests world_usage_chart::tests usage_report::tests dispatch_order_covers_first_transport_poll official_cache_write_is_known selected_unknown_keeps_claim selected_stop_at_the_wire selected_retries_ selected_turn_retry comparison_retries_the_same_memory_step comparison_resume_finishes_a_before_b single_resume_reopens single_resume_after_process_exit resume_during_verified_unsent_retry_wait finite_recovery_keeps_candidates --test-threads=1
```

追加の Tauri 権限、依存、暗号化変更、計数規則の上書きは0件。修正版の全 workspace・WebView2・ブラウザー全体、macOS・Linux、v66 の予約直後と intent 直後を個別に注入する試験は未再検証。実利用データと実 API の操作は0件。独立再レビュー待ち。
