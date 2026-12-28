
# #283 CLI 評価の実装・検証記録

2026-12-28 の初回作業。GitHub の `main` とローカル `origin/main` が `6b6c9452203c7f7c651f34415ed8c06ac0ff4d52` で一致することを確認した。作業先は `F:\project\mederium\.worktrees\issue-283-cli-evaluation`、ブランチは `codex/issue-283-cli-evaluation`。#258 は PR #263 のマージ済みの状態から開始した。通常版の入口の撤去は CLI の同等性確認後に行う。 [#283](https://github.com/mikoto2000/Mederium/issues/283) · [#243 の実行記録](../issue-243/RUN_RESULTS.md)

関連要件は NFR01、R29・R30（AC77〜87）、R33（AC95〜100）、R42（AC123・IMP-059）、R44（AC128〜131）。#269 の入力契約と #271 の保存・復旧を再利用した。IMP-059 の採否と既存検証の扱いは台帳の記録に従う。既存依存の Windows Console 機能を CLI feature から有効にした。新規 crate、ライセンス変更、SQLite migration、公開 v4 フォーマット変更はない。 [#269](../issue-269/RUN_RESULTS.md) · [#271](../issue-271/RUN_RESULTS.md) · [IMP-059](../../product/IMPROVEMENT_BACKLOG.md#imp-059)

| 受入 | 初回の差分 | 次の検証 |
| --- | --- | --- |
| 1 固定合成 | 同じ `LocalEvaluation` を Windows x64 の専用バイナリから呼ぶ | 実行ファイルで発話1・沈黙1・費用0・送信先なしを reader で照合 |
| 2 Fresh・停止・復旧 | #269 比較 v1 と単一参照 v1、専用登録、開始時再照合、世代付き進捗・停止、Native 再開・再公開 | 縮小 A/B 各2正常・2反復、A1/B1 の途中停止と別プロセス再開。100正常・間隔60秒のプレビュー。リトライ・期限・Unknown・予約直後中断の異常系 |
| 3 v4・採点・旧出力 | Native の結果・イベント発行を共有。正規 reader を使うプロセス試験を追加 | 新規 v4 と追加世代、引渡し時の DB 解放、確定ターン重複なし、採点、既存データの前後ハッシュ |
| 4 通常版からの分離 | CLI feature と Tauri の依存境界を追加。通常・診断・記憶検査・管理下 worker は従来入口のまま | CLI 同等性確認後に評価専用 UI・IPC を削除し、通常・診断・記憶検査・管理下の回帰 |
| 5 利用手順 | README、CLI 手順、#243 チュートリアルからの参照と60秒間隔 | Windows 新規領域でコマンドを順に通す |
| 6 独立レビューと隔離 | Git 専用 worktree と Windows 保存・キーストア境界 | 最新 main で再検証、独立レビュー、指示後に PR・マージ後回帰・cleanup |

## 軽量確認

- Cargo metadata のターゲット検査は実装前に失敗し、専用 feature とバイナリ登録後に成功した。通常 CLI と合成 CLI のオフライン依存ツリーでは Tauri、WebView2、旧管理下 worker の追加 feature が選択されていない。
- CLI 引数の Rust テスト3件は未実装状態で失敗し、実装後に成功した。Windows の既存依存メタデータを読んだ `rustc --emit=metadata` で、`cfg(test)` に依存しないライブラリと実行入口を型検査した。この検査は Cargo でのリンクおよび起動を含まない。
- Python の固定合成、単一、比較、体験評価の既存 reader スイートを実行。ホスト既定の一時ディレクトリでは書込拒否が起きたため、専用 worktree の一時領域へ切り替えた。38件が成功し、ハードリンク試験1件は通常権限でリンク作成が拒否されたため、合成ファイルだけを対象に承認付きで再実行して成功した。
- `scripts/check_docs.py`、`scripts/check_product.py`、`git diff --check` は成功した。
- `check_local_cli` の起動手順を追加した。実行ファイルでの固定合成・単一・A/B・監視停止・同一 ID と期限での再開・v4 照合は次の検証枠で行う。

## 実装時のセキュリティ確認

新規ワークスペースを固定ドライブに作成し、Win32 のディレクトリハンドルとファイル実体に紐付ける。開くときはジャーナルを含むカタログの同一性を検証する。選択評価 DB の排他と解放は既存 Native 処理に委譲する。別プロセスの `status` と `stop` は制御 JSON だけを使い、試行 DB を開かない。停止要求は現在見た世代に対して作成され、先行世代から後続世代へ適用されない。

キー入力は Windows コンソールの set-only とワークスペース別の OS キーストアに限定する。ルート承認と応答確認は別コマンドで、開始は非課金の明示確認を要求する。合成 feature では Native 接続設定・鍵操作と実 transport を閉じ、`RawWire` の合成応答を設定する。Windows のサスペンド／復帰は既存の評価停止処理に接続した。実施済みの確認はコードと軽量テストで、実行時の OS キーストア、電源通知、ACL・リンクの負例、通常版データの保全および独立レビューは未確認。 [Windows の電源通知 API](https://learn.microsoft.com/en-us/windows/win32/api/powerbase/nf-powerbase-powerregistersuspendresumenotification)

## 実行枠で行う作業

[CLI 手順の合成検証](../../experiment-evaluation/CLI_EVALUATION.md#開発時に合成だけで照合する) を Windows x64 で行う。専用 target を2つ使う場合は F: に合計 10〜25 GiB を目安に確保する。初回ビルドと縮小検証は合わせて 15〜40 分の見積りで、実測は未取得。初回確認時の F: 空きは約610 GiB。Rust のリンクが済んでから、実行ファイルの合成検証、失敗・復旧の追加、最新 main での統合確認へ進む。実モデル・有料 API・利用者のデータは検証対象外。

## Windows x64 の実行ファイルでの同等性

検証対象は初回実装コミットを含む `ffae78051b5cd85a34946834fa6ce47c8b59784e`。MSVC の Rust 1.99.1、4 jobs、同じ worktree 内の専用 target を使用した。通常 CLI は約2分、依存を共有した合成 CLI は約25秒。固定合成は両方の実行ファイルで v1 reader が成功し、発話1・沈黙1、費用0、送信先なしを確認した。

- 合成 CLI の単一 Fresh は2正常で精算済み、単一 v4 reader が成功した。3人・A/B 各100正常・間隔60秒の非送信プレビューが期待枠と一致し、期待要求数を変えた計画からは同じ確認値で開始できなかった。
- 縮小比較 `bee5656e-92cc-46ee-8ad7-537133fb357b` は A1 → B1 → A2 → B2 の各2正常、計8正常。個別プロセスの `status` で A1/B1 の各1正常を観測し、`stop` で停止した。再開ではそれぞれの試行 ID・初回絶対期限・消費済み要求枠を照合した。前世代の停止要求を差し込んだ後も、後続世代は A1 を終えて B1 に進んだ。A1 の初版成果物のバイト列と A1/B1 の最初の正常ターンは保持され、全試行の正常ターン ID は重複しなかった。
- 比較 v4 reader は途中と完了結果を照合し、全4試行で `databaseReleased=true`、精算済みを確認した。同じ成果物へのオフライン体験評価では、全範囲で各試行の観測2・欠測0・沈黙1/2、条件別集計の成立を確認した。
- 旧管理下 worker を `experiment-dev` のみでビルドし、実行ファイルから保存契約 v3・G2 schema 70・固有 feature を取得した。既存のバイナリ照合で、worker 専用マーカーの両 CLI からの除外を確認した。
