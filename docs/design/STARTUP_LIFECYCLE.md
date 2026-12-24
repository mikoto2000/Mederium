# 通常版の起動時ライフサイクル（Issue #212）

2026-12-24 JSTの設計。調査基点は `origin/main` の `f23b7bbf258a687ae2e2ebb99c8541b82bd963e5`。起動状態の契約は [Issue #212](https://github.com/mikoto2000/Mederium/issues/212) に従う。以下の実装方式と検証手順は提案。関連する [#116 の観察](https://github.com/mikoto2000/Mederium/issues/116) と [#211 の登録時評価](https://github.com/mikoto2000/Mederium/issues/211) は別工程。

## 現行コードで確認した原因

- [G2の版15](../../crates/mederium-desktop/schema/resources_0015.sql#L8) は `Paused,0,0` でチェックポイントを作る。[起動時復旧](../../crates/mederium-desktop/src/generation2/recovery.rs#L7) は未完ターンを終端し、保存状態にかかわらず `Paused,0,1` を書く。その後、[Driverの構築](../../crates/mederium-desktop/src/resource_driver.rs#L271) も `WorldRun::recovered_scheduler` から `Paused` を作り、DBへ保存する。
- [登録済みのsnapshot IPC](../../crates/mederium-desktop/src/application.rs#L273) はDriverのライブ状態を返す。[住人カード](../../ui/src/ResourceManagement.tsx#L816) は評価実行ボタンに `Stopped` と実行意図なしを要求する。Nativeの[停止中操作](../../crates/mederium-desktop/src/resource_driver/operations.rs#L14) と[ストレージ側の停止境界](../../crates/mederium-desktop/src/storage/lifecycle.rs#L5) は安全な `Stopped` と `Paused` の両方を受け入れる。評価ダイアログと既存のNative判定は維持する。
- [スキーマ初期化](../../crates/mederium-desktop/src/resource_ledger.rs#L369) は適用済みSQLの原文を照合する。版15の書き換えは既存DBの起動拒否を招く。[世界削除SQL](../../crates/mederium-desktop/schema/purge_world.sql#L66) も `opened_once` を0にするため、マーカーや世界・履歴の有無だけではDBの新規作成を特定できない。

## 状態の決定

先に保存済みのチェックポイントと未完ターンの有無を確定する。各行の起動後は `runIntent=false`、稼働中ターン・スケジュール済みの推論・旧セッションの通信許可なし。

| DBの条件 | 起動直後 | 判断 |
| --- | --- | --- |
| 製品用G2スキーマの初回作成 | `Stopped` | スキーマ作成と同じトランザクションで初期値を確定。後続の起動処理が失敗しても次回に保持 |
| 保存済み `Stopped`、意図なし、未完ターンなし | `Stopped` | 保存状態を保持。最後の確定履歴や既存の会計復旧対象があっても同様 |
| 保存済み `Paused` | `Paused` | 既存版で記録された一時停止も保持。過去に停止していたかは推定しない |
| `Running`、`Pausing`、`Stopping`、`Dormant`、`Error`、または意図あり・未完ターンあり | `Paused` | 旧意図を消し、観察起点を無効化。矛盾した `Stopped` も安全側に戻す |

`Stopped` は評価や観察開始の承認を意味しない。停止中に起きた評価の中断や未確定会計は、観察ターンの中断と区別して既存経路で復旧する。製品の正常終了は保存できたチェックポイントに従う。終了時のタイムアウトや保存失敗がある場合は、終了した事実から正常停止を推定しない。

## 実装範囲と順序

1. **新規保存先の初期値。** 製品起動の入口から初期化方針を型で明示する。新規スキーマであることを、既存の排他ロックの下で `initialize_schema` が空のスキーマを確認した時点で確定する。同じ初期化トランザクションの末尾で製品用チェックポイントを `Stopped,0` にし、1行更新を確認する。過去のSQL原文、スキーマ版、既存DBの行の意味、保存先を維持する。新規扱いの根拠を、ファイルの作成時刻や `opened_once` に置かない。
2. **排他的な起動復旧。** 既存の `BEGIN IMMEDIATE` において、未完行を `interrupted` にした更新件数と、更新前のチェックポイントで上表を判定する。未完ターンの終端・ライフサイクル保存・メタデータ完了の原子性、単一行の検証、エラー時の起動拒否を保つ。状態分岐で後続復旧を省略しない。DBの文字列とドメイン値の変換はNativeに閉じる。
3. **ライブ状態。** [アプリのsetup](../../crates/mederium-desktop/src/application.rs#L1172) は回復済みのストアからDriverを作る。製品Driverは保留管理適用後に保存された安全な状態を読み、`WorldRun::scheduler(interval)` または `WorldRun::recovered_scheduler(interval)` を選ぶ。既存のconstructorを使い、未知・稼働中・実行意図ありの値が届いたら構築を拒否する。セッション・admission・flightは起動時に無効のまま、元のIPCを通してライブ状態を返す。React・IPCの型・停止中操作・起動時通知の方針は維持する。
4. **同じ基盤の別入口。** [実験worker](../../crates/mederium-desktop/src/experiment/mod.rs#L485) もG2とDriverを共有し、[チェックポイントの既存回帰](../../crates/mederium-desktop/src/experiment/integration_contracts.rs#L371) は `Paused` を期待する。製品保存先を開く経路に適用し、実験workerの初期化・再開・復元、および評価専用のFresh試行は従来の起動方針を明示的に選べるようにする。通常版の製品ストアは、診断ビルドから使う場合も独立した保存先で同じ状態規則を適用する想定。完全エクスポートの閲覧復元（R10/AC23）は固有の契約を維持する。
5. **回復と情報境界。** 既存の未送信証明、保存済み通信事実・結果・usage・口座別精算、確定済みの履歴・記憶、保留テーマ、接続障害、記憶復旧、お手入れの順序を保つ。既存契約が許す保存済み事実の精算だけを冪等に完了し、Unknown と保留を保持する。新規送信・同じ実行IDの再送・記憶更新の再実行・過去の停止通知の再生は0件。秘密・本文の追加投影や新規依存は不要。[世界トークンの復旧契約](ENERGY_WORLD_TOKENS.md)・[記憶特性の承認と中断](memory-capacity/TRAIT_EVALUATION.md#記憶特性評価の承認と中断後の表示)。

## 受け入れ条件と証拠

製品用のファイルDBを毎回一意な一時ディレクトリで作り、実際のストア・Driver構築順序と登録済みの `snapshot` IPCを通す。各条件で最初の応答を終了操作の前に採取し、`lifecycle` と `runIntent`、追加された送信意図・claim・HTTP件数を記録する。DBの行は事前条件と復旧結果の照合に使う。既存の [Tauri IPCテスト](../../crates/mederium-desktop/src/application/resource_registry_tests.rs#L109) と [G2起動復旧テスト](../../crates/mederium-desktop/tests/generation2_recovery.rs#L139) を土台とする。

| Issueの条件 | 入力と操作 | 合格証拠 |
| --- | --- | --- |
| 1. 空DBの初回起動と保存済みの正常停止から再起動 | (a) 空の隔離保存先で初回起動直後にsnapshot。(b) 既存スキーマの隔離DBで、テスト用観察から正規の `simulation_control: Stop` で停止を確定し、保存済み `Stopped,false` を確認してから閉じ、再度開く | 両方の稼働中の初回snapshotが `Stopped,false`。設定・確定履歴は再起動前後で一致。カウンター進行、観察開始・補完・送信は0。旧基点の(a)(b)では `Paused` が返るためRedとして確認する |
| 2. 手動停止を挟まず記憶特性評価へ進める | 初回起動のsnapshotを起点に、合成SOUL・住人・承認済み接続とモデル・信頼済み時計・予算を用意。通常の住人カードで送信先、SOUL送信、利用量と料金の説明を確認して明示実行。既存のFakeまたはループバック固定応答に接続 | `Start/Pause/Stop` 呼び出し0。開くだけでは送信0、実行時だけ `MemoryTraits` 1件。短期・長期の確定値と既存精算を確認。別ケースでゲート未達・古い評価版・会計保留は既存の拒否または明示復旧契約に従い、勝手に送信されない |
| 3. 観察中断から復旧 | (a) `Running,true` と未完ターンを残してプロセスを中断、または既存の中断fixtureを使う。(b) 明示停止の確定前に中断した `Stopping` や既存の `Paused` も確認する | 稼働中の初回snapshotはすべて `Paused,false`。未完ターンだけ `interrupted/restart`、先に確定した公開履歴・記憶は一致。既知usageの精算とUnknown・保留を取引別に照合。再度起動しても新たなclaim・送信・二重精算・自動再開なし |

補助回帰は、稼働意図付き `Dormant`・未完ターン付き `Stopped`・既存 `Paused,0,0`・初期化直後の中断、スキーマ原文照合、実験worker復元、起動時通知なしを対象とする。正常終了の回帰では実際のウィンドウ終了経路も通し、停止確定後にクローズ処理が保存状態を上書きしないことを確認する。終了タイムアウトや保存失敗のfixtureでは、保存済みの根拠と未完ターンに従って復旧することを確認する。新しい `Stopped` を期待する既存テストは初回・保存済み停止のケースに限定して更新し、実際に `Paused` を試すfixtureには明示Pauseまたは中断を置く。

通常UIの証拠には [準備・評価の導線テスト](../../ui/tests/e2e/preparation-journey.mjs) を利用する。合成snapshotだけでNative起動を合格と判定しない。IPCのRed・GreenはWindowsの `app-shell` で先に実行し、G2・Driver・実験復元の対象回帰を追加する。製品ウィンドウで確認する場合も、隔離保存先とテスト専用接続先を使い、初回snapshotをウィンドウ終了前に取得する。[静的な起動設定検査](../../scripts/test_tauri_startup.py) はこの条件の証拠に含めない。

## 依存・未確認・判断

- #211の登録時評価が初回・正常再起動直後に既存の停止境界を使えるよう、#212を先に統合または検証する。#212の合格に#211の実装は不要。両Issueの結合確認で、登録・承認・各評価・精算の独立性と重複送信なしを追う。
- 主な要件は R02 / AC02・AC27・AC82。安全回帰は R06、R09、R29/R33、NFR01 / AC28・AC80・AC98・AC99。新しい要件ID、依存パッケージ、認証・有料API許可の追加は不要。
- 起動を一律 `Paused` と読める [現行の遷移表](../simulation/STATE_TRANSITIONS.md#詳細遷移表レビュー用提案)、[時計・予算設計](ENERGY_WORLD_TOKENS.md)、[停止通知設計](OBSERVATION_STOP_NOTIFICATION.md) との差は [未決事項](../product/OPEN_ISSUES.md#issue-212-起動時の停止と一時停止) に記録した。実装時に該当箇所だけを更新する。
- 既存版がすでに `Paused` で保存したDBを遡及的に `Stopped` にするには別の判定基準と利用者判断が必要。既存の明示Pauseと見分けられないため、現状保持を推奨する。Issue記載範囲に着手前の追加判断はない。
- 今回はソースと設計の照合まで。Rustのテスト、Nativeウィンドウ、偽応答の通し試験、実API、利用者DBは未検証。
