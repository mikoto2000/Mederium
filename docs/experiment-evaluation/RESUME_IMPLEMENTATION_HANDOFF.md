
# 評価の途中再開　実装と引継ぎ

2026-12-25 JST。[Issue #254](https://github.com/mikoto2000/Mederium/issues/254) の通常版単一・比較評価に、保存済み試行の明示再開を接続した。統合基点は #253 PR #255 マージ `b4d92da27cf4cdb2db51ce55e66b229f790574cf`（tree `8bf007b423d52f0d3e68652a72f639252e885215`）。[最終設計](RESUME_DESIGN.md) `a53b97cdb46a0e5d16e2345f228c92ed38a459fb` と [#253 の設計](EVALUATION_RETRY_DESIGN.md)を照合した。先行実装の保存点は `0899d1bdd47fbca15d9824cb9dee11e46d11fc82`。統合の製品コードは `5e14f15` と `8735bba`。

## 実装

- [単一再開サービス](../../crates/mederium-desktop/src/local_evaluation/selected_resume.rs) は、初回の凍結計画・DB ID とファイル実体、絶対期限、正規の正常ターン、報告 usage・口座別精算・記憶を照合する。Windows の既存評価 DB と journal に限定し、自動移行や Fresh 初期化を呼ばない。通常の Native 経路を確定済み境界から使い、準備済み評価・参加を繰り返さない。受付の一次・用途・累計枠を同じ DB で継続し、セグメントをまたぐ旧 retry 鎖の継続を拒否する。
- [比較再開サービス](../../crates/mederium-desktop/src/local_evaluation/comparison_resume.rs) は正規順の最初の未完了を選び、引渡し済みの子は保存結果を参照する。期限内の子の証拠があり、親参照だけが未発行の場合は送信なしで補記する。再開した子の公開イベントは既存範囲を照合し、追加範囲だけを JSONL に発行する。正常序数と中断行を含む Native 番号を [reader](../../scripts/evaluation/comparison_result.py) が別々に検証する。
- [履歴・確認 UI](../../ui/src/EvaluationResumeControls.tsx) とアプリケーションサービスを main ウィンドウの既存権限に接続した。選択と確認は推論を始めず、明示承認後に OS ロック下で記録と設定を再照合する。正常数が目標で公開だけが不足した場合は生成なしで確定する。旧固定 Garden v1、単一 v1/v2、比較 v1/v3 は従来の reader を維持する。[利用手順](LOCAL_EVALUATION.md#保存した試行を再開する)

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
