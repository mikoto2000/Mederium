# #354 箱庭の管理対象と観察先

[Issue #354](https://github.com/mikoto2000/Mederium/issues/354) の AC1〜4 を追跡する。関連は R01・R34・R46、AC75・AC101〜104・AC137〜138、[IMP-112](../../product/IMPROVEMENT_BACKLOG.md#imp-112)。基点は `8285987b4d64eadf9199a228ca339728356e9e54`、候補は `codex/issue-354-management-selection`。変更は Native `a365a08`、UI `0cdade6`。

| 条件 | 実装・検証対象 |
| --- | --- |
| #354 AC1 | Edge の合成画面で、場なし世界、同名、500 px とキーボード、タブ往復、別対象の遅延応答、対象消滅、住人・利用量のリンクを確認した。閲覧時の変更 IPC は 0 件で、観察の明示操作でだけ切替 IPC が 1 件送られた。 |
| #354 AC2 | 別世界 B の名前・間隔と、同じ世界 A の別場 A2 の名前・PLACE を対象 ID と版で保存した。稼働中の反映待ち、活気の空き境界、WORLD の停止・差分確認、保存後の読取失敗で変更 IPC を再送しないことを確認した。 |
| #354 AC3 | A1 の Fake ターンで設定変更を受け付け、既存のターン境界で反映した。受付前後で A1 の観察先・チェックポイント・世代・実行と保留量を照合した。空き境界では別対象の保留操作と確認ハンドルを維持した。Unknown の所有先・精算は既存の専用回帰でも照合した。 |
| #354 AC4 | 親世界不一致、版・世代の不一致、初期登録版、削除済み対象、操作 ID の再利用、適用失敗とロールバック、再起動後の保留を隔離 SQLite で検査する。モックの通常版 IPC で、主画面の読取・更新と、別ウィンドウからの 4 操作の拒否を確認した。 |

## 操作境界のレビュー

- 箱庭選択、開閉、明示観察先切替はそれぞれ独立。観察先切替は従来の停止・版照合を使用する。箱庭側の選択は画面のセッション内で保持する。観察先に依存する招待・退出、世界削除の操作入口には既存の条件を使用する。
- `garden_detail` は一貫した SQLite 読取で対象の定義、受付済み・適用済みの版、反映待ち、世界の活気、所属と配置・在席の表示項目を返す。住人の投影には公開名・アイコン・在席状態を選び、設定本文・記憶・資格情報・送信承認を含める列を使わない。
- 世界の通常設定は名前と会話間隔を受け取り、登録済み WORLD を保つ。PLACE の更新で世界 ID は変更できない。新規受付は対象と版を SQLite の書き込みトランザクション内で再照合する。適用は更新前の版と所属、退役状態を確認する。既存の SQLite 形式を使うためマイグレーションは不要。
- 観察外の対象の空き境界は、その対象だけを既存の管理適用へ渡す。ターンの排他中に受け付けた変更は、ターン本来の適用境界へ残す。別の処理が排他を保持している場合は処理の終了を案内する。世界の活気は世界単位で、別世界の更新では観察側の確認ハンドルを消去しない。
- 通常版・診断版の主画面に、対象限定の読込、定義保存、WORLD 訂正、活気保存の IPC を登録した。外部送信の機能・承認・実行 ID・会計のルートを追加していない。依存追加はなく既存のライセンス構成を使用した。

## 実行結果

検証の基点と候補は専用ディレクトリに分離し、Windows の Node.js 24.22.1、Rust 1.99.1、Edge ヘッドレス、Playwright 1.66.1 を使用した。ブラウザーの新規試験はループバックの合成 fixture に限る。Native は Fake バックエンド・メモリー SQLite または専用の空ディレクトリを用いる。

| コマンドまたは実行範囲 | 基点 | 候補 |
| --- | --- | --- |
| `npm test` | 85 件成功、終了コード 0 | 85 件成功、終了コード 0 |
| `npm run build` | 比較対象外 | TypeScript と Vite 成功、終了コード 0 |
| `cargo check --offline --locked -p mederium-desktop --features app-shell` | 比較対象外 | 成功、終了コード 0 |
| `cargo test --offline --locked -p mederium-desktop --lib garden_management -- --test-threads=1` | 新規試験 | 空き境界・Fake ターン・ロールバック・再起動の 4 件成功、終了コード 0 |
| `cargo test --offline --locked -p mederium-desktop --features app-shell,custom-protocol,tauri/test --lib -- world_place_and_local_transfer_commands_use_the_main_window_and_current_native_context garden_management --test-threads=1` | 既存試験に対象限定 IPC の条件を追加 | MockRuntime の通常版 IPC 1 件と Native 4 件が成功、終了コード 0 |
| `python -B -m unittest discover -s scripts -p test_resource_retirement.py -v` | 35 件成功、1 件失敗、終了コード 1 | 同じ 1 件。旧 `WorldUsageHistory.tsx` の検出は [#360](https://github.com/mikoto2000/Mederium/issues/360) を参照 |
| `npm run format:check`、`cargo fmt --all --check`、`python -B scripts/check_docs.py`、`git diff --check` | 比較対象外 | 各終了コード 0。台帳検査器の単体試験 12 件成功 |
| 新規 Playwright の「箱庭のツリーで観察先を切り替えずに別世界と場なし世界を見る」 | 別世界のボタンを取得できず失敗、終了コード 1 | 新規 `garden-management.spec.mjs` は 5 件成功、終了コード 0 |
| Playwright の `resource-app`、`garden-actions`、`preparation-entry`、`usage-history` | 40 件成功、18 件失敗、終了コード 1 | 既存 40 件と新規 5 件成功、基点と同じ 18 件失敗、終了コード 1 |
| Native の `generation2::observation_scope_tests`、`generation2::management_tests`、`resource_driver::tests::scheduler_contracts`、`resource_driver::tests::context_contracts`、`resource_driver::tests::accounting_owner` | 12・3・9・6・1 件成功、各終了コード 0 | 12・3・9・6・1 件成功、各終了コード 0 |

Playwright は `MEDERIUM_PLAYWRIGHT_CHANNEL=msedge`、`--workers=1 --timeout=15000 --reporter=list` を指定。基点 Red は `--timeout=9000`。同時作業とのポート競合を避けるため、`playwright.config.mjs` のポートを試験ごとに専用化した。Native は `CARGO_BUILD_JOBS=2`、`RUST_MIN_STACK=8388608` を指定。基点の全 Native スイートは、隔離環境によるアクセス失敗が複数出たうえ一部が終了しなかったため停止し、上記の関連モジュールを同じ基点のバイナリで再実行した。Playwright 既存 18 件の失敗はケース名の集合も一致した。個別ログはローカルの `.worktrees/issue-354-baseline` に保存した。

Edge の新規試験は [garden-management.spec.mjs](../../../ui/tests/e2e/garden-management.spec.mjs)。Native は [garden_management.rs](../../../crates/mederium-desktop/src/resource_driver/tests/garden_management.rs) の 4 件と [resource_registry_tests.rs](../../../crates/mederium-desktop/src/application/resource_registry_tests.rs) のモック IPC を参照。

## 残作業

Windows WebView2 の実画面と、最新 main への統合後の回帰・CI は別途確認する。並行作業の #352 の住人管理と #355 の開閉状態は、統合時に同じ画面と Native 境界を照合する。個別削除は #353 で扱う。ローカル候補の独立レビュー後に PR を作る。実利用 DB、実アカウント、実 LLM は検証に使用していない。
