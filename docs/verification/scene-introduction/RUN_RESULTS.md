# ワンショット情景イベント

[#278](https://github.com/mikoto2000/Mederium/issues/278) の AOD-R04 / AOD-C15（IMP-029）。実装ブランチは `codex/issue-278-experience`、基点は `6b6c9452203c7f7c651f34415ed8c06ac0ff4d52`。

再開検証のテスト差分は `0661f93`。当初の実装差分に対し、合成 fixture と受入検査を更新した。

## 通常版での使い方

観察画面で情景を届けたい場を開き、封筒の「届けるもの」で「情景」を選ぶ。そこで起きた出来事を書き「届ける」を押す。前後の空白を除いて1〜4,000文字まで入力できる。「情景を預かりました。」が受付の表示。

受付後、その場の次のターンで住人に届く。ターンが正常に終わると、観察の履歴に「情景」として一度表示され、開始時に場にいた住人の経験に入る。会話が静かに終わった場合も記録される。停止中は保存されたまま待ち、再起動後は通常の開始操作で再開する。失敗や中断でターンが終わった場合は、次の試行に持ち越す。観察先や実行状態が変わった場合は、封筒を開き直して届け先を確認する。

情景はその場で起きた一回の出来事。住人は通常の判断で発話するか、行動を続けるかを選ぶ。情景の受付は推論を始めない。封筒で「話題の種」を選んだ場合は、受付直後に表示され、住人には次の会話から届く。

## 受入結果

| Issue 本文の順 | このブランチでの証拠 | 残りの確認 |
|---|---|---|
| AC1 封筒から投入 | 合成 Playwright でキーボードによる開閉、対象場表示、空白と上限超過、受付通知、公開前の履歴非表示を確認。Native でも空白と上限超過を拒否。Tauri の登録済み IPC から受付と同一 ID の再試行を確認。 | Windows 通常アプリの手動操作。 |
| AC2 履歴と経験 | Native で話者なしの最新・過去履歴に各1件。在席者と発話抽選に外れた在席者に各1件。不在者に付与せず、別の場の出来事は対象場に残る。観察仲間の公開根拠ビューでも1件を確認。 | #258 第2段階との往復。 |
| AC3 自律性 | 合成判断で沈黙と発話の正常終了を確認。判断と発話の両入力に情景が入り、次の判断には保存済みの経験が1件入る。利用量は既存の判断2件で14、発話を伴う場合は合計25。WORLD・PLACE の本文と revision を照合。 | 実モデルの会話・反応品質。 |
| AC4 停止・再開・重複 | 停止中の受付、古い操作世代と旧対象場の拒否、受付済み ID の再試行と変更時の競合、進行中に届いた情景、失敗・中断、保存ロールバックを確認。再起動しても元の世界・場の公開待ちを保持。中断後の新しいターンで各1件が確定した。受付応答喪失後に画面切替を挟んだ再試行も1件になる。 | Windows 通常アプリでの再起動と開始操作。 |
| AC5 関連回帰 | UI 70件、レビュー修正後の Playwright 全90件、Native 関連3スイート17件、通常 IPC 2件、定義 ZIP Native 1件。Native で新規ストアと合成 v70 の移行、旧話題キュー、場帰属、連番と外部キー整合を確認。 | マージ後の main 回帰。 |

UI の新規テストは実装前に履歴ラベルと送信メソッドの不足で失敗し、実装後に通過した。旧 SQLite スキーマでは新種別の挿入を CHECK が拒否し、`0071` 適用後に合成データで通過した。

軽量検査は `npm test`、`npm run build`、`npm run format:check`、`cargo fmt --all -- --check`、`python scripts/test_scene_migration.py`、`python scripts/check_docs.py`、`python scripts/check_product.py`、台帳検査器の回帰12件、起動設定とアイコンの静的確認2件。

Native の初回再開では、サンドボックス内で既存の比較評価の保存テストが失敗したため停止した。専用ポートのブラウザーもループバック接続で `EACCES` になった。合成データだけを使う再検証を許可済みの環境で実行した。Playwright の受付通知は通知と閉じたダイアログの両方に含まれていたため、テストの照合先を画面上部の通知に限定した。中断後の Native テストは、旧ターンの固定 ID で精算していた合成ヘルパーを、新ターンが予約した ID を使うよう修正して通過した。製品コードの変更は生じていない。

全体回帰の初回では、定義 ZIP の再移行テストの固定値 `70` と、500ターン合成テストの458ターン目のループバック接続に失敗した。定義 ZIP テストは、登録されている現行スキーマ番号を比較し、公開済み・公開待ちの情景と本人の経験が定義 ZIP から復元されないことも確認するよう修正した。500ターンの最初の直列実行は478ターン目で同じ接続エラーとなった。隔離した `origin/main` の `17a973b` では同じ試験が100.78秒で通過した。

分割したワークスペース回帰は47スイート763件通過、失敗0件、既定の ignored は34件。500ターン合成テストは対照試験後に #278 で再実行し、91.86秒で通過した。分割実行の合計は764件。接続エラーの原因は特定していない。通常 Tauri IPC は2件通過し、登録済みの `apply_change` を通じた情景受付と公開前の本文非投影を確認した。

## AC4 独立レビュー指摘への修正

`f7bb850` では、初回の受付後に応答だけが失われ、封筒を閉じて「住人」から「観察」へ戻った時点で、未確認の操作 ID が失われた。合成 Playwright で同じ本文を再送し、修正前は別 ID で履歴に2件公開されることを再現した。

未確認の操作 ID はアプリ画面全体のメモリに保持し、世界・場・前後の空白を除いた本文が一致する場合に再利用する。Native の受付応答を確認したら ID の保持を終える。同じ本文の明示的な新規送信には新しい ID が割り当てられる。画面切替を挟む再試行では公開が1件、受付確認後の新規送信では累計2件になることを合成 Playwright で確認した。未確認の情景を複数送った場合も、別の場や別の本文にはそれぞれ別の ID を使う。アプリ終了をまたぐ未確認 ID の保持は検証対象外。

修正後は Playwright 全90件、UI 単体70件、Vite ビルド、書式・文書・製品境界検査が通過した。既存の話題、停止、観察の切替、ワールドセット・住人の取込も合成回帰で確認した。変更は React と TypeScript の送信経路に限る。Native の受付、IPC の送信形式、保存スキーマには差分がなく、今回のレビュー修正では Rust を再ビルドしていない。専用ポート `42885` の修正前ログは `playwright-review-red.log` と `playwright-review-publication-red.log`、修正後は `playwright-review-green.log` と `ui-review-unit.log`。

## 連携とレビュー

- 公開イベントは `SceneIntroduced`、可視性は `Place`。話者なしで本文は `{"text":"…"}`。帰属は既存の世界・場・ターン識別子を使う。#275 と #276 はこの公開種別を参照する。
- 定義専用 ZIP v1 から作る世界は情景履歴・経験・公開待ちが空。#258 の観察状態バックアップでは、確定済みの公開履歴と本人経験、および元の場に帰属する公開待ちの捕捉と復元を確認する。公開待ちは復元先の対応する場で次の正常ターンまで待つ。
- `origin/main` の `17a973b` は `0070` まで。基点 `6b6c945` 以降の IMP-101 登録と #281 について読み取り専用の3方向差分を確認した。テスト2ファイルと改善台帳に両側の変更があり、競合マーカーはなかった。#258 第2段階の `a540502` は `0071` と `0072` を使用しており、統合時に番号を調整する。現時点の #258 は公開履歴の捕捉 SQL と、公開済み・公開待ちそれぞれの復元許可リストに `SceneIntroduced` がない。照合には Git の参照を使い、外部ブランチの移行やコードを変更していない。
- 静的な安全境界を確認した。入力は閉じた型と長さ検証を通り、受付時の Native 操作世代と選択中の世界・場を照合する。本文は SQL にバインドし、表示は React のテキストノードを使う。通常画面への本文投影は正常確定した公開履歴に限定した。既存の外部送信条件と実行 ID の再送防止を通る。追加依存なし。実 API・利用者データ・資格情報を使った確認は未実施。

## 再現手順と証跡

```powershell
$env:RUST_MIN_STACK = '16777216'
$env:CARGO_BUILD_JOBS = '4'
$env:CARGO_TARGET_DIR = (Join-Path (Get-Location) 'target')
cargo test -p mederium-desktop --offline --locked --test generation2_turn --test generation2_recovery --test resource_player -- --test-threads=2
$sceneChat = 'resource_driver::tests::registration_contracts::compatible_http::approved_unauthenticated_chat_registers_stamina_and_publishes_speech_without_input_count'
cargo test --workspace --offline --locked --no-fail-fast -- --test-threads=2 --skip $sceneChat
cargo test -p mederium-desktop --offline --locked --lib $sceneChat -- --exact --test-threads=1
cargo test -p mederium-desktop --offline --locked --lib --features app-shell,tauri/test application::tests::actual_registry -- --test-threads=2
node node_modules/@playwright/test/cli.js test --config=.workflow-state/issue-278/playwright.config.mjs observation-paging.spec.mjs
```

Playwright 1.66.1 は既存の Chrome を起動し、作業用設定で Vite を `127.0.0.1:42879` に束縛した。通常設定のポート `4175` は使用していない。専用 worktree の `.workflow-state/issue-278/` に設定と、`playwright-final.log`、`playwright-workspace.log`、`native-targeted-final.log`、`native-workspace.log`、`native-workspace-final.log`、`native-chat-serial.log`、`native-chat-main.log`、`native-chat-control-rerun.log`、`native-ipc.log`、`native-world-set.log`、`main-dry-merge.log`、`ui-unit.log` を保管する。

Windows 通常版の手動確認は、専用 worktree の保存先と合成データで封筒、停止・再起動、対象場の再選択、明示再開を操作し、正常・異常ターンで履歴件数と在席経験を照合する。本検証で実ユーザー DB、実アプリ、実 LLM を使用した回数は0件。

## Issue #317

2026-12-31 の GitHub `main` は `79128103da81c6cb0ce20eff0f0a9447d1a7578d`。専用ブランチ `codex/issue-317-hide-scene-destination` の実装・テストは `bf598c49fa657f3e9d6e5df41607d81825b383fa`。関連要件は AOD-R04／AOD-C15、改善項目は [IMP-011](../../product/IMPROVEMENT_BACKLOG.md#imp-011) と [IMP-029](../../product/IMPROVEMENT_BACKLOG.md#imp-029)。 [#317](https://github.com/mikoto2000/Mederium/issues/317)

| 受け入れ条件 | 合成ブラウザーでの確認 |
|---|---|
| 届け先の表示行を撤去 | 320px と 1182px で同じ封筒から話題の種・情景を選択。各案内、本文、文字数、操作ボタンを確認。修正前は両幅で情景の「届け先 庭の世界 ／ 庭」を検出して失敗。 |
| 選択中の対象への受付と誤投入防止 | 操作世代が変わると警告が出て送信できず、「閉じる」と Escape で書き込み0件。世界・場の変更後に開き直し、新しい世界・場 ID と操作世代を送信。場だけを変えた場合も別の操作 ID を使用。コンパクト表示から通常表示へ戻って受付応答を失った情景を再試行し、操作 ID・本文・投入先が初回と一致。 |
| レイアウト・フォーカス・入力・公開 | 横スクロールと空の段落がなく、入力欄とボタンはビューポート内。初期フォーカス、Tab 順、封筒への復帰を確認。空白だけと4,001文字は送信不可で、前後の空白を除く4,000文字は受付可能。情景は受付直後の履歴に出ず、対象場の公開後に1件。話題の種は合成受付直後に1件表示され、次の会話から届く旨を通知。 |

初回の構造テストは基準・候補ともに35件通過、1件失敗。いずれも未参照の `ComparisonDefinitionBody.tsx` と `evaluationDefinitionSize.ts` を検出した。修正取り込み後の結果は下記に記録した。 [#320](https://github.com/mikoto2000/Mederium/issues/320)

Chrome Playwright 全115件、`npm test` 76件、台帳検査器の回帰12件が通過した。通常版の型検査・ビルド、Prettier、`check_product.py`、`check_docs.py`、差分の空白検査も通過。Playwright は Vite を専用の `127.0.0.1:43173` で起動した。作業用設定と全件のログは専用 worktree の `.workflow-state/playwright-issue-317.config.mjs` と `.workflow-state/issue-317-playwright.log`。

`npm run test:resources-ui` は20条件が通過し、1182 × 1000px の `reasoning` で仮想時計の実行が結果を返さず終了した。未完の `reasoning` と `recovery` を同じ合成 fixture・寸法で実時間の Chrome Playwright に切り替え、4条件が通過した。外部リクエスト試行は0件。ログは `.workflow-state/issue-317-layout.log` と `.workflow-state/issue-317-layout-fallback.log`。

差分の安全性を確認した。封筒を開いた時点の世界・場 ID と操作コンテキストを保持し、対象変更の警告と送信抑止、既存のアプリケーションサービスと Native の受付・検証を通る。製品コードの差分は表示用の段落と名前フィールドに限定。追加依存・ライセンス変更は0件。実 DB、実 LLM、資格情報、Tauri 実機を使った検証は未実施。独立レビュー、CI、統合後の回帰は後続工程。

### #320 取り込み後の再検証

GitHub の `main` を `d0861fc03d3fb5cac17b30c8b50fac53bb554f46` と照合した。レビュー済み候補 `740a6cb16d6826d85ad9cfcba47a48d6de2c7ef7` の専用 worktree を同じパスに復元し、#320 の PR #321 を含む `main` をローカルで取り込んだ。実行対象は `6def8b580c444c813452b7e541c32461e0937c02`。#317 の製品コード、合成テスト、fixture はレビュー済み候補と同一。 [PR #321](https://github.com/mikoto2000/Mederium/pull/321)

構造テストは36件すべて通過。関連の Chrome Playwright 17件、UI 単体76件、台帳検査器12件、型検査・通常版ビルド、Prettier、製品・文書・差分検査が通過した。通常・コンパクト往復の対象固定、警告・送信抑止、閉じる・Escape、同じ投入先への再試行、入力境界、情景と話題の記録を再確認した。再検証の証跡は `.workflow-state/issue-317-post-320-playwright.log` と `.workflow-state/issue-317-post-320-unit.log`。この工程は関連17件を再実行した。ブラウザー全115件は初回候補の結果。

実 DB・実 LLM・資格情報は使用せず、Tauri 実機は未検証。取り込み後候補の独立再レビューと #317 の push・PR・CI・統合は後続工程。

### #307・#309 取り込み後の再検証

公開候補 `701c37dc567cd7692808130a313e62f7b2a7d956` に、#307・#309 が統合された公開 `main` `9f0e7f67efd951546f6868d1e6e65a1769420c9d` を通常マージで取り込んだ。検証対象は `bf6e63c121ab98202d39d4acce8e3983a4e034e6`。マージ後の基準との差分は #317 の表示・テスト・記録に限定され、Native の権限・コマンド登録、IPC アダプター、共通 CSS は公開 `main` と一致する。 [PR #322](https://github.com/mikoto2000/Mederium/pull/322) · [PR #323](https://github.com/mikoto2000/Mederium/pull/323)

- Chrome Playwright の関連32件が通過。#317 の17件は、表示撤去と両種別の操作、対象固定・切替・取消、同一 ID 再試行、入力境界、受付と履歴を確認。#307 の9件は、追加ボタン、明示した同名世界への場追加、初回登録、操作条件・入力検証・再読み込みを確認。#309 の6件は、目次とフォーカス、観察画面から個別セクションへ移動する導線を確認。
- 構造36件、UI 単体76件、台帳検査器12件、型・通常版ビルド、Prettier、製品境界・文書・差分検査が通過。ログは `.workflow-state/issue-317-post-307-309-playwright.log` と `.workflow-state/issue-317-post-307-309-unit.log`。

実 DB・実 LLM・資格情報は使用せず、Native 再ビルドと Tauri 実機は未実施。更新候補の独立再レビュー後に公開ブランチを更新する。
