# #315 事前承認と1操作送信

2027-01-01。基点は PR #336 を統合した `d7e14a82c3f5f333e8c35be666ceeecd0549307d`。Issue #315 の「承認済み範囲では毎回の確認を省略し、送信の操作だけで依頼する」を、設定画面で示す事前承認1件と1操作送信として実装した。[#315](https://github.com/mikoto2000/Mederium/issues/315) · [設計](../../design/OBSERVATION_COMPANION.md)

## 実装

- Native に `companion_approvals`（`resources_0078.sql`）を追加。承認 ID、プロフィール版、登録モデル版、モデル ID、接続 ID、接続版、承認時刻を1件だけ保存する。承認対象は、観察仲間のチャット・日誌が登録済みの接続・モデルへ、送信のたびに対象の世界・場を決めて公開観察ログ等を送り、料金が発生し得ることへの包括的な事前承認。
- `observation_companion` の `approval`（読取り）、`approveCompanion`（現在のプロフィール版・登録モデルを確認して記録）、`revokeApproval`（取消）、`send`（1操作送信）を追加。
- `send` は事前承認が現在のプロフィール版・モデル版・接続版に一致しない場合 `ApprovalRequired` を返し、送信しない。一致する場合は Native が review を作成して同じ操作で実行する。明示承認（review 後の approve）はこれまでどおり認める。モデルの退役で承認を削除する。
- 設定の「観察仲間」セクションに、送信するデータ（SOUL・MEMORY・公開観察ログ・確定日誌・質問本文・同じ対象の直近チャット・一致した確定日誌）、接続名と送信先 URL、モデル ID、世界ごとの観察仲間専用予算を使うこと、版変更で失効することを示し、事前承認の状態表示・承認・取り消しを追加。取得失敗・未承認・失効を区別し、接続・モデルの登録内容が変わったときと、プロフィール保存で使用モデルだけを変えたときは承認状態を再取得する。再取得の応答待ちは読み込み中を表示し、前回の「事前承認済み」を新しい送信先と並べて表示しない。取消の説明で、実行中の処理は取り消されず観察仲間画面の「観察仲間の処理を中止」で止めることを区別した。
- 観察仲間画面は `approval` を読み、有効なら確認画面を出さずに `send` を呼ぶ（1操作送信）。無効・失効・取り消しのときは従来どおり `review` の確認画面を出して明示承認（approve）を求める。

## この候補で新たに確認したこと

- Native `observation_companion` の新規1件: 承認記録の保存、プロフィール変更による失効、再承認、明示取り消し（`revoke_companion_approval` 後に承認なし・非有効）、再承認、モデル退役による承認削除（退役確認用に別IDの登録モデルを追加し、`delete_profile` 後に `companion_approvals` が0件になることを確認）。
- Native `resource_driver::companion` の新規1件: 事前承認がない状態で `send` が `ApprovalRequired` になり、実行が作られないこと。
- Native `resource_ledger::reservation_migration_tests` の新規1件: `0077 → 0078` で既存データ（プロフィール・履歴・日誌・MEMORY・確認済みターン・公開ビュー・期間・実行・調整）を保全し、承認が0件で始まること。
- Native `v75_migration_rolls_back_then_retries_without_changing_existing_facts`: `0078` のテーブル・トリガー・記録も除いて旧版 `0075` を再現するよう更新した。
- Fake IPC の新規1件: 事前承認済みの1操作送信で確認画面を表示せず、`send` 1件・内部 `review` 1件・`approve` 1件・`cancel` 0件になること。
- Fake IPC の新規1件: 設定画面の説明文に「同じ対象の直近チャット」「観察仲間専用の予算」「接続先 URL」が含まれること、取得失敗（「状態を読み込めませんでした」で「事前承認はありません」と表示しない）・再読み込み・未承認・事前承認ボタンによる承認（「事前承認済みです」）・取り消し（「事前承認はありません」と実行中の処理の中止の区別）、登録内容を変えたときの再取得中の読み込み表示と取得失敗時の取消ボタンを確認する。
- Fake IPC の新規1件: 登録一覧を変えずに保存モデルだけを変更した場合、保存後に再取得中の「事前承認を読み込んでいます…」と、旧「事前承認済み」を表示しないこと、再取得後に失効表示になることを確認する。

## 既存の回帰試験

- Native `observation_companion` の既存10件、`resource_driver::companion` の既存1件、`resource_ledger` の既存移行試験。
- UI 単体78件、TypeScript `--noEmit`、Prettier、`cargo fmt --check`、製品構造、文書、台帳契約12件。
- Fake IPC（ローカル Edge）全172件（既存170件と新規2件）が通過。設定画面・観察仲間ツリー・設定目次の関連 E2E 28件も通過。
- 実行は固定候補 `868e0193d1698ea4ee7e68b39f1f876b12e01c6b` のクリーンな作業ツリーで、`cargo +1.99.1 test -p mederium-desktop --lib --features app-shell,custom-protocol,tauri/test --locked -- observation_companion resource_driver::companion resource_ledger::reservation_migration_tests resource_ledger::period_adjustment`（23件通過。追加2件 `resource_driver::companion::tests::one_action_send_requires_an_active_standing_approval` と `observation_companion::tests::standing_approval_is_recorded_revoked_and_invalidated_by_revision_changes` を `native.log` に明記）、`npm test`（78件通過）、`npx tsc --noEmit`、`npx playwright test`（`MEDERIUM_PLAYWRIGHT_CHANNEL=msedge`、172件通過）の各コマンドで行った。
- 実行ログは作業ワークスペースの `issue-315-preapproval-evidence/`（`HEAD.txt`, `native.log`, `ui-unit.log`, `tsc.log`, `playwright.json`, `playwright-targeted.json`）に保全した。`HEAD.txt` は `868e0193d1698ea4ee7e68b39f1f876b12e01c6b`、作業ツリーはクリーンで実行した。`playwright.json` は172件、`playwright-targeted.json` は28件で、いずれも失敗0件。

## 未確認・残件

- 実 WebView2 と実ユーザーDBでの動作、実 LLM と実接続への送信、実機での事前承認操作は未確認。
- 事前承認に基づき毎回の確認を省く経路の承認・情報境界・送信・予算・停止の保護は評価していない（合成検証では事前承認済み1操作送信の呼出し回数と確認画面なしを確認した範囲）。
- 事前承認の対象範囲を利用者が細かく選ぶ設定は置いていない（1件の包括承認のみ）。範囲の細分化や利用者 ID の監査記録は未実装。
- PR 作成・独立レビュー・統合・統合後回帰は未完了。
- Fake IPC 最終記録の件数と固定 SHA の対応は、記録ファイルとコミットの対応で別に確認する。
