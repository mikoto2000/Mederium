# #376 モデル確認の案内と世界依存の調査

[Issue #376](https://github.com/mikoto2000/Mederium/issues/376)・[IMP-121](../../product/IMPROVEMENT_BACKLOG.md#imp-121) の部分対応。関連要件は R08・R09・R16・R33・R46、関連受け入れ条件は AC46・AC95・AC111・AC112・AC137。実行比較の基点は取得時の公開 `origin/main` `e955870c3b30ed575739b54ce974cdc921d2fd0e`。設計時点 `d4c59ef` から製品・試験コードへの差分はない。その後の公開 main `984a697ce671731f6f939f81f18c13ee2ac19655` までの変更は IMP-127 と関連項目の台帳更新のみで、候補を同コミットに載せ替えて文書・差分を再確認した。

設定の API 形式確認ダイアログと準備のモデル案内で、世界の登録状況を `observationWorlds`、現在の観察先を `catalog.world` で判定する。案内は世界ゼロ件、登録済みの世界に場がない、場はあるが観察先が未選択、一覧の未取得、再取得失敗を区別する。準備に出る「箱庭を開く」は画面移動だけを行う。場の選択と「この場を観察する」は既存の利用者操作で、観察開始も別操作となる。[設定](../../../ui/src/ResourceConnections.tsx) · [準備](../../../ui/src/ResourcePreparation.tsx) · [箱庭の対象と観察先](../issue-354/RUN_RESULTS.md)

## 世界依存の横断調査

分類は今回の部分対応時点の製品契約を示す。対応と検証は部分対応の範囲を示す。恒久対応の実装と検証は [世界非依存の確認と利用量](WORLD_INDEPENDENCE_RUN_RESULTS.md) を参照。

| 機能 | 現行分類と根拠 | 対応と検証 |
| --- | --- | --- |
| 接続先の追加・編集、送信先承認、認証情報、モデルの登録と手動設定 | 不要。接続先・登録モデルの ID と版を対象とする。[設定UI](../../../ui/src/ResourceConnections.tsx) · [IPC アダプター](../../../ui/src/platform/resourceTauri.ts) | 既存の経路・認証と保存を使用。世界なしの登録・手動保存、承認・認証の Fake 回帰。 |
| モデル一覧取得と取得履歴 | 条件付き。明示 GET は世界なしで実行できる。Native は現在の世界がなければ取得記録の `world_id` と `period_id` を空で保存できる。標準の履歴 SQL は指定の世界 ID を検索する。[GET と記録](../../../crates/mederium-desktop/src/resource_driver/operations/model_list.rs) · [履歴SQL](../../../crates/mederium-desktop/src/resource_ledger/usage_history.sql) | 既存の明示 GET、承認切れ、認証変更を Fake 回帰。世界 ID を持たない取得履歴の参照は残件。 |
| API 形式確認、モデル応答確認 | 固定入力は世界・場・住人・記憶を参照せず、恒久対応で世界・観察先を不要にした。`ConnectionTest` の実行行は世界非所属（`world_id` NULL）を許容する。[形式確認](../../../crates/mederium-desktop/src/resource_probe/format_check.rs) · [応答確認](../../../crates/mederium-desktop/src/resource_probe.rs) · [実行スキーマ](../../../crates/mederium-desktop/schema/resources_0082.sql) · [世界非依存の検証](WORLD_INDEPENDENCE_RUN_RESULTS.md) | 部分対応では案内と既存操作の Fake 回帰。恒久対応で世界ゼロ件・観察先未選択での実行、候補の有効性、記録・照会を Native/合成 SQLite と Fake IPC で確認した。 |
| 未所属住人の登録・設定・入出力・削除 | 条件付き。定義とモデルの登録・設定、住人のみの入出力は世界不要。削除は旧所属に未解決の利用があれば制約を受ける。[#352](../issue-352/RUN_RESULTS.md) · [削除](../../../crates/mederium-desktop/src/generation2/resident_deletion.rs) · [#356](../issue-356/RUN_RESULTS.md) · [#357](../issue-357/RUN_RESULTS.md) | 現行の所属・削除保護を適用。この回帰では未所属住人だけの取り込みと明示複製を Fake IPC で確認。削除と Native/DB は既存証跡を参照。 |
| 持続力・記憶特性評価 | 必須。R46 は通信を伴う評価を所属後と定める。評価は本人・モデルの版、実行・会計、旧所属の未解決試行に結び付く。[R46](../../product/REQUIREMENTS.md#r46) · [Native の関連付け](../../../crates/mederium-desktop/src/resource_binding.rs) | 現行の所属条件を適用。未所属での通信評価は仕様判断を要するため、今回の対応外。 |
| 利用量・診断・復旧 | 世界別の照会は世界を指定する。世界に所属しない接続確認の記録は世界を指定しない検索・未確定明細で参照する。DEV の実行投影は世界 UUID を取る。[利用量画面](../../../ui/src/ResourceUsageHistory.tsx) · [復旧](../../../ui/src/ResourceRecovery.tsx) · [DEV 診断](../../../crates/mederium-desktop/src/diagnostic_observations.rs) | 選択世界の照会、名称が重なる現役・削除済み世界、欠測・未確定、CSV を Fake 回帰。恒久対応で世界非所属の履歴・CSV・未確定明細を Native/合成 SQLite と Fake IPC で確認した。 |
| 場の作成、招待、観察、世界固有の操作 | 必須。対象世界・場とその版に基づく。箱庭の管理対象と観察先、利用量や住人の閲覧対象は別に扱う。[一覧取得](../../../crates/mederium-desktop/src/generation2/observation_coordinator.rs) · [#354](../issue-354/RUN_RESULTS.md) | 既存の明示切替を Fake 回帰。準備の案内や手動保存から観察先を暗黙設定する IPC は0件。 |

案内修正に別 Issue の必須先行はない。#373 は通知の配置と対象、#379 は共通ヘッダーと閲覧対象を扱う。#372・#375・#378 と準備・設定を統合するときは、#377 の取り込み結果を閉じ、準備へ戻り、観察先未選択のままモデル案内と箱庭への導線に到達できることを合同回帰する。現行の履歴 SQL で世界 ID のないモデル一覧 GET を表示する標準入口は確認できなかった。 [#373](https://github.com/mikoto2000/Mederium/issues/373) · [#377](https://github.com/mikoto2000/Mederium/issues/377) · [#378](https://github.com/mikoto2000/Mederium/issues/378) · [#379](https://github.com/mikoto2000/Mederium/issues/379)

## Issue の受け入れ条件との照合

番号は #376 本文の順番。

| 条件 | 確認結果と残件 |
| --- | --- |
| 1. 世界・場・住人ゼロ件 | Fake IPC で登録済みモデルの手動 `OpenAIResponses` 保存が1件、候補 ID は未指定、他の変更・確認・送信 IPC が0件。既存の接続先とモデル登録も回帰。世界ゼロ件での確認実行・結果反映は未達。 |
| 2. 複数世界・切替・最後の世界の削除後 | 同名の合成世界2件を場の有無で区別し、一覧が再び0件になった際に案内が戻ることを確認。既存の世界切替、現役・削除済み世界の履歴分離は Fake 回帰。実削除・再起動、世界をまたぐ候補有効性と世界非所属の記録は未確認・未達。 |
| 3. 登録済みで観察先未選択 | 設定と準備で旧案内を再現して修正。作成済みの場なし世界と取り込み済みの場あり世界の合成スナップショットを切り替える。既存のサンプル取り込み経路でも、観察先の適用前に新規世界作成の案内が消え、応答確認が出ないことを確認。世界や観察先の自動設定は0件。観察先未選択での明示実行は未達。 |
| 4. 安全条件 | Fake IPC で既存の送信先承認、接続先の認証情報変更時のモデル一覧候補破棄、API 形式確認の経路変更・取消・遅延結果・Unknown、既存の観察停止を回帰。Native の安全条件は既存の記録と今回の差分を照合。 |
| 5. 世界非所属の記録と復旧 | `usage-history.spec.mjs` で確定・欠測・未確定の区別、削除済み世界、CSV を回帰。世界非所属の利用量・復旧の参照は未達。 |
| 6. 横断調査 | 上表を記録。接続確認の実行、候補、利用量・復旧の世界依存は #376 で追跡。未所属住人の通信評価は R46 の現行条件を記録。 |
| 7. 三層の検証と文書 | UI単体と Fake IPC/Playwright を実行し、README、UI 仕様、受け入れ条件、IMP-121 を更新。今回の Native/DB 再実行は未実施。 |

## 実測と安全性レビュー

Windows の Node.js 24.22.1、Playwright 1.66.1、Edge ヘッドレスを使用。基点は独立コピー、候補は #376 worktree。新規モデル確認のブラウザ試験はループバックの合成 fixture と Fake IPC を使用した。npm のオフライン取得で社内ミラーのキャッシュが揃わなかったため、既存 worktree から同じ版の依存を候補と基点へコピーした。

| 検証 | 基点 | 候補 |
| --- | --- | --- |
| `npm test` | 80成功。追加単体テストを当てると対象の6件中1件が旧案内で失敗。 | 81成功、終了コード0。 |
| 追加・改訂した案内の Playwright 2件 | テストのみ当てた基点で2件とも旧案内の表示で失敗、終了コード1。 | 対象2件成功。 |
| Edge の `model-onboarding`、`resource-app`、`usage-history` を1ワーカーで実行 | 64成功・2失敗、終了コード1。 | 65成功・同じ2失敗、終了コード1。 |
| `npm run build` | 成功、終了コード0。 | 成功、終了コード0。 |
| `npm run format:check`、`git diff --check`、文書・台帳検査 | 比較対象外。 | 成功、終了コード0。 |

基点と候補で共通の既存失敗は、同名モデルの応答確認ダイアログの文言期待値（`承認すると`）と、複数世界の復旧試験で要求される初回 `world_usage_chart` の1件不足。 [既存試験](../../../ui/tests/e2e/resource-app.spec.mjs)

差分レビューでは、世界一覧と取得状態を案内にのみ使用すること、形式確認・応答確認の入口、候補の照合、認証、明示承認と取消、停止、送信、隔離、利用量処理の既存条件を確認した。Native、IPC、SQLite スキーマ、依存関係とライセンスの差分は0件。#340 には合成 v72・v73・v75・v76・v77・v78 の旧DBで、旧予算と Unknown を保持し、起動時に自動開始・再送せず、遅延精算を元期間に帰属させ、同一 ID の並行予約を1件に制限した追加証跡がある。既存失敗、実運用DB、WebView2、実運用の制御は同記録の未確認事項。 [#340 の追加検証](../issue-340/RUN_RESULTS.md#受入条件56の回帰予算廃止の後続検証) · [PR #348 の追記](https://github.com/mikoto2000/Mederium/pull/348#issuecomment-8282487677)

今回は隔離 UI 試験と静的差分レビューまで。Native/合成 SQLite の再実行、実ユーザーDB、製品起動、WebView2 での回避手順、実 LLM、配布環境、合同回帰は未確認。PR・CI・main 統合は連携担当の後工程。
