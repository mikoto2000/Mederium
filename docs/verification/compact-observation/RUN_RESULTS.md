# コンパクト観察モードの検証

2026-12-28。専用ブランチ `codex/issue-280-experience` の基準は `6b6c9452203c7f7c651f34415ed8c06ac0ff4d52`。新しい R・AC は合流時に割り当てる。既存回帰は R45／AC132〜136 と R46／AC137。[Issue #280](https://github.com/mikoto2000/Mederium/issues/280) · [IMP-033](../../product/IMPROVEMENT_BACKLOG.md#imp-033) · [既存受入条件](../../quality/ACCEPTANCE_CRITERIA.md#ac132-136)

## Windows 通常版での使い方

1. 「観察」のナビゲーションで「コンパクト表示」を選ぶ。表示中の世界と場、その場にいる住人、観察状態、直近の公開発話を同じウィンドウで確認できる。
2. 「通常表示に戻る」で、切替前の通常ウィンドウに戻る。停止・再開、復旧の詳細、世界や場の変更は通常表示で操作する。
3. 小型表示のまま × で閉じると、既存の確認を経てトレイに格納できる。トレイから復帰すると小型表示を続ける。観察の停止通知から開くと通常表示に戻る。

小型表示の初期内寸は 420 × 340、最小は 360 × 280 の論理ピクセル。表示領域を縦にスクロールでき、「通常表示に戻る」はスクロール領域の外にある。発話は最新50件の公開記録に含まれる最新の1件を表示する。通常表示の配置はそのプロセス内で保持し、次の起動は通常表示から始まる。前後関係は OS 標準に従う。

## 受入条件

番号は Issue 本文の順序。

| 条件 | 軽量検証と残り |
| --- | --- |
| 1. Windows の切替と復帰 | UI 単体テストで世界・場・在席住人のアイコンと名前・公開行動・直近発話・復帰ボタンを確認。Windows 通常版の隔離プロファイルで観察画面から切り替え、同じ HWND で両方向に戻れることを確認する。 |
| 2. 状態追従と二重実行防止 | UI 単体テストでスナップショット差し替え後の別の場と空表示を確認。アダプターテストで明示切替の単一 IPC と失敗伝搬を確認。ブラウザ Fake で最新発話へ追従し、切替が観察操作の IPC を発行しないことを確認する。隔離 Native Fake で、待機時とターン処理時について、切替の有無でターン・バックエンド呼出し・予約と精算の列が一致することを比較する。 |
| 3. 可読性・操作性と通常表示の回帰 | 文書に操作を記載し、UI 単体テストで長文に含まれる山括弧が文字として出ることを確認。ブラウザ Fake で 360 × 280 の横はみ出し、キーボードでの復帰、同一スコープの履歴アンカーと新着表示を確認する。Windows 100%／150%／200%、混在 DPI の2画面、最大化からの往復、モニターを外した後の復元を確認する。 |
| 4. 停止・再開とトレイの回帰 | ブラウザ Fake でトレイ復帰と現行・過去スコープの停止通知を確認する。隔離 Windows Fake で、格納取消、最小化、格納中の進行、トレイ復帰・一時停止、通常表示での再開、停止通知、トレイ喪失による再表示、明示終了と再起動後の非自動開始を確認する。 |

## ローカル実行記録

- Red は未実装のコンパクト画面とアダプターメソッドでそれぞれ失敗。Green は `npm test` の73件と `npm run build` が成功。
- `npm run format:check`、`cargo fmt --all -- --check`、`python scripts/check_product.py`、`python scripts/check_docs.py`、台帳検査の回帰12件が成功。追加の Playwright 仕様は `node --check` が成功。
- Tauri 起動回帰は起動設定・アイコン・リリース保存設定の3件が成功。全件実行は内部で Cargo を起動した時点で中断したため、ビルドスクリプトのクロスターゲット検査は未確認。
- 通常の npm キャッシュに必要なパッケージがなく、軽量検証は既存ローカルの `node_modules` を専用 worktree に複製し、TypeScript・React・Vite・Prettier と型定義の版を lockfile と照合して実施。
- Rust のシェル付きビルドと全体回帰、固定ポートの Playwright、Windows 実機は並行作業との調整後に実施する。実データ・API 接続と料金はこの試験に不要。

## 残りの検証コマンド

専用 worktree で実行する。時間と容量は既取得の依存を使う場合の見積もりで、初回・同時ビルド時は変動する。

| 確認 | コマンド | 目安 |
| --- | --- | --- |
| Fake ブラウザ | `npm run test:resources-e2e -- --workers=1 ui/tests/e2e/compact-observation.spec.mjs` の後に `npm run test:resources-e2e -- --workers=1` | 対象約1〜2分、全体約5〜15分。Playwright と Chromium が未導入なら追加で約1 GB。開発ポートは 4175。 |
| Rust と Windows シェル | `cargo test --offline --workspace --locked` と `cargo check --offline --locked -p mederium-desktop --features app-shell,custom-protocol` | 初回計10〜30分、専用 target の空き約10〜20 GB。 |
| Tauri 起動回帰 | `python scripts/test_tauri_startup.py` | 上記の Cargo キャッシュで約1分。全件実行はヘッドレスの Cargo ビルドを含む。 |
| Windows トレイ回帰 | `cargo test --offline --locked -p mederium-desktop --lib --features app-shell,custom-protocol,tauri/test application::tray::windows_test::windows_owned_tray_smoke -- --ignored --exact --nocapture --test-threads=1` | シェル付きコンパイル後、数分。既存の隔離 Fake と固有 App ID は下記の記録を参照。 |
| Windows 利用者入口 | `npm run build` の後に `cargo run --offline --locked -p mederium-desktop --features app-shell,custom-protocol` | 初回コンパイルを除き、上表の DPI・トレイ操作で約30分。専用 worktree の既定の隔離保存先で合成サンプルを使う。 |

[トレイの隔離試験](../observation-tray/RUN_RESULTS.md) · [開発保存先の分離](../DEVELOPMENT_STORAGE.md)

## コードレビュー時の情報境界確認

新しい IPC は通常版の `main` に許可し、Rust でもラベルと列挙値を確認する。切替の入力は `Compact`／`Normal` のみで、ウィンドウ配置をプロセス内に保持する。実行 ID、推論、予算予約、精算、DB 操作の経路を持たない。エラーは固定文言、住人アイコンは既存のローカル画像コンポーネント、発話は公開ページのテキストとして描画する。CSP、移行、依存関係の変更はない。独立レビューと実機確認は未実施。
