# Windows の小サイズアイコン検証（IMP-101 / Issue #284）

2026-12-28 JST。GitHub `main` とローカル `origin/main` を照合した基点は `eaeccbc26b333a17b0cc6ee5e0cb2a405bed4cc8`。今回の軽量検証対象は資産 `1b83a82` と Windows 接続 `1e6b12a`。通常版の既存 `main` ウィンドウとトレイが対象。[Issue #284](https://github.com/mikoto2000/Mederium/issues/284)・[IMP-101](../../product/IMPROVEMENT_BACKLOG.md#imp-101)

## 受け入れ条件ごとの結果

| Issue の条件 | 今回の確認 | 残り |
| --- | --- | --- |
| 1. モチーフ、実寸・拡大 | 16・20・24・32 px の原寸ピクセルと3倍拡大を比較。16 px からドームと双葉の輪郭、再生・一時停止・三日月・警告を目視で識別。警告の内側の抜き幅と台座との間隔を調整した。 | トレイの32 px 資産を Explorer が縮小したときの見え方。 |
| 2. 明暗・表示倍率・識別性 | 明色・暗色・グレースケールの合成背景で比較。全サイズでトレイの4形状が同じ前景色でも異なることを画素マスクで確認した。 | Windows の明暗テーマ、100/125/150/200%、代表的な色覚シミュレーション、混在 DPI 往復、他アプリとの並び。 |
| 3. 専用表示と既存資産 | 通常版の同じ窓に解像度別アイコンを選び直す接続を追加。Tauri と固定依存のソースから `ICON_SMALL` 経路を確認。ICO/PNG・PE 埋め込み設定は基点と照合した。 | Windows Debug/Release の PE アイコングループ、タイトルバー、タスクバー、トレイ、ショートカット、スタート、固定ピン／キャッシュ。正式インストーラーは現行 `bundle.active=false` のため配布検証で確認する。 |
| 4. 状態・操作の回帰 | 既存の `Mark` の画像生成だけを差し替え、観察状態からの割当・文言・操作の差分がないことを確認。静的な製品構成検査を通過した。 | Fake と隔離 SQLite による R45／AC132〜136、R43／AC124〜127、Explorer と通知の操作確認、#280／#290 結合回帰。 |
| 5. 原本と記録 | 図形原本、生成・照合手順、実寸比較シート、設計、台帳と本記録を追加・更新した。 | Native／実機、独立レビュー、PR・統合後の証拠追記。 |

[原本と比較シート](../../../crates/mederium-desktop/icons/small/README.md)・[Windows の接続設計](../../design/WINDOWS_OBSERVATION_TRAY.md#小サイズ専用アイコンimp-101)

## 軽量検証

| 確認 | 結果 |
| --- | --- |
| `python -B crates/mederium-desktop/icons/small/test_generate.py` | 原本と生成物を追加する前は、存在しない資産と描画モジュールで失敗。追加後は2件成功。RGBA8 のサイズ・透明な四隅・端の余白、16/20/24/32 px の同色内側マスクを検証。 |
| `python -B crates/mederium-desktop/icons/small/generate.py --check` | RGBA 8件と比較用 PNG 1件がバイト単位で一致。CPython 3.12.10 / zlib 1.3.1。 |
| `rustfmt --check --edition 2021 --config skip_children=true` | 接続を変更した Rust 3ファイルで成功。 |
| `python -B scripts/check_product.py` | 成功。crate 境界、通常 UI のサービス経由、IPC、CSP、シェルの静的検査。 |
| `python -B scripts/test_tauri_startup.py TauriStartupTests.test_cli_configuration_enables_binary_without_user_features TauriStartupTests.test_application_icon_includes_windows_display_sizes` | コンパイルを伴わない2件が成功。 |
| `python -B scripts/check_docs.py`、`python -B -m unittest discover -s scripts -p test_backlog_contract.py -v` | 成功。Markdown 425件とリンク・要件・台帳の整合を確認し、台帳検査器の回帰12件が成功。 |

Git にある基点の内容と作業側のバイト列を SHA-256 で照合した。設定のテキストは Windows チェックアウトの改行のみ LF にそろえ、`build.rs`・`tauri.conf.json`・`Cargo.toml` の一致を確認した。

| 既存イラスト資産 | 基点・候補で一致した SHA-256 |
| --- | --- |
| `icons/icon.ico` | `45bc2d89f87b09a2b39c6d4630a942c5ba5aa2373407f8e5830ef3f2861bbfeb` |
| `icons/icon.png` | `347ba3d5c8115223a6e5cb1be79ed39df5d64ab084dcff0b7f5fc1132b34d0ad` |

差分の自己レビューでは、OS に渡す追加データを埋め込み RGBA8 に限定していること、ウィンドウ設定が通常版に限定されていること、およびトレイ投影・IPC・権限・会計／復旧の接続を既存コードが受け持つことを確認した。生成は Python 標準ライブラリを使い、Cargo／npm の依存やランタイム機能の追加は0件。図形と画像のライセンスは MIT。実行環境調整を待つ区切りとして、Rust のコンパイル、Native 試験、アプリ起動、OS 操作は保留した。実 LLM、有料 API、利用者 DB・資格情報・ピン・キャッシュへのアクセスは0件。[LICENSE](../../../LICENSE)

## 次の隔離検証

1. Windows Debug／Release の PE リソース `32512` のサイズと画像を基点から抽出した結果と照合する。隔離 Windows プロファイルで、明暗と100/125/150/200%を切り替え、混在 DPI で窓を往復移動する。所有 HWND の `WM_GETICON` で窓への設定を調べ、実際に表示されたタイトルバー、タスクバー、トレイの通常域・オーバーフローは個別に撮影する。
2. 旧版で固定済み・候補を新規固定・未固定の各状態で、起動中／終了後、コールド起動／再起動、EXE／デスクトップ／スタートのショートカット経由を比較する。未固定の実行ボタンに反映されなければ同じ HWND の `ICON_BIG` 設定の必要性を評価する。固定中にショートカット由来の画像が優先された場合は、該当条件を記録し、固定ピンで既存イラストを維持する案を提示する。
3. `tray_contracts` と所有ウィンドウの `windows_owned_tray_smoke` を、既存の Fake と隔離ストアで実行する。観察中・停止・休眠・復旧必要・異常停止の画像と文言を確認し、格納中の進行、同じ窓への復帰、Pause、明示終了、トレイ喪失、Unknown／既知未精算の保持、再起動後の再送0件を照合する。所有 HWND への注入、Explorer での手動操作、通知履歴、実バナーと OS が渡すクリックを区別して記録する。[#220 の手順](../observation-tray/RUN_RESULTS.md)・[停止通知の手順](../observation-stop-notification/RUN_RESULTS.md)
4. [#280](https://github.com/mikoto2000/Mederium/issues/280) 統合後、通常とコンパクトの往復で同じ HWND のアイコンが保持され、トレイ復帰はコンパクトを維持し、停止通知からの復帰で通常表示に戻ることを確認する。[#290](https://github.com/mikoto2000/Mederium/issues/290) 統合後、未チェック OK・取消・チェック付き OK、再起動後の確認省略、設定からの再有効化を通常・コンパクト双方で確認する。
