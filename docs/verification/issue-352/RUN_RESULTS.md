# #352 住人の所属分離

対象は [IMP-110](../../product/IMPROVEMENT_BACKLOG.md#imp-110)、R41・R46、AC119〜122・AC137〜140。R48 の独立選択は後続 #351。採用範囲は [利用者の確定コメント](https://github.com/mikoto2000/Mederium/issues/352#issuecomment-8290880878) に従う。

基点は `8285987b4d64eadf9199a228ca339728356e9e54`。対象ブランチは `codex/issue-352-resident-membership`。Native は `ea41a56`、画面は `6e1367f`、登録の回帰試験は `821b3ab`。Windows x64、Rust 1.99.1、Node 24.22.1、Playwright 1.66.1、Microsoft Edge で検証した。Rust の隔離 SQLite と通常 ResourceApp の Fake IPC を使用した。

## Issue の受け入れ条件

| 条件 | 判定と証拠 |
|---|---|
| 1. 未所属の作成・再起動 | `independent_registration_reopens_then_requires_world_placement_and_separate_invite` で空DB登録、停止、再起動、同じID、再試行、観察候補0、実行0件を確認。Playwright で通常の住人タブから登録、所属、配置、所属解除、再読込後の同一住人を確認。 |
| 2. 世界・場なし／同時取り込み | `shared_intake_creates_only_unaffiliated_residents_even_in_world_creation_transaction` で空DBと世界・場作成トランザクションの両方を確認。Playwright で通常の「設定 → インポート・エクスポート」から世界・場なしのプレビュー・明示取込を確認。独立選択と新形式を含むワールドセットの入口は #351。 |
| 3. 状態と不整合 | Native で所属変更と配置を別々に確定し、招待適用前に移住を拒否した。直接SQLite更新で未配置在席、異世界の場、削除済み世界への所属、旧退役住人の在席を拒否した。 |
| 4. 移動・解除・削除 | Native の配置移動・移住・旧版の拒否・同じ操作IDの再試行と異なる内容の競合、更新中失敗のロールバック、場削除の取消を確認。Fake IPC の確認を取り消した時点で変更IPCは0件。個別削除の画面は #353。 |
| 5. 世界削除の原子性 | 既存の `world_deletion_tests` は名前・版・世代、処理中・未精算、失敗注入、再起動の回帰。新規の `last_place_and_world_deletion_preserve_private_experience_and_original_scope` は最後の場を削除して世界を残し、世界削除後に同じ住人を未所属へ戻すことを確認。 |
| 6. 本人データと会計 | 在席・初期記憶・H1・元気と来歴の扱い、元の公開履歴の非表示、再配置後の本人の位置追記を隔離DBで確認。確定会計、既知未精算・Unknown、接続隔離・解放証拠と実行の元所有者の回帰を別テストで確認。 |
| 7. DB移行と連携 | 公開済み schema 79 未満の SQL を保持。Native の schema 52・53・73・74・78 の合成DBで再開、本人投影とH1、受入IDを確認。SQLite 3.49.1 の別試験では schema 78 の2世界3場、既存退役・受入票・本人経験を照合し `foreign_key_check` は0件。未配置在席を含む別fixtureで移行全体が戻った。 |
| 8. 文書・運用 | R41・R46、AC119〜122・AC137〜140、データモデル、移住・削除・住人ファイル、利用手順と IMP-110 を更新。採否は採用、対応は検証中。 |

## 基点との実測比較

| 実行対象 | 基点 | 候補 |
|---|---|---|
| schema 78/79 に対する未所属登録と在席制約の直接確認 | `agents.world_id NOT NULL` で失敗、終了コード1 | 未所属の保存、未配置在席の拒否、外部キー照合成功、終了コード0 |
| Native 旧版移行・世界と場・住人ファイル・操作コンテキスト | 88成功・3失敗・子プロセス用1件対象外、終了コード101 | 93成功・1失敗・子プロセス用1件対象外、終了コード101 |
| 既存Playwright 7ファイル | 77成功・18失敗、終了コード1 | 77成功・同じ18失敗、終了コード1 |
| `npm run test:resources-e2e -- resident-membership --workers=1` | 新規テスト | 2成功、終了コード0 |
| `npm run test:resources-ui`（Chrome） | 最初の390 px `navigation` の mount がタイムアウト、終了コード1 | 同じ失敗。両版とも残19場面に未到達 |
| `npm test` | — | 85成功、終了コード0 |
| `npm run build`、`npm run build:memory-dev`、`npm run format:check` | — | すべて終了コード0 |
| `python -B -m unittest discover -s scripts -p test_resource_retirement.py -v` | 35成功・1失敗、終了コード1 | 35成功・同じ1失敗、終了コード1 |
| `cargo check --offline -p mederium-desktop --features app-shell` | — | 終了コード0 |
| Tauri MockRuntime の住人取り込み再確認 | — | 1成功、終了コード0 |
| `python -B scripts/check_docs.py` / `python -B -m unittest discover -s scripts -p test_backlog_contract.py -v` | — | Markdown 461ファイル・台帳検査器12件、終了コード0 |

Native は `cargo test --offline -p mederium-desktop --lib --no-run` でテスト実行ファイルを生成し、`generation2:: resident_portability:: resident_file_lifecycle world_set::native_tests context_contracts --test-threads=6` を指定して実行した。Windows の合成ファイル公開試験を含むため、比較は基点・候補とも同じ隔離条件で行った。両版で残る失敗は `world_set::native_tests::native_definition_round_trip_omits_local_state_and_stays_stopped`。現在のDBから一部の表を巻き戻して v67 として再開する既存fixtureが `Storage` を返す。基点で失敗した v73・v74 の検証は、候補では公開済み SQL で旧DBを構築して成功した。

Playwright の既存7ファイルは `resource-app`、`settings-file-transfer`、`model-onboarding`、`garden-actions`、`preparation-entry`、`resident-cards`、`usage-history` を同じ Edge と3ワーカーで実行した。最終候補は新規2件も合わせて79成功・18失敗。基点と同じ失敗は `resource-app` の12件、`garden-actions` と `preparation-entry` の各1件、`usage-history` の4件。旧UI分離検査は両版で `test_compiled_ui_has_no_detached_legacy_modules` が `WorldUsageHistory.tsx` を検出した。Playwright の関連失敗6件、390 px の失敗と旧UI分離検査は [#360](https://github.com/mikoto2000/Mederium/issues/360) を参照。

Tauri MockRuntime は `cargo test --offline -p mederium-desktop --features 'app-shell,custom-protocol,tauri/test' --lib native_repeat_confirmation_after_restart_checks_scope_without_mutating` でビルドした。Windows の合成ファイル公開が可能な条件で生成したテスト実行ファイルに同じフィルターを渡した。IPC で旧スコープと古いプレビューを拒否し、再起動後に同じ受入票を読み、明示的な追加コピーにだけ新IDと未所属状態を付けることを確認した。

基点・候補の実行ログは実装 worktree の `.workflow-state/issue-352/` に保存した。基点の比較用 worktree はログ保存後に削除した。

## 情報境界と未確認事項

- ストア全体の住人一覧に本人記憶・経験・資格情報を含めない。削除した場の公開位置を除去し、本人の経験は本人IDに絞った既存の投影で読み出す。取り込みプレビューは既存のローカルファイル選択、有限上限、確認ID・有効期限・追加コピー確認を使用する。
- 所属操作の終了結果と利用承認を独立させた。SQLite の書き込み中に版・所属・停止・未完了操作を照合する。利用量・実行・精算・接続隔離・Unknown の帰属を付け替えない。既存の明示評価・送信許可・観察開始は従来の適格性を使う。
- 依存関係とライセンスの差分は0件。製品 IPC の追加許可は通常版と診断DEV版の管理画面に限定した。
- 実利用DB、実アカウント、実LLM、外部送信、実利用者の WebView2・OS ファイルダイアログは未検証。独立レビュー、公開PR・CI、統合後回帰は未実施。旧版の複数の要素を組み合わせた利用者バックアップ、全OS、後続 #351 の独立選択と #353 の個別削除UIはこの証拠に含めない。
