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
