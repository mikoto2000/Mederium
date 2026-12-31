# #327 予算期間の利用量調整の検証

基点は #315 統合済みの公開 main `686cc110ef7342312401574521938ec5b0c10943`。検証対象コードは `f29bb0b6431b8a19954d04ab26e52244a85b65f3`。ブランチは `codex/issue-327-period-usage-adjustments`。専用 worktree は `C:/Users/mikoto/.codex/worktrees/c144/mederium/.worktrees/issue-327`。要件 R50、AC158〜164、IMP-105。関連は R33・R36・R41・R46・R47・R49。[#327](https://github.com/mikoto2000/Mederium/issues/327) · [設計合意](https://github.com/mikoto2000/Mederium/issues/327#issuecomment-8246299383) · [会計仕様](../../simulation/BUDGET_ACCOUNTING.md#period-usage-adjustments)

## 受け入れ条件別の結果

| 条件 | 合成検証の結果 |
|---|---|
| AC158 対象・正負・執行 | 通常観察に精算済み 1,000、−200 で参考値 800、＋200 で 1,200。世界の送信判定残量 0、累積グラフ終点 1,000。Native の予約入口が上限到達を拒否し、同一 ID も拒否した。開始時と比較して追加の dispatch は 0 件。異なる世界と期間 ID の組は拒否し、同じ期間 ID を使った観察仲間の合成口座も独立した値を返した。 |
| AC159 確認と整数 | 320px の利用量画面を操作し、対象、前後の参考値、請求への説明、Escape で保存 0 件、確認内容の更新後の再確認、正負、取消を確認した。整数の上限、零、負結果、小数・指数、桁あふれを Native とドメインで検証した。 |
| AC160 記録と任意性 | 照合不能な差額は「要確認」で保存し、精算済みの参考値と既存の CSV は同じ。上限なしの Native IPC で履歴照会と任意の保存ができた。Unknown と既知未精算は個別の件数・状態を保持した。 |
| AC161 再実行と遅延 | 旧期間の 900 に +60 を記録後、新期間を開いた。対象の 40 を遅延精算すると旧期間の計上 940 と参考値 960、新期間の計上 0 を確認。対象全件の報告実績が揃った時点で旧期間の参考値は 990 に戻り、履歴は確定時の 960 を保持した。同時の同一 ID、異なる入力の拒否、古い確認の拒否、原子的な失敗、再開時の再試行、取消と先行履歴を確認した。 |
| AC162 復旧と利用量 | 105 件の新しい Unknown があっても、利用量の6ページ目から旧実行と既知未精算へ到達できた。ブラウザーから復旧、利用量の世界選択、個別確認、既知利用の精算を操作した。復旧への直接案内が指定した実行だけを開くこと、既存のモデル応答確認の再読込で再送しないことを回帰した。 |
| AC163 既存契約 | #242 の累積グラフと要求受付 UTC による既存利用量検索・CSV を回帰した。観察仲間の保留 50 と利用可能量 0 は調整中も維持され、実際の精算後だけ予約が解放された。応答確認の独立会計、既知未精算、Unknown、観察中断・再送拒否を Native または Fake で回帰した。履歴 CSV の確定 UTC、値と数式開始文字の処理を確認した。 |
| AC164 移行 | 新規 DB と合成 v75 からの v76 移行を検証した。追加インデックスで意図的に移行を失敗させ、v75 と元の利用事実を保全した後に再試行した。v72〜v74 からの既存の移行試験も実行した。 |

## 実行結果

Windows x64、Rust/Cargo 1.99.1、Node.js 24.22.1、Edge の合成環境。Rust はオフラインで実行。

| 実行 | 結果 |
|---|---|
| `cargo test --offline -p mederium-domain --test period_usage_reference` | 2 件成功。未実装で失敗することを先に確認した。 |
| `cargo test --offline -p mederium-desktop --lib period_adjustment` | 6 件成功、試験本体 1.37 秒。 |
| `cargo test --offline --locked -p mederium-desktop --test resource_execution_storage --test resource_player` | 43 + 5 件成功。試験本体 20.28 秒 + 1.26 秒。 |
| Native の `world_set_upgrade`、`observation_retry_boundary` | 2 + 3 件成功。試験本体 0.59 秒 + 1.62 秒。 |
| `cargo test --offline --locked -p mederium-desktop --features desktop-shell,custom-protocol,tauri/test --lib actual_registry_uses_resource_context_and_closes_retired_and_remote_commands` | 通常版の Tauri コマンド登録を使う合成テスト 1 件成功。ローカルの実 IPC 入力とリモート拒否を確認。 |
| `npm test` | 78 件成功。 |
| Edge + Playwright の期間調整、累積グラフ、利用量・復旧、箱庭追加、観察仲間 | 58 件成功、約 1.2 分。ループバック Vite と Fake IPC を使用。 |
| `npm run build`、`npm run format:check`、`cargo fmt --all -- --check`、`git diff --check` | 成功。 |

Markdown 検査は443ファイル、改善台帳の契約テストは12件成功。

## 安全性レビューと残作業

- Native は世界・口座・期間の所属と対象実行の台帳を読み取る。履歴の書き込みは `period_usage_adjustments` の追記のみ。DB トリガーで更新・削除および別の所属・先行記録への参照を拒否する。確認と確定は、固定した対象群・精算版・直前の履歴を照合する。
- 専用 CSV は Native の既存ファイル選択・保存経路を使い、レンダラーからパスを受け取らない。公開する数値と操作履歴の項目を限定し、入力した理由を CSV エスケープする。プロンプト、認証情報、接続設定はこの機能の読取・出力に含めない。
- 調整の操作から送信・予約・接続解除・観察再開を呼ばない。接続保留の応答確認と実績確認は従来の承認・精算を使う。依存およびライセンスの追加・変更は 0 件。
- 過去期間の入力と退役済み世界の読取を初版の振る舞いとした。対象群の根拠付き実績が揃った場合は読取時に反映終了を判定する。確定時の参考値は履歴で参照できる。観察仲間の既存の個別明細は最新100件のまま。今回のページ付き個別確認は通常観察と世界予算外の接続確認を対象とする。
- 実 WebView2、OS のファイル選択画面、利用者 DB、実 LLM、資格情報を使った検証は未実施。#313・#329 は検証基点の公開 main に含まれておらず、両候補と統合した回帰は未実施。共通の箱庭・復旧・観察仲間の入口は合成検証した。独立レビュー、push、PR、CI、マージ後回帰、worktree の削除は後続。
