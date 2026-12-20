# Mederium 開発者向けガイド

アプリの概要と最初の観察までの手順は [README](README.md) を参照してください。

## 開発環境

現在、通常のデスクトップ版を起動する手順の対象は **Windows x64** です。配布用インストーラーは未公開です。Windows・macOS・Linux の配布計画は[リリース方針](docs/development/RELEASE_PLAN.md)を参照してください。

- Git
- Node.js 24（npm を含む）
- Rust 1.99.1（Windows の MSVC ツールチェーン）
- MSVC C++ Build Tools と Windows SDK
- WebView2 Runtime
- Python 3.11 以上（文書や製品境界の検証を実行する場合）

## 起動とビルド

このリポジトリにアクセスできる GitHub アカウントで Git を認証してから、PowerShell でソースを取得します。Cargo の既定ツールチェーンには Rust 1.99.1 を使用してください。

```powershell
git clone https://github.com/mikoto2000/Mederium.git
Set-Location Mederium
npm ci --ignore-scripts
npm run tauri dev
```

Tauri CLI が Vite を起動し、共通設定の `build.features` で `app-shell` を有効にします。[Tauri の起動設定と検証記録](docs/verification/TAURI_DEV_STARTUP.md)

開発サーバーを使わずに起動するには、先にフロントエンドをビルドします。`custom-protocol` でビルド済みの画面をアプリに埋め込みます。同じ worktree の通常 Debug データを使います。

```powershell
npm run build
cargo run -p mederium-desktop --features app-shell,custom-protocol --locked
```

## 開発データと資格情報

| 通常版のビルド | Windows の SQLite ファイル | Windows Credential Manager の名前空間 |
| --- | --- | --- |
| Debug | `%APPDATA%\dev.mederium.development\worktrees\<ID>\generation-2\mederium.db` | `Mederium.Desktop.Generation2.Worktree.<ID>` |
| Release | `%APPDATA%\dev.mederium.desktop\generation-2\mederium.db` | `Mederium.Desktop.Generation2` |

同じ worktree の Debug ビルドは同じ開発データを再利用し、別の worktree では別の保存先と資格情報を使います。現行の設定と実装は [Tauri 設定](crates/mederium-desktop/tauri.conf.json)、[worktree 別の保存先](crates/mederium-desktop/src/development_storage.rs)、[DB の配置](crates/mederium-desktop/src/generation2.rs)、[資格情報の名前空間](crates/mederium-desktop/src/credentials.rs)を参照してください。

## テストと検証

リポジトリ直下で実行します。通常の Rust 回帰は GUI を起動せず、ここに挙げた検証は実 LLM・有料 API・実 API キーを使いません。

| コマンド | 確認内容 |
| --- | --- |
| `cargo test --workspace --locked` | Rust の通常回帰 |
| `npm test` | UI とアプリケーションサービスの回帰 |
| `npm run test:resources-ui` | 合成サービスで通常 UI の操作と狭幅レイアウトを確認 |
| `npm run test:resources-e2e` | Playwright と合成サービスで初回準備・観察などの操作を確認 |
| `python scripts/check_product.py` | 製品の境界と権限 |
| `python scripts/test_tauri_startup.py` | Tauri の起動設定とビルドスクリプト |
| `python scripts/check_docs.py` | 文書の整合性 |

Playwright でインストール済み Chrome を使う場合は、実行前に `$env:MEDERIUM_PLAYWRIGHT_CHANNEL = 'chrome'` を設定します。`test:resources-ui` では、Chrome または Chromium が標準の場所にない場合に `MEDERIUM_LAYOUT_BROWSER` で実行ファイルを指定できます。Windows の Rust 回帰でスタック不足が出る場合は、[初回準備の検証記録](docs/verification/initial-preparation/RUN_RESULTS.md#実行結果)を参照してください。[現行の製品ワークフロー](.github/workflows/product.yml)

## 診断とプロファイル

- [資源診断版](docs/design/DEVELOPER_TOOLS.md)の起動手順で、通常版からデータと資格情報を分離した `mederium-diagnostic-dev` を使えます。診断 JSONL は診断版で既定有効です。起動前に `MEDERIUM_DIAGNOSTIC_TRACE=0` を設定するとその起動だけ無効になります。[診断の形式と保存先](docs/design/DIAGNOSTIC_TRACE_FORMAT.md)
- [Memory Inspector の起動と保存先](docs/verification/phase-4/DEVELOPER_INSPECTOR.md)を参照すると、独立した開発用データの記憶を読み取り専用で検査できます。
- [性能プロファイルの設定・保存先・分析手順](docs/design/PERFORMANCE_PROFILE.md#起動と保存先)を参照してください。通常版の計測は Debug で既定有効、Release で既定無効です。`MEDERIUM_PROFILE=0` または `MEDERIUM_PROFILE=1` で切り替えます。

## 貢献前に読む資料

- [開発指示](AGENTS.md)、[資料索引](docs/README.md)、[企画書](docs/product/PROPOSAL.md)、[基本設計依頼](docs/development/DESIGN_TASK.md)
- [世界トークン予算と元気の設計](docs/design/ENERGY_WORLD_TOKENS.md)、[変更の統合報告と検証履歴](docs/verification/PERFORMANCE_ENERGY_REPORT.md)
- [通常画面と復旧案内のレビュー](docs/ui/PLAYER_UI_REVIEW.md)、[UI モックの索引](docs/ui/wireframes/README.md)、[記憶整理と停止時の案内](docs/verification/memory-guidance/RUN_RESULTS.md)
- [住人アイコンとテーマ](docs/verification/observer-polish/RUN_RESULTS.md)、[住人の公開行動](docs/design/CURRENT_ACTIVITY.md)、[モデル設定の確認](docs/verification/model-confirmation/RUN_RESULTS.md)、[登録済み定義の訂正](docs/design/IMMUTABLE_DEFINITIONS.md)、[世界の削除](docs/design/WORLD_DELETION.md)
