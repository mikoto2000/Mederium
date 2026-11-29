# Tauri開発起動の修正（2026-11-29）

本書はPR #9時点の結果。後続の[開発保存先分離](DEVELOPMENT_STORAGE.md)により、debugビルドはworktree別の新規DBを使用する。以下の既存DBでの停止は保存先分離前の観測であり、release側のスキーマ互換性制限は維持する。

対象: NFR02（実行環境境界）、Windows開発起動。今回の依頼で起動設定の修正を許可。Androidアプリ本体の実装・検証、G1〜G6の追加解放、実API利用は対象外。

## 変更

- 共通の `tauri.conf.json` に `build.features = ["app-shell"]` を設定。`npm run tauri dev` / `npm run tauri build` は利用者のfeatures指定なしで必要なshellを選ぶ。OS別の設定書換えやnpmラッパーは不要。
- `app-shell` はTauriと権限生成を有効化する機能であり、OS選択ではない。旧 `desktop-shell` は互換alias。通常のCargoテストではshellを有効化しない。
- Windows資格情報・電源通知の依存は既存のCargo target指定を維持。`build.rs` のリンカー引数・アイコン生成も `CARGO_CFG_TARGET_OS` を使ってビルド先Windowsに限定。Windowsホストから他OSへのビルドでWindows専用引数を混入させない。
- Tauri CLIが補う空のdependency features配列を明記し、起動によるCargo.tomlの不要な書換えを防止。依存追加・バージョン変更なし。既存Tauri/tauri-buildのMIT OR Apache-2.0を維持。

将来のAndroid対応では、Tauri標準のモバイル用ライブラリ形式・入口、OSアダプター、ライフサイクル/電源安全性、SDK・実機検証が別途必要。現在のWindows限定G6 gateは保持し、Androidビルド可能とは主張しない。今回の共通featureはAndroidを除外する条件を持たない。

## 検証

1. Red: `python scripts/test_tauri_startup.py` で、CLIからバイナリのrequired-featuresを満たせない失敗と、AndroidターゲットにWindowsリンカー引数が出る失敗を確認。
2. Green: 同テスト2件合格。実build.rsをコンパイルして、Windows/Android/iOS/Linuxのtarget環境で出力を確認。Android向けRustアプリ全体のクロスコンパイルとは区別する。
3. `cargo test --workspace --locked`: 合格（既存の明示実機/資格情報用3件はignored）。
4. `cargo test -p mederium-desktop --lib --features desktop-shell,custom-protocol,tauri/test --locked`: 22件合格、3件ignored。互換alias・実IPC権限・Windows固定モックの安全gateを確認。
5. `npm test`: 7件合格。`npm run build` / `npm run format:check` / `cargo fmt --all -- --check` 合格。
6. `npm run tauri dev`: features引数なしでVite起動、CLIが `cargo run --no-default-features --features app-shell` を生成してコンパイル・実行することを確認。
7. 既存の利用者DBはスキーマ1〜11、mainは1〜6に対応するため `StorageRecoveryFailed` で安全に停止。DBは読取専用で版番号だけ確認し、削除・ダウングレード・移動はしない。
8. `npm run tauri dev -- --config '{"identifier":"dev.mederium.startup-check-20261129"}'`: 検証用identifierでデータを分離し、features指定なしで新規DBのウィンドウ起動を確認。実プロセスのウィンドウ名/handleとVite HTTP 200を確認し、検証ウィンドウを通常終了。identifier変更は検証時のみで追跡設定には保存しない。
9. `npm run tauri build -- --debug --no-bundle`: features指定なしの埋込み画面ビルド合格。リリース最適化ビルド・installerは対象外。

通常サンドボックスはloopback通信を遮断するため、実起動は許可されたサンドボックス外実行で検証。キャッシュのhard link/incremental警告と終了時のWebView2クラス解除警告は観測したが、コンパイル・ウィンドウ生成・通常終了を確認。通常テストは有料API/実キー/LLMに接続しない。

## レビューと残件

セキュリティ自己レビュー: IPC/CSP/送信許可/予算/記憶/自動再送を変更していない。app-shellで既存のWindows安全アダプターが有効になることをIPCテストと起動で確認。未検証OSでの実行gateを迂回しない。APIキーを記録/返却しない。Phase 3 worktreeのHEAD・clean状態を維持。

既存DBの前方互換性はQ53に記録。mainで既存DBを使った通常起動は未達であり、対応版の利用か保存先分離の方針決定が必要。初期データでの起動と区別する。

GitHub Actionsは停止を維持。2026-11-29の後続依頼でPR #9についてもローカル検証・レビューをCI代替として、通常マージ・main更新・マージ後確認・専用worktree削除まで進める明示承認を取得。既存DBとPhase 3 worktreeには書き込まない。マージ結果・マージ後検証・後片付けの実状態は作業記録で別途確認する。
