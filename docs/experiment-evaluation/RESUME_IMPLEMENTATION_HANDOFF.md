
# 評価の途中再開　実装と引継ぎ

2026-12-25 JST。[Issue #254](https://github.com/mikoto2000/Mederium/issues/254) の通常版単一・比較評価に、保存済み試行の明示再開を接続した。統合基点は #253 PR #255 マージ `b4d92da27cf4cdb2db51ce55e66b229f790574cf`（tree `8bf007b423d52f0d3e68652a72f639252e885215`）。[最終設計](RESUME_DESIGN.md) `a53b97cdb46a0e5d16e2345f228c92ed38a459fb` と [#253 の設計](EVALUATION_RETRY_DESIGN.md)を照合した。先行実装の保存点は `0899d1bdd47fbca15d9824cb9dee11e46d11fc82`。統合の製品コードは `5e14f15` と `8735bba`。

## 実装

- [単一再開サービス](../../crates/mederium-desktop/src/local_evaluation/selected_resume.rs) は、初回の凍結計画・DB ID とファイル実体、絶対期限、正規の正常ターン、報告 usage・口座別精算・記憶を照合する。Windows の既存評価 DB と journal に限定し、自動移行や Fresh 初期化を呼ばない。通常の Native 経路を確定済み境界から使い、準備済み評価・参加を繰り返さない。受付の一次・用途・累計枠を同じ DB で継続し、セグメントをまたぐ旧 retry 鎖の継続を拒否する。
- [比較再開サービス](../../crates/mederium-desktop/src/local_evaluation/comparison_resume.rs) は正規順の最初の未完了を選び、引渡し済みの子は保存結果を参照する。期限内の子の証拠があり、親参照だけが未発行の場合は送信なしで補記する。再開した子の公開イベントは既存範囲を照合し、追加範囲だけを JSONL に発行する。正常序数と中断行を含む Native 番号を [reader](../../scripts/evaluation/comparison_result.py) が別々に検証する。
- [切替前の履歴・確認 UI](https://github.com/mikoto2000/Mederium/blob/6b6c9452203c7f7c651f34415ed8c06ac0ff4d52/ui/src/EvaluationResumeControls.tsx) とアプリケーションサービスを main ウィンドウの既存権限に接続した。選択と確認は推論を始めず、明示承認後に OS ロック下で記録と設定を再照合する。正常数が目標で公開だけが不足した場合は生成なしで確定する。旧固定 Garden v1、単一 v1/v2、比較 v1/v3 は従来の reader を維持する。[利用手順](LOCAL_EVALUATION.md#保存した試行を再開する)

関連は #254 AC-1〜3、[#224](https://github.com/mikoto2000/Mederium/issues/224) AC-01〜07、[#221](https://github.com/mikoto2000/Mederium/issues/221) AC-01〜08、[#230](https://github.com/mikoto2000/Mederium/issues/230) AC1〜4、[R29〜31、R33、R35、R36、R39・R40、R44](../product/REQUIREMENTS.md)、[AC128〜131](../quality/ACCEPTANCE_CRITERIA.md)。IMP-067・IMP-099 は両項目の受け入れ条件に従い現行の状態を維持。依存・ライセンス変更は0件。

## 合成検証と原本

Windows x64、Rust 1.99.1。元ログは専用 worktree の `.workflow-state/issue-254-resume/`。先行 Rust 判定・比較順と UI で Red を確認してから実装した。統合工程では、終了後の B 再開で A を開き直さないこと、親参照の補記では送信・後続 DB 作成がないこと、別 OS プロセスを確定済みターンの後で終了して同じ DB を再開できることを確認した。目標到達から公開の間に停止した合成試行は、残り0ターンで再評価・送信なしに確定し、Python reader で再読取した。

| 検証 | コマンド・元ログ | 証拠 |
| --- | --- | --- |
| 独立判定 | `rustc --edition=2021 --test -D warnings crates/mederium-desktop/tests/selected_evaluation_resume.rs`、`rust-final.txt` | 16件。中断の Native 番号、停止と期限、残量、親子の順序・参照 |
| 合同 Native | `RUST_MIN_STACK=16777216`、`cargo test --offline --locked -j 2 -p mederium-desktop --lib --no-run`。実行体のフィルターは `local_evaluation memory::resource_runner::tests generation2::turns::retry::tests dispatch_order_covers_first_transport_poll --test-threads=2 --skip local_resource_tls --skip phase3_live`。 `native-final-build.txt`、`native-final-verified.txt` | 111件成功・失敗0件・既定の除外3件。単一・比較と通常観察、#253 の準備・記憶・ターンの対象回帰 |
| 別 OS プロセス停止 | `cargo test --offline --locked -j 2 -p mederium-desktop --lib single_resume_after_process_exit_reads_the_durable_native_checkpoint`、`process-resume.txt` | 強制終了後に開始原本と DB を読んで前半の発話を一度だけ計上し、残った明示沈黙まで確定 |
| reader・評価器 | `python -B -m unittest discover -s scripts/tests -p 'test_*evaluation*.py'`、`reader-joint.txt` | 33件。旧形式・途中・復元後、Native 番号の欠番、世代の分岐・追加 JSONL の改変拒否 |
| UI | `npm test`、`npm run build`、`MEDERIUM_PLAYWRIGHT_CHANNEL=chrome` で `npm run test:resources-e2e -- evaluation-resume.spec.mjs --workers=1`。 `ui-unit-joint.txt`、`ui-build-joint.txt`、`playwright-joint.txt` | UI 64件、対象 Chrome 3件。通常観察・設定画面を含む全 Chrome 回帰76件も成功。IPC 引数、取消と閲覧の非送信、非課金確認付きの明示操作 |
| 権限・文書 | `cargo check --offline --locked -j 2 -p mederium-desktop --lib --features desktop-shell,custom-protocol,tauri/test`、`python -B scripts/test_tauri_startup.py`、`scripts/check_docs.py`、`scripts/check_product.py`、`git diff --check` | Windows Tauri のコンパイル・権限登録、起動試験4件。 `app-shell-final.txt`、`tauri-startup.txt`、`docs-joint.txt`、`product-joint.txt` |

全 Chrome 回帰の初回実行で、#253 の旧期待値を残していた2件が失敗した。期待値を新しい期限・用途別累計・再試行待機に合わせて全件を再実行した。共有ポートの既存プロセスに触れず、専用 worktree 内の設定でポート4187を使用した。再現コマンドは `npm run test:resources-e2e -- --config .workflow-state/issue-254-resume/playwright-local.config.mjs --workers=2`。元ログは `playwright-before-expectation-fix.txt` と `playwright-full.txt`。

## レビューで残す確認

自己確認では、再開が通常観察の保存先へフォールバックしないこと、DB と rollback journal の照合、元ファイルの非上書き、Unknown を0扱いしないこと、公開結果と UI 返却値に資格情報・生ログ・非公開記憶を追加しないことを確認した。実利用 DB・実LLM・707e・有料API・#243 は0件。実機 WebView での手動操作、全 workspace・管理下評価の全回帰、SQLite の hot journal を含む全強制終了地点と壊れた途中ファイルからの再発行、独立セキュリティレビューと CI は未確認。破損や照合できないファイルでは原本を残して停止する。push・PR・マージは独立レビュー後の工程。


## 独立レビュー指摘への修正

指摘受領時の HEAD は `55842c5fa0ec68f6a055f166e91bfe08f81eb041`。#254 AC-1〜3 に対し、次の合成回帰を追加した。

- 停止前に受付・終端・精算が確定した未送信リトライ鎖は、元の ID と精算のまま保持する。再開後はその鎖を再送せず、元の期限・残量で新しい論理推論を受け付ける。リトライ待機中に停止して DB を開き直す試験では、先行行の受付、記憶 head、経験 ID、口座別台帳が再開前後で一致し、正常ターンが1件増えた。未確定・Unknown を含む先行受付の送信拒否は合同 Native で確認した。
- 比較の追加 JSONL まで発行した地点と、子結果だけを発行した地点をそれぞれ合成中断で再現した。公開済み JSONL と途中ファイルのバイト列を維持し、追加推論0件で子結果を補った。子結果だけの場合は完了した DB、精算、公開結果を再照合した。期限内の引渡し確認後に親参照を補い、先行 A を参照したまま別途明示承認で B に進める。期限切れの試験では B の DB 作成も送信も0件だった。
- 比較の再開確認と実行前に、発行済み履歴の正規 JSONL を DB の確定済みイベントから再生成して照合する。承認画面表示後に DB の公開発話を変えた試験では、追加送信0件、公開ファイルの変更0件、後続 B の DB 作成0件を確認した。
- 比較履歴 UI は最新の確認済み世代と状態を表示する。Native 試験で第3世代の完了を取得した後、破損を入れると未確認に変わった。Python reader に破損した子結果世代を渡す試験では、構造化エラーと終了コード3を確認した。

Red の元ログは `review-retry-red.txt` と `review-reader-red.txt`。前者は新しい論理推論が受け付けられず正常1件のまま、後者は reader が終了コード1で終了した。以下のログは専用 worktree の `.workflow-state/issue-254-resume/` に保存した。

| 検証 | コマンド・元ログ | 結果 |
| --- | --- | --- |
| 合同 Native | 上表の合同 Native と同じビルド・実行条件。 `review-native-build.txt`、`review-native-joint.txt` | 115件成功、失敗0件、既定の除外3件 |
| reader・評価器 | `python -B -m unittest discover -s scripts/tests -p 'test_*evaluation*.py'`、`review-reader.txt` | 34件成功 |
| UI | `npm test`、`npm run build`、上記の専用設定による全 Chrome 回帰。 `review-ui.txt`、`review-ui-build.txt`、`review-playwright-full.txt` | 単体64件と Chrome 76件成功、ビルド成功 |
| Tauri・文書 | `cargo check --offline --locked -j 2 -p mederium-desktop --lib --features desktop-shell,custom-protocol,tauri/test`、`python -B scripts/check_docs.py`、`python -B scripts/check_product.py`、`git diff --check` | 成功。 `review-shell.txt`、`review-docs.txt`、`review-product.txt` |

自己確認では、新規推論の前に権限・送信・先行未確定受付の既存ゲートを通ること、公開の補完が既出ファイルを置換しないこと、UI と reader に非公開データや資格情報の出力を増やさないことを確認した。依存・ライセンスの変更と、実利用 DB・実LLM・707e・有料API・#243 の実行は0件。レビュー再判定、CI、実機 WebView、全 workspace 回帰、SQLite hot journal を含む全中断地点の網羅は未確認。


## 再レビュー指摘への修正と #242 統合

再レビュー時の HEAD は `abc5385ab79c856f5682fe756535d2d6ceeb6bad`。#242 の PR #259 を含む main `262adab904f577375f186ff1d1fa0e2527a83ce0` を専用ブランチへ取り込んだ。未決事項台帳の #242 と #254 の記録を両方保持し、既存評価 DB を開く台帳にも #242 の精算時計を設定した。

| 受入条件 | 合成検証 |
| --- | --- |
| AC-1 同一試行の再開と累計枠 | 単一試行の初回結果、再開記録、再開済み結果の各発行途中を再現。既出の保存結果・断片を維持し、同じ確定ターン、受付、使用量から追加送信0件で発行を補った。復旧が繰り返し中断した状態からも既存断片を残して確定した。目標3、正常1、判断の一次枠残り1では、不足を再開確認に表示し、承認を拒否した。旧リトライ鎖、確定済みターン、口座別精算、経験、記憶 head は同じ DB に保持された。確定済み旧鎖のゲートは元のセグメント内で新規要求を拒否し、次のセグメントに旧鎖の制約を持ち越さないことを個別に照合した。 |
| AC-2 比較試行の継続 | 単一と比較親子で世代ファイルの範囲、欠番、先行記録と末尾の途中記録を送信前に照合する。単一 fixture では上限外、欠番、大小文字違い、対応記録のない結果、重複キーを入れ、承認拒否・原本保持・追加送信0件を確認。比較の発行中断、期限内引渡し、期限切れの B 未作成、B 再開時の A の保持、公開履歴と DB の送信前照合を再実行した。 |
| AC-3 既存の操作と reader | Python reader が Native の復旧結果を再読取できること、異常世代を構造化エラーと終了コード3で報告することを確認した。通常観察、#253 の準備・記憶・再試行、#242 の確定日時・使用量グラフと、枠不足の確認 UI を合成回帰に含めた。 |

かならず判断が必要な残り正常ターン数と、未実施と確認できる準備を、一次枠・総要求枠・用途別枠の残りと照合する。発話と記憶整理は将来の判断で変わるため固定の最低数に含めない。ステージは既出のパスを置換せず、発行名ごとに最大64回の復旧ステージを使用できる。上限に達した場合はファイルを残して停止する。

Red は `rereview-red.txt` に3件。途中の再開記録で発行エラー、上限外世代で再開を許可、一次枠不足で再開を許可した。試験原本の保存先は `.workflow-state/issue-254-resume/`。

| 検証 | コマンド・元ログ | 結果 |
| --- | --- | --- |
| 合同 Native | 上表の合同 Native のフィルターに `resource_ledger::world_usage_chart` を追加。 `rereview-final-build.txt`、`rereview-final-native.txt` | 118件成功、失敗0件、既定の除外4件 |
| #242 精算統合 | `cargo test --offline --locked -j 2 -p mederium-desktop --test resource_execution_storage world_chart_reads_settlement_time_and_signed_corrections -- --exact`、`rereview-chart-ledger.txt` | 1件成功 |
| reader・評価器 | `python -B -m unittest discover -s scripts/tests -p 'test_*evaluation*.py'`、`rereview-final-reader.txt` | 34件成功 |
| UI | `npm test`、`npm run build`、上記の専用設定による全 Chrome 回帰。 `rereview-ui.txt`、`rereview-ui-build.txt`、`rereview-playwright.txt` | 単体67件、Chrome 80件、ビルド成功 |
| 権限・文書 | 上記の Tauri コンパイル・起動設定、文書・製品境界のチェック、`git diff --check`。 `rereview-final-shell.txt`、`rereview-startup.txt`、`rereview-docs.txt`、`rereview-product.txt` | 成功 |

自己確認では、世代の異常時に推論許可へ進まず、途中ファイルの内容を実行入力として使わず、公開結果へ新たな秘密情報を含めないことを確認した。依存とライセンスの変更は0件。独立再レビュー、CI、実機 WebView、全 workspace、全強制終了地点と SQLite hot journal、#242 の長期性能計測は未確認。実データ・実LLM・707e・有料API・#243 の実行は0件。
