# #356 住人単体の削除

[利用者合意](https://github.com/mikoto2000/Mederium/issues/356#issuecomment-8294029517) · [削除契約](../../design/RESIDENT_DELETION.md) · [受け入れ条件 356-1〜5](../../quality/ACCEPTANCE_CRITERIA.md#issue-356) · [IMP-114](../../product/IMPROVEMENT_BACKLOG.md#imp-114)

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
