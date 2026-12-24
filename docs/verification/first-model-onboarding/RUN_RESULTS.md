# #209 初回モデル登録の検証

2026-12-24 JST。対象は IMP-017 の初回モデル登録、R08/R16/NFR02 と AC46。応答確認と観察開始の分離は R17 と AC111/112 の回帰範囲。API形式と推論強度は #210 の担当範囲。[Issue #209](https://github.com/mikoto2000/Mederium/issues/209)

## 設計の証跡

- 作業開始時は GitHub main とローカルの `origin/main` が `f23b7bbf258a687ae2e2ebb99c8541b82bd963e5` で一致した。検証中に統合された PR #208 の研究ノートと PR #219 のアプリアイコンを反映し、取得済み main `6369824d93156600164c077032c711d660f8d9ea` に載せ替えた。#209 が変更した実装と試験ファイルは載せ替え前後で同じ Git blob を保持した。
- 独立設計 `79157e9166e79d1946fb99d37906b21ab367ada2` と初回取り込み `e15945a1169256a3790dbb40c921e88a644234c3` は同じ親と tree `f2cee7483f758cf94fb720d2fb77a2986689cad4` を持つ。載せ替え後の設計コミットでも下記3文書の blob が一致した。設計側 worktree は原本のコミットを保持している。

| 取り込んだ原本 | Git blob |
| --- | --- |
| [初回モデル登録の設計](../../design/FIRST_MODEL_ONBOARDING.md) | `5879230f07881f4a3e5cfc144e55dcc98a6f176a` |
| [改善バックログ](../../product/IMPROVEMENT_BACKLOG.md#imp-017) | `ac432d3d1fb741a0f87d4a783e25ce5cd43ddf0f` |
| [未決事項](../../product/OPEN_ISSUES.md) | `5af49d62761294f41f019c2618f1c2ffe23e06ba` |

設計ファイルの両チェックアウトの SHA-256 はともに `2a2f53e0e4f5ed7f431c54d387b7470c7b514060a8374f8b7c1a6d54dd0396f1`。改善バックログには実装経緯を追記した。

## 受け入れ条件

通常画面の `ResourceApp` と既存 Tauri adapter を Chrome の合成 IPC で操作した。予約ドメインの接続先を使い、ブラウザーからの外部リクエストを遮断した。Native は隔離インメモリ SQLite、合成の経路と時計、ループバックの HTTP fixture を使った。

| #209 | 確認内容 |
| --- | --- |
| 1. 接続のみの環境から承認・取得・選択・登録 | 500px と 1182px で「次の1手」から対象経路を確認・承認。登録画面で取得し、ID を選択して保存し、準備に復帰。接続 ID・モデル ID・補完値・IPC 順序を照合した。上限なし候補には現行の手入力を求めた。 |
| 2. 有効な承認の再利用と再確認 | 有効な保存済み承認で再承認を省略。未承認、確認 ID 期限切れ、経路変更では再確認へ進んだ。Native は変更経路を送信 claim 前に拒否する契約を検証した。Bearer の再登録が必要な状態で一覧取得ボタンは無効になった。 |
| 3. 旧候補の分離 | 準備と設定を往復しても同一条件では再取得せず、同じ候補 ID を返す別接続の補完値を分離。接続・承認・キーの改訂、接続削除で旧候補を無効化した。承認改訂・接続削除・停止後に到着した応答を表示しなかった。 |
| 4. 一覧取得は明示1回。失敗・空・非対応から復帰 | 画面を開く・承認・保存だけでは取得0回。Enter と二重操作、空、404、認証拒否、形式不正、その他 HTTP 拒否、タイムアウト、不明エラーを確認した。明示再試行に新 ID が付き、手入力でも保存できた。取得後の読取失敗では読取だけで復帰し、手入力値を維持した。 |
| 5. Native 契約と生成・観察の分離 | 固定 `GET /v1/models`、本文なし、認証なしのヘッダー省略、Bearer ヘッダー、リダイレクト拒否、同一 ID の再送拒否、claim と結果を既存契約で検証した。初回 UI の一覧取得・保存・取消から応答確認・推論・評価・観察開始の IPC は0回。 |
| 6. Fake の状態網羅 | 未承認、承認済み未取得、候補あり、空、失敗、接続変更を通常入口で操作した。キー、外部通信無効、キーボード、フォーカス復帰、設定と既存モデルの案内を含む。 |

[Playwright の受け入れ](../../../ui/tests/e2e/model-onboarding.spec.mjs)・[通常画面の回帰](../../../ui/tests/e2e/resource-app.spec.mjs)・[Native 一覧契約](../../../crates/mederium-desktop/src/resource_driver/tests/model_list_contracts.rs)・[Native 承認と投影](../../../crates/mederium-desktop/src/route_consents.rs)

## 安全性の自己確認

スナップショットは適用済み接続 ID・設定リビジョン・保存済み承認リビジョンを返す。既存の SQLite 承認判定を読取トランザクション内で再利用する。DNS、HTTP、OS キーストアにアクセスせず、経路詳細・キー・応答本文を追加しない。隔離ストアでは投影を読んでも一覧 claim、生成 execution、予約、モデル能力承認は0件だった。

一覧の Native 実装は送信前に実測の経路を照合する。既存の HTTP・認証・明示操作 ID・Unknown とモデル保存の契約を使う。候補をセッション内の接続・承認・必要な資格情報の改訂で照合する。エラーは定型文、モデル ID はテキストで表示する。依存パッケージ、DB スキーマ、IPC コマンドの追加は0件。

## 実行記録

- Red は初回の承認・取得導線2幅と保存済み承認の再利用の3件で、新しいボタンが見つからず失敗した。
- `npm run build` 成功。 `npm test` は57件成功。 `npm run test:resources-e2e` は44件成功（#209 追加12件）。同時作業とのポート競合を避けるローカル設定を使用した。
- Native の一覧契約、送信先承認と投影、HTTP の直接回帰10件が成功した。
- 最新基点で `cargo test -p mederium-desktop --lib --locked --offline -j 4 -- --test-threads=4 --skip approved_unauthenticated_chat_registers_stamina_and_publishes_speech_without_input_count` を実行し、321件成功、既定の ignored 27件、指定除外1件。既定スタックでは既存の互換 Responses 試験がオーバーフローするため `RUST_MIN_STACK=16777216` で実行した。指定除外は終了前に切り上げた既存の合成500ターン試験。 [既知の既定スタック問題](../observation-stop-notification/RUN_RESULTS.md)
- `python scripts/check_product.py`、`python scripts/check_docs.py`、改善バックログの契約12件、`git diff --check` は成功した。

## 未検証・残作業

WebView2 実機、実サービス互換性、利用者データでの検証は未実施。実モデル API、利用者 DB、実観察、費用の発生は0件。独立レビュー、push、PR、CI、マージ、マージ後回帰は未実施。レビュー用に実装 worktree を保持する。
