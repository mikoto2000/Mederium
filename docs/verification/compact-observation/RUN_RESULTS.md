# コンパクト観察モードの検証

2026-12-28。専用ブランチ `codex/issue-280-experience` の初回基準は `6b6c9452203c7f7c651f34415ed8c06ac0ff4d52`。#281 統合後の `17a973b` で先行検証し、#277 統合後の `8cc9c68` と #278 統合後の `8845876d86e524d6a1bdf3c11bc064d9222cedd4` で再確認した。新しい R・AC は合流時に割り当てる。既存回帰は R45／AC132〜136 と R46／AC137。[Issue #280](https://github.com/mikoto2000/Mederium/issues/280) · [IMP-033](../../product/IMPROVEMENT_BACKLOG.md#imp-033) · [既存受入条件](../../quality/ACCEPTANCE_CRITERIA.md#ac132-136)

## Windows 通常版での使い方

1. 「観察」のナビゲーションで「コンパクト表示」を選ぶ。表示中の世界と場、その場にいる住人、観察状態、直近の公開発話を同じウィンドウで確認できる。
2. 「通常表示に戻る」で、切替前の通常ウィンドウに戻る。停止・再開、復旧の詳細、世界や場の変更は通常表示で操作する。
3. 小型表示のまま × で閉じると、既存の確認を経てトレイに格納できる。トレイから復帰すると小型表示を続ける。観察の停止通知から開くと通常表示に戻る。

小型表示の初期内寸は 420 × 340、最小は 360 × 280 の論理ピクセル。表示領域を縦にスクロールでき、「通常表示に戻る」はスクロール領域の外にある。発話は最新50件の公開記録に含まれる最新の1件を表示する。通常表示の配置はそのプロセス内で保持し、次の起動は通常表示から始まる。前後関係は OS 標準に従う。

## 受入条件

番号は Issue 本文の順序。

| 条件 | 確認結果と残り |
| --- | --- |
| 1. Windows の切替と復帰 | UI 単体テストで世界・場・在席住人のアイコンと名前・公開行動・直近発話・復帰ボタンを確認。Windows 非入力デスクトップの Tauri 合成窓で同じ HWND を保持し、内寸 420 × 340 と通常寸法・位置への復元を確認。通常版 WebView2 と実デスクトップを組み合わせた操作は未実施。 |
| 2. 状態追従と二重実行防止 | UI 単体テストで別の場と空表示、ブラウザ Fake で最新発話への追従と切替時の観察操作 IPC なしを確認。Native IPC の通常表示要求前後で公開 snapshot が一致した。既存の Native 待機・停止・予約と精算の回帰が成功。ターン処理中に窓を切り替える場合と切替なしの場合を、同じ Fake で比較する結合試験は残る。 |
| 3. 可読性・操作性と通常表示の回帰 | ブラウザ Fake で 360 × 280 に横はみ出しがなく、キーボードでの切替・復帰後に履歴アンカーと新着表示が戻ることを確認。合成窓で最大化状態の復元を確認。実機の100%／150%／200%、混在 DPI、モニター取り外しは未確認。 |
| 4. 停止・再開とトレイの回帰 | 合成 HWND でトレイの復帰処理が小型表示を維持し、停止通知の復帰処理が通常表示と通知対象を復元することを確認。ブラウザ Fake で現行・過去スコープの通知、Native ヘッドレスで停止・再試行・トレイ状態を確認。実 Explorer への登録、格納取消と格納中の進行、OS 通知クリックとの結合は未実施。 |

## 初回のローカル実行記録

- Red は未実装のコンパクト画面とアダプターメソッドでそれぞれ失敗。Green は `npm test` の73件と `npm run build` が成功。
- `npm run format:check`、`cargo fmt --all -- --check`、`python scripts/check_product.py`、`python scripts/check_docs.py`、台帳検査の回帰12件が成功。追加の Playwright 仕様は `node --check` が成功。
- Tauri 起動回帰は起動設定・アイコン・リリース保存設定の3件が成功。全件実行は内部で Cargo を起動した時点で中断したため、ビルドスクリプトのクロスターゲット検査は未確認。
- 通常の npm キャッシュに必要なパッケージがなく、軽量検証は既存ローカルの `node_modules` を専用 worktree に複製し、TypeScript・React・Vite・Prettier と型定義の版を lockfile と照合して実施。
- Rust のシェル付きビルドと全体回帰、固定ポートの Playwright、Windows 実機は並行作業との調整後に実施する。実データ・API 接続と料金はこの試験に不要。

## #281 統合後の先行検証

- `17a973b` へのリベースで、共通ブラウザ fixture の住人アイコン貼り付けとコンパクト表示の設定を両方残した。#278 合流後は情景が最新の発話に混ざらないこと、通常表示へ戻った後の情景と履歴位置を再確認する。
- `npm test` 73件、通常版とメモリ検査版の UI ビルド、Prettier、製品・文書・台帳の検査が成功。Windows 通常版の `cargo check --offline --locked -j 4 -p mederium-desktop --features app-shell,custom-protocol` が成功。
- ヘッドレス Chrome の関連 Playwright 52件が成功。専用のループバックポートは 52199 で、ワーカーは1。#280 の3件、#281 の画像貼り付け、観察履歴の追加読み込み・新着・画面幅、準備からの開始と停止、観察再試行・復旧を含む。
- Windows シェルの試験コンパイルは初回、既存トレイ試験が復帰要求をタプルで読み取っていた3箇所で失敗した。`OpenRequest` の `number` に合わせた。IPC レジストリ試験には未知モード・追加引数・外部オリジンの拒否と、通常表示要求の前後で観察スナップショットが一致する検査を追加した。
- 非入力デスクトップで WebView2 の初期化が `0x80070057` を返した。Native の寸法切替と復帰処理は、製品 WebView が載る Tauri の `Window` に対して実行する。隔離試験は同じ処理を WebView のない合成窓に適用し、IPC と画面の挙動は Rust の MockRuntime とブラウザ Fake で検証する。
- 非入力デスクトップの合成窓試験が1件成功。標準の `main` 設定の同一 HWND で、内寸 420 × 340、通常の内寸と位置の復元、トレイ経由の小型復帰、停止通知経由の最大化復元と対象保持を確認した。試験 exe に埋め込まれた既定アイコンが見つからない旨の警告は出たが、試験は成功し、一時ルートも削除した。
- 最初のサンドボックス内実行では、既存の合成評価の保存試験で `EvaluationStorageUnavailable` が出た。専用の F: 一時ディレクトリを使ったヘッドレス実行で Windows シェル回帰511件が成功し、38件が既定の除外だった。
- Native の寸法・復帰処理を Tauri の `Window` に揃えた後、関連 Rust 33件が成功し、実 OS 通知のスモーク1件は既定の除外だった。Windows 通常版の製品構成を再チェックし、Tauri 起動回帰4件も成功した。

Windows 合成窓試験の再現には名前が `mederium-imp033-<UUID>` の空の専用ディレクトリを用意し、その絶対パスを `MEDERIUM_IMP033_WINDOW_FIXTURE` に指定する。入力デスクトップを切り替えず、当該試験プロセスのスレッドだけを新しいデスクトップへ関連付ける。実行後、作成した専用ディレクトリを削除する。通常の製品構成では試験用の `tauri/unstable` を有効にしない。

```powershell
cargo test --offline --locked -j 2 -p mederium-desktop --lib --features compact-window-proof,custom-protocol,tauri/test application::observation_window::windows_test::compact_owned_window_on_private_desktop -- --ignored --exact --nocapture --test-threads=2
```

## #277 統合後の再確認

- サンプル可用性の既存検査とコンパクト表示の IPC 検査を共通レジストリ試験に残した。UI 単体74件、通常版とメモリ検査版の UI ビルド、Prettier、Rust の整形、製品境界と文書検査が成功した。
- 関連 Playwright 55件が成功。先行検証の52件に、初回準備でのサンプル追加、箱庭からのプレビュー・取消、サンプル住人の明示開始を加えた。独立ループバックポートは 60476、ヘッドレス Chrome のワーカーは1。
- Windows 通常版の製品構成のチェックが成功。非入力デスクトップの合成窓試験は1件成功し、同じ HWND、420 × 340、通常表示の寸法・位置、小型のままのトレイ復帰、停止通知からの最大化復元を再確認した。試験ルートは削除した。
- 実行スレッド2のヘッドレス Rust 回帰は46件成功、実 OS 通知のスモーク1件が既定の除外。IPC の公開境界、世界・場ごとの公開履歴、停止・再試行・トレイの状態投影、同梱サンプルの停止境界を含む。

## #278 統合後の再確認

- 共通ブラウザ fixture の情景受付とコンパクト切替の分岐を両方残した。合成ブラウザ試験では情景受付の応答喪失を挟んで小型表示を往復し、再送の操作 ID と要求が一致することを確認した。小型表示中に次の発話と情景が公開されると、直近発話は更新され、情景は通常表示に戻った後の履歴に1件表示された。
- 試験の初回はログに記録された2件の切替 IPC を情景の再送件数に含めたため失敗した。情景受付、切替2件、同一要求の再送という順序を期待値にした。表示や情景受付の製品コードの追加変更は生じていない。
- UI 単体75件、通常版とメモリ検査版の UI ビルド、書式・製品境界・文書検査、合成データの情景移行試験が成功。
- 関連 Playwright 58件が独立ポート 53618、ヘッドレス Chrome の1ワーカーで成功。
- Windows 通常版の製品構成のチェック、非入力デスクトップの Native 合成窓1件、関連ヘッドレス Rust 47件が成功。実 OS 通知のスモーク1件は既定の除外。Rust は専用 F: target で Cargo 最大4ジョブ、テストスレッド2を使用した。
- Rust 結合試験の `generation2_turn` 8件と `resource_player` 4件が成功。正常ターンでの情景公開、失敗・中断でのロールバック、公開履歴からの非公開記録の除外を確認した。

詳細ログは専用 worktree の `.workflow-state/issue-280/` に保存した。実 Explorer と OS 通知、混在 DPI、切替あり・なしのターンと精算の対照試験が残る。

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
