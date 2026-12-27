# #269 比較計画 v1 の実装とローカル検証

2026-12-27 JST。Windows x64。実装ブランチ `codex/issue-269-plan-import`。基点 `48515686c0236761f8813dc7e93bcdae99258df8`（tree `0eed5165d11131ffc77a39697cfb9912033a47b7`、#268 統合済み）。独立設計は `4b93229d53e02a5a77a2776e9e171e34cd7e60c9` の `COMPARISON_PLAN_IMPORT_DESIGN.md`。製品コード・試験の固定先端は `20fac2bfeadf5a2c29f210a0982c64138d0d2921`（tree `07f67bf274f211a8f38c1f48aaddc59d61e10c0f`）。作業ディレクトリ `C:/Users/mikoto/.codex/worktrees/issue-269-plan-import/mederium`。実差分は `git diff 48515686...HEAD`。 [Issue #269](https://github.com/mikoto2000/Mederium/issues/269)

## 実装

- 通常版の比較画面に、所有ウィンドウ付きの JSON ファイル選択を追加。版・スキーマ・定義の生バイトの SHA-256 を Native で検査し、手入力と同じプレビューを使う。共有する上限は本文 1 MiB、実効計画 8 MiB。参照だけを持つ JSON ファイルは初版の設計案どおり 64 KiB。
- 登録済みモデルの ID を使い、公開モデル設定・費用・上限の期待値を同じ Native スナップショットから照合する。数値差は計画値と実効値を表示する。取り込んだ比較は運用上の終了予定と製品期限を表示する。終了予定は確認用。
- 比較は既存の明示承認と開始時の再照合を経る。エラーで下書きが部分更新されることを防ぎ、取消・再確認・手入力への切替で承認を破棄する。開始・停止・再開、通常観察、保存形式は既存の経路を使用する。
- 関連要件は #269 受入1〜4、NFR01、R42 / AC123 / IMP-059、R29 / AC77〜82、R30 / AC83〜87、#221・#254。新規依存、ライセンス変更、DB 移行は発生していない。 [利用手順と v1 の項目](../../experiment-evaluation/LOCAL_EVALUATION.md#比較計画をファイルから読み込む)

## 合成検証

| #269 の受入 | 確認内容 |
| --- | --- |
| 1. 同じ実効定義・順序・有限上限 | 変更前の通常版 Tauri Mock IPC で取込コマンド未登録の Red を確認。変更後は同じコマンド登録で手入力・取込・再確認の定義、確認値、順序、上限を照合。2反復 A1 → B1 → A2 → B2、8 MiB ちょうどと1バイト超過を検査。37,142 バイトの SOUL は元ファイル、前後のプレビュー、A/B の Fake 入力、試行 DB、v4 公開計画で一致。SHA-256 は `c3d00aee9d420b4042f54845127859fb89088a76473ced712ebbec263e6f1ed5`。 |
| 2. 参照・期待値の拒否理由 | 計画・定義の未知版、重複キー、不正 UTF-8、親参照・絶対・UNC・ドライブ相対・別ストリーム・Windows 名の別解釈、欠落、差し替え、照合不一致、未登録モデルを検査。期待値違いは照合項目と安全な計画・実効数値を表示し、開始確認値を返さない。計画ファイル 64 KiB と本文 1 MiB の前後を検査。Windows で葉と中間ディレクトリの symlink、ハードリンク、読取ハンドルを保持した状態での上書き・リネームの拒否を確認。 |
| 3. 生成・自動開始なし、既存回帰 | Native Mock ではプレビュー・取消・再確認の前後に試行追加0件、Fake ワイヤー追加0件、キーストア読取0件、通常版スナップショット一致。取込後に入力フォルダーを移動し、再確認してから明示開始して A/B を完了。Chrome 8件で取込・取消・不一致・手入力への切替・画面破棄・再読込の無送信と既存 Fresh・再開を確認。独立 reader と体験集計36件に成功し、Native Fake が作成した比較・単一 v4 も CLI で検証。 |
| 4. 資格情報なし | 合成キーストアの識別値、資格情報名の追加項目、URL 認証欄とクエリ、不一致の文字列期待値を使用。通常 IPC の拒否・不一致通知に元の値や参照パスが現れないことと、合成入力、隔離 SQLite、結果、ログにキーストアの識別値がないことを確認。 |

UI 単体69件、Chrome 8件、独立 reader と体験集計36件、UI 型検査・本番ビルド・整形、Windows 通常版のコンパイル、製品の IPC/CSP 境界、Tauri 起動設定4件、文書検査が成功。ブラウザ回帰は作業中の別サーバーと衝突しないよう、この worktree のローカル検証設定でポート4189を使用した。広い Native スイートは対象を比較・単一・再開に絞るため途中で終了し、全スイートの結果には含めない。

Native の対象回帰は79件成功、1件失敗、5件 ignored。失敗した既存の `comparison_resume_rechecks_durable_child_completion_before_creating_handoff` は、4秒期限のケースで `handoffUnconfirmed` を期待したところ `publish` になった。候補先端と、固定基点まで Rust 差分のない #268 の独立再レビュービルド（`836c058`）の両方で単独再実行し、それぞれ成功。再開処理の差分は加えていない。このケースの一括実行での安定性は引き続き #271 統合後に再確認する。ignored の WebView2 1件は別途実行して成功。

### 再現と証跡

合成の一時領域と注入 `RawWire` を使い、Rust 1.99.1 と既存のオフライン依存で実行する。

~~~powershell
npm run build
$env:RUST_MIN_STACK = '33554432'
cargo +1.99.1 test --offline --locked -p mederium-desktop --lib --features desktop-shell,custom-protocol,tauri/test -- --test-threads=1 local_evaluation application::tests::comparison application::tests::selected_evaluation
Remove-Item Env:RUST_MIN_STACK
cargo +1.99.1 test --offline --locked -p mederium-desktop --lib --features desktop-shell,custom-protocol,tauri/test comparison_import_maximum_round_trip_over_webview2 -- --ignored --nocapture
python -B -m unittest scripts.tests.test_comparison_evaluation_result scripts.tests.test_selected_evaluation_result scripts.tests.test_experience_evaluation
~~~

WebView2 テストは非表示の通常コマンド登録を持つウィンドウと、選択済み合成パスを返すテスト用の選択器を使う。テスト用スタック指定を外した実 WebView2 で、8,388,608 バイトのプレビュー応答と、その実効定義を送る再確認 IPC、取消、実行0件を確認した。ネイティブのファイル選択ダイアログそのものを操作する試験は別途必要。

ローカル証跡は worktree の `.workflow-state/issue269/`。主要ログは `native-focused.log`、`resume-focused-candidate.log`、`resume-focused-base.log`、`webview2-exact.log`、`ui-e2e.log`、`ui-unit.log`、`reader.log`、`windows-build.log`。合成成果物は `native/` の試行フォルダーに保存した。再現時に成果物を保存する場合は、合成専用の絶対ディレクトリを `MEDERIUM_ISSUE_269_SYNTHETIC_EVIDENCE` に指定する。

## 安全性と残作業

自己レビューでは、Windows の固定ドライブと祖先を確認してディレクトリを固定し、同じファイルハンドルから読み取り専用で有界取得することを確認。再解析点・ハードリンク・読み取り中の差し替えを拒否する。UI は入力パスを IPC に渡さず、照合前のファイル名、期待文字列、本文をエラーに含めない。結果を持たない手続きで接続許可、設定、予算、キーストア、通常観察を変更するコマンドを呼ばない。

独立レビュー、push、PR、通常 CI、main 統合と回帰、worktree の削除は保留。#271 が統合された後は、Windows の既定スタックの通常版で、予約直後の強制中断からの保存・再開、Unknown 保持、口座別精算、A 完了から B への移行を再確認してから #269 の統合可否を判断する。#271 の再開・スタック修正には着手していない。実データ、実 LLM、#243 実比較、#258 のワールドセット、Windows 以外は今回の検証対象外。 [Issue #271](https://github.com/mikoto2000/Mederium/issues/271)
