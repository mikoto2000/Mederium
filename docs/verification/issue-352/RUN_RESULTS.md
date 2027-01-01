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
- 実利用DB、実アカウント、実LLM、外部送信、実利用者の WebView2・OS ファイルダイアログは未検証。公開PR・CI、統合後回帰は未実施。旧版の複数の要素を組み合わせた利用者バックアップ、全OS、後続 #351 の独立選択と #353 の個別削除UIは検証対象外。

## 独立レビューの修正

独立レビューの比較対象は `78523f4cfd5c89e981b85bca82764e0afa484b60`、基点は `8285987b4d64eadf9199a228ca339728356e9e54`。独立レビューの再現ログは元の worktree に保全し、修正のログを実装 worktree の `.workflow-state/issue-352/review-fixes/` に記録した。

| 指摘と関連条件 | 回帰テストで照合した内容 |
|---|---|
| 1. 削除対象の管理定義（AC120・AC121、Issue 条件4〜6） | `last_place_and_world_deletion_preserve_private_experience_and_original_scope` で場・世界の削除入口を通し、対象の管理定義・キュー・所属参照の除去、他世界と本人の定義・経験・出典の保持を照合する。 `stopped_world_deletion_keeps_app_settings_and_gives_the_next_samples_fresh_ids` で世界と配下の場の管理定義を除去し、途中障害時には両方を復元する。確定利用7を旧世界の明細で確認する。 |
| 2. 移住先の持続力評価（AC138〜140、Issue 条件4・6） | `settled_failed_stamina_can_start_an_explicit_new_assessment_after_moving` で元の世界の失敗・利用11の確定精算と再試行レビューを保持し、移住先の一覧から旧実行の復旧IDを除外する。旧IDの再試行を拒否し、新IDで行き先の予約まで通す。新規実行の送信記録0件と、別住人に Unknown が残る場合の移住拒否を照合する。Playwright の `a new stamina assessment in the current world requires explicit confirmation` で準備の導線から確認を開き、確定後に Fake IPC が1件だけ評価コマンドを受け取る。 |
| 3. 準備の場未配置（AC139、Issue 条件3） | Playwright の `preparation guides an unplaced resident to explicit placement` で、場未配置の表示、招待ボタン0件、対象住人の場の選択肢を照合する。確認を中止した場合の配置コマンドは0件。 |

元の独立レビュー候補では、追加した持続力の試験で旧実行IDが返り、Playwright の準備画面試験で「場未配置」が表示されなかった。管理定義を除去する直前の候補では、場を削除した後も管理定義・キュー・所属参照が各1件残った。3件とも修正前に失敗を確認した。

| 実行コマンドまたは実行ファイルのフィルター | 修正後の結果 |
|---|---|
| `cargo test --offline -p mederium-desktop --lib --no-run` | 終了コード0 |
| Native 実行ファイルに `last_place_and_world_deletion_preserve_private_experience_and_original_scope stopped_world_deletion_keeps_app_settings_and_gives_the_next_samples_fresh_ids settled_failed_stamina_can_start_an_explicit_new_assessment_after_moving initial_stamina_requires_fresh_pending_and_funding_before_count_metadata` | 4成功、終了コード0 |
| Native 実行ファイルに `generation2:: resident_portability:: resident_file_lifecycle world_set::native_tests context_contracts --test-threads=6` | 93成功・基点と前候補にもある旧v67 fixtureの1失敗・子プロセス用1件対象外、終了コード101 |
| Native 実行ファイルに `resource_binding::tests compatible_recovery_keeps_unknown_and_retries_stamina_for_both_formats --test-threads=6` | 14成功、終了コード0 |
| `npx playwright test ui/tests/e2e/resident-membership.spec.mjs --workers=1 --reporter=list` | 4成功（追加2件を含む）、終了コード0 |
| `npm run test:resources-e2e -- resource-app settings-file-transfer model-onboarding garden-actions preparation-entry resident-cards usage-history resident-membership --workers=3` | 81成功・18失敗、終了コード1。既存7ファイルは77成功・18失敗で、基点と失敗のテスト名とエラー見出しが一致 |
| `npm test`、`npm run build`、`npm run format:check`、`cargo fmt --all --check` | UI 単体85成功、すべて終了コード0 |
| `cargo check --offline -p mederium-desktop --features app-shell` | 終了コード0 |
| `python -B scripts/check_docs.py`、`python -B -m unittest discover -s scripts -p test_backlog_contract.py -v` | Markdown 461ファイル、台帳検査12件、両方終了コード0 |

旧v67の既存fixtureは、現行DBから一部を巻き戻す際に schema 78 の `companion_approvals` が残って再開時に失敗する。旧v67の定義一式からDBを作る確認は残件。

接続・承認・停止の既存経路を使い、所属変更、削除、画面表示で自動評価は行わない。管理定義の除去は対象IDに限定し、私的記憶と実行・精算・承認の台帳への書き込みを持たない。依存関係とライセンスの差分は0件。

## 再レビューの指摘と #355 の取り込み

`307e9c130d28c9596e84b99915d069780941cb10` の独立再レビューでは、削除対象の管理定義と場未配置の案内が修正済みと確認された。通信中断後に利用実績を精算して移住した住人に、新規評価が利用できない理由の表示を追加した。既存の新規評価条件では、旧試行の未送信証明か、通信の応答記録と確定利用量の全口座精算が必要となる。通信中断の事実は精算後も保持する。旧実行の復旧操作は移住先の画面に表示せず、当該住人の新規評価は引き続き拒否する。

[#355 の統合](https://github.com/mikoto2000/Mederium/pull/363) を含む `origin/main` の `82342c46558aea544f0021aa30ff370ee1508a2e` を通常マージした。マージコミットは `63fadf2223c74cedb160e079c48f24a7783d208f`。#355 のツリー開閉の実装と試験に競合は発生しなかった。

- `settled_interrupted_stamina_explains_refusal_after_moving` は合成の通信中断を Native に記録し、利用量 Unknown 時の移住拒否、明示確認による利用量11の元世界での精算、移住後の拒否理由と旧復旧IDの非表示を照合する。移住先の新規実行は0件。応答が記録された別の合成ケースは、引き続き新規IDで評価を準備できる。
- Playwright の `preparation and the resident card explain a prior-world stamina interruption` は準備画面と住人カードの両方で理由を確認する。新規評価および旧復旧の操作を表示せず、Fake IPC の操作呼出しは0件。修正前はNativeの理由項目と準備画面の理由が欠け、対応するテストが失敗した。
- 実行可否、承認・停止・会計・接続隔離・再送防止の判定は既存のまま。Native から画面へ返す追加項目は固定の理由コードに限る。レビューの元の証跡を保全し、今回のログは `.workflow-state/issue-352/rereview-fix/` に保存した。

| コマンドまたは Native 実行ファイルのフィルター | 結果 |
|---|---|
| `cargo test --offline -p mederium-desktop --lib --no-run` | 終了コード0 |
| `settled_interrupted_stamina_explains_refusal_after_moving settled_failed_stamina_can_start_an_explicit_new_assessment_after_moving initial_stamina_requires_fresh_pending_and_funding_before_count_metadata last_place_and_world_deletion_preserve_private_experience_and_original_scope stopped_world_deletion_keeps_app_settings_and_gives_the_next_samples_fresh_ids independent_registration_reopens_then_requires_world_placement_and_separate_invite` | 6成功、終了コード0 |
| `generation2:: resident_portability:: resident_file_lifecycle world_set::native_tests context_contracts --test-threads=6` | 93成功・旧v67 fixtureの既存失敗1件・子プロセス用1件対象外、終了コード101。失敗したテストは前候補と同一 |
| `resource_binding::tests compatible_recovery_keeps_unknown_and_retries_stamina_for_both_formats --test-threads=6` | 15成功、終了コード0 |
| `npm run test:resources-e2e -- resident-membership observation-world-tree garden-additions --workers=1 --reporter=list` | #352 の5件と #355 の28件が成功、終了コード0。 Edge と Fake IPC を使用 |
| 上記の対象に `preparation-entry` を追加 | 35成功・既存の1失敗、終了コード1。失敗は予算待ちの文言確認で、#355 の統合前比較と同じ。選択先による準備入口の切替は成功 |
| `npm test`、`npm run build`、`npm run format:check`、`cargo fmt --all --check` | UI 単体85成功、すべて終了コード0 |
| `cargo check --offline -p mederium-desktop --features app-shell` | 終了コード0 |
| `python -B scripts/check_docs.py`、`python -B -m unittest discover -s scripts -p test_backlog_contract.py -v` | Markdown 462ファイル、台帳検査12件、終了コード0 |

修正候補の独立再レビュー、実利用DB、実アカウント、実モデル、実機 WebView2、OS ファイルダイアログは未確認。製品からの外部送信は0件。
