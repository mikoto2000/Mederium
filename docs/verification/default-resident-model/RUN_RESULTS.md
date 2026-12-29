# 新規住人の既定モデルの検証

2026-12-28。対象は [#279](https://github.com/mikoto2000/Mederium/issues/279)、[R17](../../product/REQUIREMENTS.md)、[AC40](../../quality/ACCEPTANCE_CRITERIA.md) の登録時初期選択、[IMP-020](../../product/IMPROVEMENT_BACKLOG.md#imp-020) と [IMP-022](../../product/IMPROVEMENT_BACKLOG.md#imp-022)。初回の基点は `6b6c945`。#281 の統合後に [`17a973b`](https://github.com/mikoto2000/Mederium/commit/17a973b79df54dd77ee868cbf3732089ef881d47) へ再ベースした。 #277・#278 の統合後の基点は [`8845876`](https://github.com/mikoto2000/Mederium/commit/8845876d86e524d6a1bdf3c11bc064d9222cedd4)。

| Issue の条件 | 軽量検証 | 統合候補で確認する項目 |
|---|---|---|
| 複数住人を迎える操作の簡素化 | UI テストで初期選択、同名モデルの接続先表示、評価2項目の初期オフを確認。IPC アダプターの保存・解除は各1コマンド。合成ブラウザーで連続登録・個別選択・未設定の登録要求を照合 | Windows 通常版で連続登録と保存後の表示を確認 |
| 実効値、既定変更、退役 | UI テストで登録済み住人の個別値と未設定を確認。合成 SQLite で新規作成と 0070 からの移行、古い更新版の拒否、既存住人の割当保持、退役と解除のコミット・ロールバック、再オープン後の保持を確認。入力中の退役と選び直しは合成ブラウザーで確認 | Windows 通常版の再起動と別世界表示、利用中モデルの削除拒否、退役モデルの指定拒否 |
| 関連回帰 | 既存 UI テストを含め73件通過。Native の管理境界とサンプル取り込み時の保存・無送信を確認。合成ブラウザーで #281 の貼付・取消、#277 のサンプル取り込みと手動の連続登録、評価確認を検証 | 場移動・住人移住と複製、住人ファイル、#163・#209・#211〜#213 の準備。承認した評価だけ送信し、取消・再送・開始の境界を Native Fake で確認 |
| 利用手順と設計判断 | README、R17、AC40、Q42/Q44、IMP-020・022 を更新 | 独立レビュー、統合後に手順と通常画面を照合 |

対象テストの Red はモデル選択と IPC の2件。Green は `npm test` 71件。SQLite の軽量確認は Python の合成インメモリ接続で移行を適用し、製品の更新 SQL と退役トリガーを実行した。

TypeScript と Vite の製品ビルド（`npm run build -- --configLoader native`）、UI/Rust 書式、製品構造、文書、台帳検査器12件、起動設定とアイコンの静的検査2件は成功。追加 Playwright ケースは JavaScript の構文を検査した。共用の npm 依存に Playwright がなかったためケース一覧は取得できていない。起動検査の全件実行は内部の Cargo 呼び出しで Windows の cp932 デコードエラーを観測して中断し、静的検査2件を個別実行した。

## #281 統合後の軽量検証

GitHub の main とローカル `origin/main` が `17a973b` で一致し、[#281](https://github.com/mikoto2000/Mederium/issues/281) は完了で閉じている。main の公開済み移行は `0070` まで。今回の差分は `resources_0071.sql` 追加と `SCHEMAS` 登録で、公開済み SQL に差分はない。合成 SQLite ファイルに新規作成と `0070` からの移行を適用し、再オープン、更新版照合、既存住人の割当保持、退役と解除の原子性を確認した。

`npm ci --offline --ignore-scripts --no-audit --no-fund` で専用 worktree に依存を導入した。`npm test` 71件、`npm run build`、`npm run format:check`、`cargo fmt --all -- --check`、製品・文書・台帳・起動設定の静的検査が成功した。

自動割当のループバックポートでヘッドレス Chrome／Playwright を1 workerで実行し、4件成功。#281 の貼付ケース、500 px と1182 pxのナビゲーション・登録時評価確認、#279 の通常登録ケースを実行した。#279 では合成 PNG のプレビューを閉じて破棄し、再度開いて別の画像と初期選択モデルが同じ登録要求に入ることを確認した。続く登録に画像は残らず、モデル変更・退役・選び直しを Fake で確認した。システムクリップボードや実サービスを使っていない。

## #277・#278 統合後の軽量検証

[#277](https://github.com/mikoto2000/Mederium/issues/277) は完了で閉じている。PR #286・#287 を含む GitHub main の `8845876` とローカル `origin/main` を照合した。#278 の公開済み `0071` を保持し、#279 の追加を `0072` へ繰り下げた。合成 SQLite で新規、`0070` と `0071` からの移行、`0067` までの試験用巻き戻しと再適用を確認した。更新版、再オープン、外部キー、退役のロールバック、情景キューの既存移行テストも確認した。

合成 Chrome の対象10件が成功した。既定モデルと既存世界・個別割当がある状態で「雨窓の休憩室」を追加し、確定直後は既存世界・プロファイル・設定を保持した。明示して新世界を開くと、住人はモデル未設定・世界予算未設定・停止状態だった。手動登録では既定モデルと別プロファイルを1人ずつ保存し、評価2項目は初期オフ、外部要求・評価コマンド・観察開始コマンドは0件。Fake の利用実績に増加はなかった。既存の #277 の準備試験はモデル名だけの旧ラベルを探してタイムアウトしたため、接続先付きラベルを検査し登録 ID で選択する形に更新して成功した。#281 の貼付と #278 の情景も回帰した。

この段階では Fake ブラウザーと SQLite 単体を検証した。Native の実行結果は以下に記録する。

`npm test` 73件、`npm run build`、UI/Rust 書式、製品・文書・台帳・起動設定の静的検査は成功。実利用 DB、実 LLM、Windows 画面、システムクリップボードには触れていない。

## 専用 F: ターゲットでの Native 検証

GitHub main とローカル `origin/main` は `8845876`。公開済み `0071` と #279 の `0072` を照合した。Windows x64、Rust 1.99.1、最大4ビルドジョブ・2テストスレッド、オフライン。ターゲット・実行ログ・合成 SQLite は `F:\project\mederium-builds\issue-279-native-target` 配下に置いた。

| 実行 | 結果 | 原本 |
|---|---|---|
| Native の登録、操作世代、既定設定、ワールドセット | `598a039` で46件成功・2件既定除外。500ターンの合成観察を含む。固定ループバック TLS 1件と、親の試験が起動する子プロセス専用1件は単独実行の対象外 | `evidence/headless-targeted.log` |
| Native の新規・旧スキーマ、ワールドセット、既定と個別モデルの手動登録 | `8379a6a` で18件成功・子プロセス専用1件を既定除外。Native で新規作成、`0070` からの情景キューの移行、`0067` の受入記録の再適用を確認 | `evidence/headless-final.log` |
| Tauri モックの通常コマンド登録 | `8379a6a` で8件成功・対話式 WebView2 2件を既定除外。既定保存の更新版照合、リモート origin 拒否、停止後の古い操作コンテキスト拒否を確認 | `evidence/tauri-ipc.log` |
| 既存の巻き戻し fixture の回帰 | `8379a6a` で本文再オープンと旧承認保全の2件成功 | `evidence/legacy-replay.log` |
| Tauri 起動と保存先の回帰 | `python -X utf8 -B scripts/test_tauri_startup.py` の4件成功。前回中断した Cargo 出力のデコードは UTF-8 指定で通過 | `evidence/tauri-startup.log` |

同じ隔離 SQLite で、既定モデルのある既存世界へサンプルを取り込んだ直後は、住人のモデルと世界予算が未設定で、既存世界の定義・割当・設定と利用実績を保持した。明示切替後、手動登録した2人のモデル ID が既定と個別指定に一致し、両評価の受入結果は `NotSelected`。取り込みと登録で実行・dispatch・usage は増えず、停止したままで Fake ワイヤの呼び出しは0。合成 Chrome でもサンプルと手動登録の3件が通過した。評価チェックの初期値はオフで、評価・観察はそれぞれの明示操作で始まる。

初回の headless コンパイルは2分21秒、500ターンを含む試験は112秒。Tauri モックの初回コンパイルは4分04秒、試験は13秒。ログには開始したコミットに対応する出力を保持した。追補以降の試験対象 tree は `44c9100bd643a314b993474297ce18bc50749c23`。

## 独立レビュー後の #283 統合

独立レビューは旧候補 `54cff3a` の AC 1・2・4 を GO、最新 main での AC 3 の回帰と競合解消を HOLD と判定した。GitHub main とローカル `origin/main` が [`eaeccbc`](https://github.com/mikoto2000/Mederium/commit/eaeccbc26b333a17b0cc6ee5e0cb2a405bed4cc8) で一致することを確認し、統合コミット `94ff193`（tree `ab6c9a3e2b69edb5e01909bb93eee05ec6b49d28`）を作成した。

Tauri 登録試験は、通常版だけでサンプルプレビューを開く分岐と、通常版・診断版に共通する既定モデル保存、古い操作コンテキストの拒否を保持した。ブラウザー fixture は既定モデル用のデータとコマンドを残した。通常版・診断版の許可リスト、製品のコマンド登録、fixture を照合し、#283 で削除された評価 UI と評価コマンドが復活していないことを確認した。公開済み `0001`〜`0071` の SQL は main と同一で、追加は `0072` のみ。

- **AC 1**。合成 Chrome で既定モデル付きの連続登録、個別指定、未設定、評価2項目が初期オフであることを確認。
- **AC 2**。既定の変更、既存住人の割当保持、入力を保ったままの退役モデルの選び直しを確認。合成 SQLite の新規・`0070`／`0071` からの移行と `0067` の再適用、再オープン、古い更新版の拒否、退役の解除とロールバックが通過。
- **AC 3**。Playwright 全88件が通過。登録時評価の確認、観察の明示開始、住人ファイル、サンプル・ワールドセット、貼付を含む。既存の複数世界・場切替と住人複製の fixture は、500×650 と1182×832で2件通過した。
- **AC 4**。README の操作名と、R17／AC40 の限定適用、Q42／Q44、IMP-020／022 を照合。製品、文書、台帳の静的検査が通過。

UI 単体69件、製品 UI ビルド、UI/Rust 書式、起動設定とアイコンの静的検査2件、情景移行の既存 SQLite テスト1件が成功した。Playwright は自動割当のループバックポート、1 worker、ヘッドレス Chrome の合成 fixture で実行した。原本は専用 worktree の `.workflow-state/issue-279-review-playwright.log` と `.workflow-state/issue-279-review-multi-scope.log`。

### #283 統合後の Native・IPC 回帰

検証したソースは `202713a`（tree `a5b4e379b2d1b4d4c8a09ef284a471a237b76aac`）。通常版5件、診断版6件の Tauri モック IPC が通過した。いずれも合成の有効なプロファイルを既定に保存し、更新版の再利用を拒否し、停止前の操作コンテキストによる解除が `GateClosed` になった後も、保存したプロファイル ID と更新版が snapshot に残ることを照合した。通常版のサンプルプレビューと診断版の不許可も確認した。

最初の通常版実行では、旧ビルドが Git 管理外の `permissions/autogenerated` に残した評価 IPC の権限定義により、廃止コマンドへの拒否メッセージの検査が1件失敗した。該当する生成済み TOML 16件だけを専用 worktree の `.workflow-state/issue-279-retired-evaluation-permissions` に退避し、両版の再構築が通過した。権限の追加やテストの緩和は行っていない。

実行ログは専用ターゲットの `evidence/review-eaeccbc` に保存した。通常版の初回は `tauri-regular.log`、再検証は `tauri-regular-clean.log`、診断版は `tauri-diagnostic.log`。最大4ビルドジョブ・2テストスレッドで直列実行し、実 GUI・実利用 DB・実 LLM・システムクリップボードを使用していない。

同じ `202713a` で Rust ワークスペース全体を実行し、765件成功・34件既定除外・失敗0。起動検査4件も成功した。原本は `evidence/review-eaeccbc/workspace-native.log` と `tauri-startup.log`。

### #288・#275 の追加統合

検証中に main が進んだため、[#288](https://github.com/mikoto2000/Mederium/issues/288) と [#275](https://github.com/mikoto2000/Mederium/issues/275) を含む [`cd1328d`](https://github.com/mikoto2000/Mederium/commit/cd1328d729eb2d8143b00485e0e09540ec1e7284) を取り込んだ。統合コミットは `8a6edf5`（tree `4b11f4fcc420acf6d596875eb2cdb5aab152b5ad`）。追加の競合は製品検査の明示 IPC 一覧1ファイルで、履歴検索・文脈取得・既定モデル保存を併記して解消した。

最新版でも公開済み移行 `0001`〜`0071` は同一で、`0072` が新規追加の1件。合成 SQLite で新規・`0070`／`0071` からの適用、既定の更新版、退役と解除、ロールバックを再確認した。通常版・診断版で履歴検索と既定保存が許可され、評価 UI の権限は含まれない。UI 単体70件、製品 UI ビルド、製品・文書・台帳、情景移行、Rust/UI 書式の検査が成功した。
ヘッドレス Chrome で Playwright 全91件が通過し、履歴検索と複数世界・場切替・住人複製の追加 fixture も各2画面幅で通過した。原本は専用 worktree の `.workflow-state/issue-279-cd1328d-playwright.log` と `.workflow-state/issue-279-cd1328d-related-ui.log`。

`8a6edf5` の関連 Native 単体は45件成功・子プロセス専用1件を既定除外、ターン・利用者向け投影・登録の結合試験は14件成功。サンプル取り込みと既定・個別モデルの手動登録、退役、移住／複製、明示評価、操作コンテキストと新規・旧スキーマの回帰を含む。通常版モック IPC 5件、診断版6件も再実行して成功し、既定モデルの ID と更新版の保存、停止前のコンテキストでの解除拒否、#283 の廃止コマンドの拒否、#275 の検索と文脈取得を確認した。

最新候補のログ原本は同じ F: 専用ターゲットの `evidence/review-cd1328d`。対象ソースは `tested-source.txt`、各試験は `native-targeted.log`、`native-integration.log`、`tauri-regular.log`、`tauri-diagnostic.log`。

### #289 取り込み後の最終候補

最終基点は GitHub main とローカル `origin/main` が一致した [`05c1fb4`](https://github.com/mikoto2000/Mederium/commit/05c1fb4c06f43fece9486963d51a100e5f35d6a2)。[#289](https://github.com/mikoto2000/Mederium/issues/289) を取り込んだ `afd6510`（tree `146ff2e9b05a1038a41542a342e810e53d84cbc2`）で、Native 検証済み `8a6edf5` と Rust ソース、Tauri 構成、Cargo 設定、移行 SQL に差分がないことを確認した。

最終候補の UI 単体70件、Playwright 全93件、履歴検索と複数世界・住人複製の合成 fixture 各2画面幅、UI ビルド、書式、製品・文書・台帳の静的検査が成功した。ブラウザー原本は専用 worktree の `.workflow-state/issue-279-05c1fb4-playwright.log` と `.workflow-state/issue-279-05c1fb4-related-ui.log`。Native の関連59件と通常版5件・診断版6件の IPC 原本は上記の F: ログに保持した。

## 安全性の点検

既定が持つのは登録 ID と更新版。Native の停止時排他とセッション・epoch、SQLite の状態を照合する。資格情報、推論、予約、使用量の操作経路を呼ばない。有効な登録 ID と更新版の確認は一つのトランザクションで行い、モデル退役が失敗した場合は既定も維持される。評価確認に進んだ登録要求と確認結果を一組で保持し、既存の送信条件の照合を使う。追加依存なし。実データ、資格情報、実LLM、有料APIの使用なし。

## 未実施の検証

- 最終候補の Rust ワークスペース全体。#283 統合時点で全件を実行し、最新候補では関連範囲を選んで実行した。
- 隔離した開発データと Fake を使う Windows WebView2 実機で、設定保存、連続登録、再起動表示、#281 との組み合わせを確認する。
- PR、独立レビュー、CI、main への統合と回帰確認を後続工程で行う。

統合時の枠の目安は、Native ビルドと回帰でキャッシュあり5〜15分、初回20〜40分・一時領域15〜25 GB。Playwright は依存と Chromium が導入済みなら2〜5分、Windows の隔離データによる操作・再起動確認は10〜20分。
