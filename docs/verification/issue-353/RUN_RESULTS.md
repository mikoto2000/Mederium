# #353 箱庭の世界・場の削除

基点は `7d718a81a00d53152d35db0ae3c4ea6f6dd1812f`。先行の #352・#354 は PR #364・#365 で統合済み。実装コミットは `83078d5961ac816c414f623af2e25bc9f4d8bb3d`、ブランチは `codex/issue-353-garden-deletion`、専用 worktree は `F:/project/mederium/.worktrees/issue-353`。採用判断と専用削除ボタンへの変更は [#353 の利用者合意](https://github.com/mikoto2000/Mederium/issues/353#issuecomment-8293999513)。

## 受け入れ条件

| #353 | 検証対象 |
| --- | --- |
| AC1 | Fake IPC で同名の対象・親世界を表示。名前入力なしの専用ボタン、取消・Esc、遅延詳細、版変更を確認。Native で親世界 ID の不一致を拒否する。 |
| AC2 | 隔離 SQLite で世界削除、元の出典・本人の記憶と経験、旧会計、現役住人の ID を確認。トリガーで世界退役直前を失敗させ、世界・所属・運用データを一括ロールバックする。 |
| AC3 | 別世界の最後の場と場のない世界、観察先の場と最後の世界を検証。世界所属の保持、未配置・未参加、別の場、最後まで残る住人一覧を確認。 |
| AC4 | 別の観察先の保持、削除した観察先の明示選び直し、親世界への復帰、登録・サンプル、旧世界 ID での利用量の既存経路を確認。読取不完了では再取得まで元の選択を保つ。 |
| AC5 | 停止、対象場のチェックポイント、実行意図、Unknown、未確定会計、途中失敗、別セッション、古い確認、二重操作を検証。応答喪失時に元の ID を読み直し、書き込みを再送しない。確認後の場の入れ替えは、同じ件数でも ID で判別する。 |
| AC6 | 通常版 MockRuntime の主画面権限、隔離 SQLite の旧スキーマ、元の履歴／会計／入出力・受入票、#352・#354・#355 関連画面を対象にする。R41/R46、AC119〜122/AC137〜140、IMP-111 を更新した。 |

## Red / Green

- Rust Red は `cargo test --offline -p mederium-desktop --lib deleting_an_unselected_world_preserves_the_selected_checkpoint`。指定基点に追加したテストは、非観察世界の削除で `Conflict` を受けて 1 件失敗、終了コード 101。ログは `rust-red.log`。
- Edge Red は `node node_modules/playwright/cli.js test -c .issue-353-playwright.local.mjs garden-deletion --workers=1 --timeout=10000 --reporter=list`。非観察世界で削除ボタンを取得できず 1 件失敗、終了コード 1。ログは `ui-red-loopback.log`。
- 最初の Rust Green は `cargo test --offline --locked -p mederium-desktop --lib -- world_deletion_tests resident_membership_tests observation_scope_tests resident_transfer_tests context_contracts accounting_owner --test-threads=2`。37 件成功、終了コード 0。ログは `rust-candidate-initial.log`。

## 最終回帰と基点比較

| 検証 | 基点 | 候補 | 証跡 |
| --- | --- | --- | --- |
| Edge / Playwright | 98 成功、18 失敗、終了 1 | 108 成功、同じ 18 件失敗、終了 1。#353 の追加 10 件はすべて成功 | `ui-base.json`、`ui-final.json`、`comparison.json` |
| 削除画面の絞り込み | Red は非観察世界の操作が無く失敗 | #353 の 10 件と既存の初期設定・旧世界削除を 2 幅で実行し、12 成功、終了 0 | `ui-fixed.log` |
| Rust SQLite・入出力・MockRuntime | 52 成功、1 失敗、終了 101。App Shell を含まない基点バイナリ | 57 成功、同じ 1 件失敗、終了 101。通常版モック IPC を含む App Shell 有効時の 3 件と #353 固有の隔離 SQLite 2 件を追加 | `rust-headless-base-local.log`、`rust-final.log`、`comparison.json` |
| 削除前に開いた ZIP プレビュー | 既存のサンプル入出力テストを上の回帰で実行 | 世界削除後に入出力両方の旧プレビューを拒否し、既存 ZIP のバイト列と受入票3件を照合。1 成功、終了 0 | `rust-deleted-preview-final.log` |
| UI ユニット | 85 成功、終了 0 | 85 成功、終了 0 | `ui-unit-base.log`、`ui-unit-final.log` |
| ビルド・書式・仕様 | UI ビルド、終了 0 | UI ビルド、Prettier、Rust 書式、文書検査、台帳検査 12 件、`git diff --check` は終了 0 | `ui-build-base.log`、`ui-build-final.log`、`ui-format-final.log` |

実行ログは専用 worktree の `.workflow-state/issue-353/` に保存した。基点のソースは指定 SHA を展開した `base/`。Playwright は Windows Edge、Fake IPC、1 ワーカー、タイムアウト 9 秒で実行した。絞り込み再検証は 12 秒。ループバックポートは基点 42855、候補 42857、絞り込み 42856。ローカル設定は実行時に各ソースのルートに置き、候補の設定も実行ログと同じディレクトリに保存した。

```powershell
# 基点は base/ で実行し、設定を .issue-353-playwright.local.mjs に置き換える。
# 基点には garden-deletion を含めない。
$env:MEDERIUM_PLAYWRIGHT_CHANNEL='msedge'
node node_modules/playwright/cli.js test -c .issue-353-final.local.mjs garden-deletion garden-management garden-actions garden-additions observation-world-tree companion-tree-state preparation-entry resident-cards resident-membership resource-app usage-history settings-file-transfer --workers=1 --timeout=9000 --reporter=list,json
node node_modules/playwright/cli.js test -c .issue-353-recheck.local.mjs garden-deletion resource-app --grep 'garden-deletion.spec|setup at' --workers=1 --timeout=12000 --reporter=list,json

$env:CARGO_BUILD_JOBS='2'
$env:CARGO_INCREMENTAL='0'
$env:RUST_MIN_STACK='8388608'
cargo test --offline --locked -p mederium-desktop --features app-shell,custom-protocol,tauri/test --lib -- garden_management world_deletion_tests resident_membership_tests observation_scope_tests scoped_upgrade_tests resident_transfer_tests compatibility_tests 'world_set::native_tests' 'application::world_set_files::tests' 'application::resident_files::tests' context_contracts accounting_owner world_place_and_local_transfer_commands_use_the_main_window_and_current_native_context sample --test-threads=2
cargo test --offline --locked -p mederium-desktop --lib -- garden_management world_deletion_tests resident_membership_tests observation_scope_tests scoped_upgrade_tests resident_transfer_tests compatibility_tests 'world_set::native_tests' context_contracts accounting_owner sample --test-threads=2
```

旧プレビューと ZIP・受入票を追加確認した候補は `cargo test --offline --locked -p mederium-desktop --lib bundled_samples_use_the_stopped_definition_import_and_keep_the_current_world -- --test-threads=1` を実行した。入出力は別のプレビュースロットを使い、削除による操作世代の失効をそれぞれ照合した。

Rust の下段コマンドは基点用。App Shell を含む基点ビルドは既存ターゲット出力の Tauri 権限定義と衝突したため、基点の比較はヘッドレス用のテスト実行ファイルで行った。Windows の合成 ZIP 出力がサンドボックス内で `Storage` となるケースは、同じテスト実行ファイルを隔離一時ファイルに限定して再実行した。

同じ Rust 回帰で残った1件は `native_definition_round_trip_omits_local_state_and_stays_stopped`。基点と候補で、旧 v67 を再現した後の再オープンが同じ `Storage` で失敗した。候補の v79 からの移行・サンプル受入・現行 ZIP の読書き・MockRuntime の入出力は成功した。

追加の統合テスト2件は、旧テスト SQL が v79 で除去済みの `initial_resident_placements_after_place` を削除する箇所で失敗した。終了コードは各 101。基点にも同じ DDL があることを静的に照合した。証跡は `rust-integration.log`、`rust-approval-rewind.log`、`prior-rewind-ddl.log`。

```powershell
cargo test --offline --locked -p mederium-desktop --test immutable_definitions --test resource_execution_storage -- sqlite_body_updates_survive_reopening obsolete_approvals_are_archived_outside_active_storage --test-threads=1
$exe = Get-ChildItem target/debug/deps -Filter 'resource_execution_storage-*.exe' | Sort-Object LastWriteTime -Descending | Select-Object -First 1
& $exe.FullName --exact obsolete_approvals_are_archived_outside_active_storage --test-threads=1
```

## 安全性の確認

- 変更 IPC は主画面の既存 capability 群に属する。Native は書き込みリースと `BEGIN IMMEDIATE` の内側で対象と影響範囲を照合する。世界退役トリガーは一時ガードに指定した世界 ID を確認する。停止中の定義・所属のローカル操作で、外部送信や会計精算を起動する入口を持たない。
- 箱庭の削除確認 DTO に含める住人データは ID・版・配置・在席の管理情報。本人記憶、経験、送信内容、資格情報を削除確認へ渡さない。退役 ID、履歴の元データ、確定済み通信・利用・口座別精算を保持する。依存関係とライセンスの追加は 0 件。
- 試験は Fake IPC、隔離した合成 SQLite、Tauri MockRuntime に限定。Windows WebView2 実機、独立レビュー、push・PR・CI、統合後回帰は未実施。実利用 DB、実 LLM、有料通信は使用していない。
