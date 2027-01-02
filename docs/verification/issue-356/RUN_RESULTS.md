# #356 住人単体の削除

[利用者合意](https://github.com/mikoto2000/Mederium/issues/356#issuecomment-8294029517) · [削除契約](../../design/RESIDENT_DELETION.md) · [受け入れ条件 356-1〜5](../../quality/ACCEPTANCE_CRITERIA.md#issue-356) · [IMP-114](../../product/IMPROVEMENT_BACKLOG.md#imp-114)

## 独立レビュー指摘への対応と #353 統合

初回候補 `42b7bbc` の独立レビューは、DEV の Memory Inspector に削除済みIDが残ることと、削除確定前に旧元気口座の訂正制限を表示しないことを必須修正とした。候補ブランチは `codex/issue-356-resident-deletion`、専用作業ツリーは `F:/project/mederium/.worktrees/issue-356`。#353 の PR #366 が入った `118607d05c45f88746cd984c69620447f65b65eb` をローカルマージ `070ab26` で取り込んだ。`git diff --exit-code 118607d -- crates/mederium-desktop/schema/resources_0080.sql` は終了0。#353 の v80 は同一のまま、#356 の移行を v81 に登録した。レビュー修正と合同回帰のコードは `303a00e`。

- DEV では削除済みIDを一覧の上限より先に除外し、直接の住人詳細・整理ステップ照会も対象外にした。残存住人は世界未所属でも閲覧できる。隔離 SQLite で一覧の1000件境界、詳細、ステップ、残存住人の SOUL を照合する。
- 削除の確認画面に、旧元気口座の再精算が必要な利用実績の訂正ができなくなることと、世界口座だけで精算する場合の既存条件を表示する。確定済みの実績・精算は保存し、合成 SQLite で対象住人の旧元気口座への訂正を拒否し、同じ住人の世界口座だけの訂正を確定できた。
- 合流後の Native fixture は未整理経験付きの住人を受け入れ、本人を単体削除し、同じ受入の再試行と明示コピーを照合する。同じ世界の最後の場、続いて世界を削除して、残る同名住人の ID・本文・未整理経験と、削除済みの受入票を確認する。

| 検証・コマンド | 対照 | 統合候補 |
| --- | --- | --- |
| DEV の Red、`cargo test --offline --locked -j 2 -p mederium-desktop --features memory-inspector --lib deleted_resident_is_excluded_before_the_list_limit_and_from_details -- --test-threads=1` | 修正前1件失敗、終了101。一覧の末尾が生存IDの代わりに削除済みIDになった。 | 下記 Native 回帰に含む。 |
| 表示の Red、`resident-deletion.spec.mjs --grep 'cancels or explicitly' --workers=1` | 修正前1件失敗、終了1。訂正制限の表示を取得できなかった。 | 下記 Playwright 回帰に含む。 |
| Playwright、`garden-deletion.spec.mjs garden-management.spec.mjs resident-membership.spec.mjs settings-file-transfer.spec.mjs --workers=1 --reporter=list` | #353 統合済み基点で30件成功、終了0 | 同じ30件と `resident-deletion.spec.mjs` の2件、計32件成功、終了0 |
| `python -B scripts/test_resident_deletion.py` | #356 の移行追加前のため対象外 | 4件成功、終了0。v79 から両移行、v80 から v81、旧元気口座と世界口座の訂正、ロールバックと外部キー。 |
| Native、下記の合同回帰 | 100件成功、1件失敗、子プロセス用1件対象外、終了101 | 103件成功、同じ1件失敗、同じ1件対象外、終了101。既存102件の判定は一致し、住人削除・DEV の新規3件は成功。 |
| `npm test`、`npm run build`、`npm run build:memory-dev` | `npm test` 85件成功、終了0 | `npm test` 85件成功、両 UI ビルド成功、各終了0 |
| `cargo check --offline --locked -j 2 -p mederium-desktop --features 'app-shell,custom-protocol,tauri/test' --tests` と `cargo check --offline --locked -j 2 -p mederium-desktop --features 'memory-dev,custom-protocol' --bin mederium-memory-dev` | 比較対象外 | 通常版と DEV 版をそれぞれ確認、各終了0 |
| `python -B -m unittest discover -s scripts -p test_resource_retirement.py` | 35件成功、1件失敗、終了1 | 同じ `WorldUsageHistory.tsx` の1件が失敗、終了1。[#360](https://github.com/mikoto2000/Mederium/issues/360) |
| `cargo fmt --all -- --check`、`npm run format:check`、`python -B scripts/check_docs.py`、`python -B -m unittest discover -s scripts -p test_backlog_contract.py`、`git diff --check` | 比較対象外 | 各終了0。台帳検査器の試験12件成功。 |

Native は `cargo test --offline --locked -j 2 -p mederium-desktop --features memory-inspector --lib --no-run` で作成し、実行ファイルに `generation2:: resident_portability:: resident_file_lifecycle world_set::native_tests context_contracts memory::inspector:: accounting_owner late_usage_correction_does_not_create_connection_isolation statement_updates_original_position_without_resolving_communication --test-threads=1` を指定した。基点と候補で同じ Windows 条件と合成データを使った。旧入出力のプレビュー失効・応答喪失と受入票の再試行、および Native 起動による v78・v79・v80 から v81 への前方移行は成功。共通の失敗は、v67 を模した既存の `world_set::native_tests::native_definition_round_trip_omits_local_state_and_stays_stopped` の再開時の `Storage`。別のインメモリ試験では公開 SQL から作った v67 を v81 に移行し、住人単体削除後も世界セット受入票を保持した。外部キー違反は0件だった。

ログはそれぞれの作業ツリーの `.workflow-state` にある。候補は `native-356-integration.log` と `issue-356-integration-playwright.log`、基点は `native-118607d.log` と `issue-356-118607d-playwright.log`。

#351 は未統合のため、独立選択入出力との合同回帰は後発側に残る。独立再レビュー、push・PR、CI、main への統合と統合後回帰、候補作業ツリーの後片付けは保留。隔離合成DB・Fake IPC・合成 ZIP を使い、実データ・実LLM・外部送信は対象外とした。

## 初回候補の記録

基点は `7d718a81a00d53152d35db0ae3c4ea6f6dd1812f`。必須先行 #352 は PR #364、管理対象の分離 #354 は PR #365 で統合済み。候補ブランチは `codex/issue-356-resident-deletion`、製品変更の HEAD は `fcc0f02`。Windows の専用 worktree `F:/project/mederium/.worktrees/issue-356` で実装し、比較用は `.worktrees/issue-356-base` に分離した。

## 受け入れ条件との対応

| 確認 | 証拠 |
| --- | --- |
| 356-1 | Playwright で未所属・場未配置・配置済み、同名、専用ボタン、取消、在席・古い確認の拒否、同名の新規登録での別IDを確認。Native も明示停止、版、在席、世代を照合した。 |
| 356-2 | 合成 SQLite で対象の個別経験・記憶・評価・元気・定義の除去を確認。もう一人の経験、公開発話・当時名、通信・結果・利用量・口座別精算・元気の監査を前後比較した。 |
| 356-3 | #352・#354 の既存 Playwright と Native の世界・場の削除、所属／配置、旧移住を回帰した。#353 の取り込み後に合同回帰する。 |
| 356-4 | 隔離 SQLite で途中失敗の取消、参照整合性、削除済みIDの保護を確認した。Native で並行確定、再起動、同一要求の再試行、本人と別住人の旧所属 Unknown、未整理経験付きの受入から削除・再取込・明示追加まで照合した。#351 の取り込み後に合同回帰する。 |
| 356-5 | R41/R46、削除契約、台帳と利用手順を更新した。依存関係、ライセンス、ワイヤ形式の変更はない。 |

## 実行結果

Windows、Rust 1.99.1、Node.js 24.22.1、Playwright 1.66.1。データはインメモリ SQLite または専用の一時ディレクトリに作成し、ブラウザーはローカルの Fake IPC fixture を Chromium で操作した。Native の基点と候補の試験には `RUST_MIN_STACK=8388608` を指定した。着手時のシステムのコミット余裕は約2 GiBで、約48 GiBに回復してから Native を2ジョブでビルドした。実ユーザーDB・実データ・実資格情報は開いていない。実モデル接続・外部送信は行っていない。

| コマンドまたは対象 | 基点 | 候補 |
| --- | --- | --- |
| `python -B scripts/test_resident_deletion.py` | 移行を追加する前、同じ fixture が未追加の v80 で2件失敗、終了コード1 | 3件成功、終了コード0。v79 の実績、外部キー、旧元気口座の確定済み利用の保全を確認。 |
| `npm test` | 比較対象外 | 85件成功、終了コード0 |
| `npm run build` | 比較対象外 | TypeScript・Vite 成功、終了コード0 |
| Playwright `resident-deletion.spec.mjs resident-membership.spec.mjs garden-management.spec.mjs --workers=1 --reporter=list` | 新規試験1件が削除ボタンの欠落を検出、終了コード1 | 15件成功、終了コード0。ローカル fixture と専用 Chrome プロファイルを使用。 |
| `cargo test --offline --locked -j 2 -p mederium-desktop --lib --no-run` | 成功、終了コード0 | 成功、終了コード0 |
| Native 実行ファイルに `generation2:: resident_portability:: resident_file_lifecycle world_set::native_tests context_contracts --test-threads=1` | 93件成功、1件失敗、子プロセス用1件対象外、終了コード101 | 95件成功、基点と同一の1件失敗、子プロセス用1件対象外、終了コード101 |
| `cargo test --offline --locked -j 2 -p mederium-desktop --lib -- generation2::resident_deletion remembered_acceptance_persists_an_owned_head_short_memory_and_exact_energy --test-threads=1` | 削除経路は追加前 | 最終コードで3件成功、終了コード0 |
| `cargo check --offline --locked -j 2 -p mederium-desktop --features 'app-shell,custom-protocol,tauri/test' --tests` | 比較対象外 | Tauri コマンド登録とテストターゲットのコンパイル確認、終了コード0 |
| `python -B -m unittest discover -s scripts -p test_resource_retirement.py` | 35件成功、既存1件失敗、終了コード1 | 同じ `WorldUsageHistory.tsx` の静的検査1件が失敗、終了コード1。[#360](https://github.com/mikoto2000/Mederium/issues/360) |
| Native の旧レイアウト、利用訂正、接続隔離の追加回帰3件 | 比較対象外 | 3件成功、終了コード0 |
| `python -B scripts/check_docs.py`、`python -B -m unittest discover -s scripts -p test_backlog_contract.py`、`npm run format:check`、`cargo fmt --all -- --check`、`git diff --check` | 比較対象外 | 終了コード0。台帳検査器の試験12件成功。 |

Native の共通の失敗は `world_set::native_tests::native_definition_round_trip_omits_local_state_and_stays_stopped`。v67 を模した既存 fixture の再開が同じ箇所で `Storage` を返す。基点からテスト結果が変わった既存項目は0件、削除専用の新規2件は成功した。[#352 の比較記録](../issue-352/RUN_RESULTS.md)

別途、公開済み SQL の v1〜67 だけで作ったインメモリ SQLite に、世界・場・住人・世界セットの受入を各1件保存した。そこからの v79・v80 への前進移行は両方成功した。v80 で住人だけを削除しても世界セットの受入票は一致し、両版の `foreign_key_check` は0件だった。

## 安全性レビュー

- 通常 UI の削除操作は、観察画面や箱庭の対象選択と独立する。Native の排他、操作世代、明示停止、在席・所属・版・保留の確認を通る。削除後の住人IDへの設定・招待と、新しい実行は拒否する。
- 削除は一トランザクションで、私的本文を除去する。確定会計、接続隔離、公開履歴、他住人側の参照と受入票を維持する。同じ操作IDの確定結果は元の確認要求に限り照会できる。
- 削除後の旧元気口座には残高がないため、その口座の再精算を要求する利用訂正は新規受付と確定時に拒否する。保存済みの利用版と精算を保持する。通常の世界口座だけの利用実績には既存の経路を使う。
- OS のバックアップや別のファイル、WAL や未使用ページの完全消去は対象外。削除処理に送信・評価・課金の呼び出しを追加していない。

## 残作業

#351 と #353 は未統合。両件の統合後に、未整理経験のある受入を削除して同じ受入を再試行しても住人が戻らず、別の同名住人が変化せず、明示追加時だけ新IDが作られることを結合側の fixture で照合する。世界・場の削除後に住人が保全されることも確認する。独立レビュー後に push・PR を判断する。CI、main 統合、マージ後回帰、候補 worktree の削除は保留。
