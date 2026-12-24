# Issue #221 通常版の複数 Fresh 評価の実装検証

2026-12-24 JST。専用ブランチ `codex/issue-221-multi-fresh`。基点 `9da5477536b1c3f214ad052dab5a8e8a766b3b5c`。元の設計は `ed832b29a5c1a36795aeebe72a14713655976a85`。Issue の現行 AC-01〜08 を更新し、旧本文とコメントを履歴として保存した。公式 REST の `state=open` と native Status `In progress` を確認した。[現行 Issue](https://github.com/mikoto2000/Mederium/issues/221) · [設計](MULTI_FRESH_DESIGN.md)

## 合成受入

| AC | 照合した項目 |
| --- | --- |
| AC-01 | Rust で3住人のキーの重複と宣言差分を検証。PLACE 単独と WORLD・PLACE の両方を受理。確認後の本文変更・非課金確認なし・余分なIPC項目を拒否。実効定義とモデル・接続・計数の契約を版付き計画へ保存。 |
| AC-02 | A1 → B1 → A2 → B2 の4つの独立した G2・rollback journal・公開出力。各2正常ターンで発話1・明示沈黙1、各13生成、合計52生成。次ターンは当該試行の確定経験を使用し、前試行・観察の番兵と他者 SOUL の入力混入がない。実際の共通抽選の前後で送信を計数。 |
| AC-03 | 6準備 + 14ターン + 128記憶の短縮例。最大4試行・3,336要求。独立した記憶枠を使い切る負例、通常のH1と送信前圧縮、3住人の経験・記憶の分離、ローカル計数、期限・Stop・Suspend。 |
| AC-04 | 通信失敗の Unknown、推定精算済みでプロバイダー報告が欠測した usage、公開ファイルの先行ステージ競合、ワイヤ直前の停止・Suspend で、後続の試行ディレクトリ・DB・予約・送信が生じない。再起動後にも未解決集合と後続未開始を表示し、再実行を拒否。既知応答・利用量・口座別精算・公開ファイル照合を次試行の条件とした。 |
| AC-05 | Native で同一ターン3行動・話者付き発話・3参加通知・明示沈黙。別の合成では1,201公開イベントの全ID・末尾・件数を本番 exporter と別の Python プロセスで照合。経過中の非公開番兵を除外し、公開列の改変を拒否。 |
| AC-06 | 単一評価 #224、固定 Garden、既存 reader v1/v2、Chrome 通常画面と登録済み Tauri の MockRuntime、管理下 worker の承認・停止・合成復元を確認。 |
| AC-07 | Windows x64、app-shell/custom-protocol、G2 schema 52。通常 UI と IPC は合成 LAN の既存承認、Chat Completions、ローカル計数、非課金の明示確認を使った。計画にモデル・接続・推論の版と資源枠を保持。 |
| AC-08 | 操作、停止、再起動後の扱い、reader・再現コマンドを運用手順へ反映。 |

[操作と再現](LOCAL_EVALUATION.md)

関連要件は R29〜32、R34、NFR01、ADR0021、AC95〜100。通常版の比較条件の採用と、#222 の実比較・評価基準の採用は別工程。管理下の承認・資格・固定資産、#225 の保存境界、既存 B1・案C のゲートは引き続き各正本で追跡する。

## テスト結果

実装 SHA `8fd012e099e13f20dbe3c48bb4a12717f145a304`、tree `befb2013733decf9c2a4f083f85964a26f774813`。Rust 1.99.1、Node 24、Windows x64。Rust のローカル回帰では `RUST_MIN_STACK=8388608` を指定した。

| コマンド | 結果 |
| --- | --- |
| `cargo test --workspace --locked --offline -- --test-threads=4` | 573成功、既定の ignored 28件。最終の報告欠測修正を含む。 |
| `cargo test -p mederium-desktop --lib --locked --offline local_evaluation -- --test-threads=4` | 24成功、既定の ignored 2件。2×2 Native、H1通常整理・圧縮、Unknown・usage 報告欠測・保存・停止・期限、v3 1,201件、固定 Garden。 |
| `cargo test -p mederium-desktop --lib --features app-shell,custom-protocol,tauri/test --locked --offline selected_evaluation_ipc_requires_confirmation_and_runs_only_the_mock` | 1成功。従来の単一評価と比較の登録済みコマンドを同じ MockRuntime で操作。 |
| `cargo test -p mederium-desktop --features experiment-dev --test experiment_worker --locked --offline` | 15成功。合成承認、閉じた権限、停止、正規復元。 |
| 上と同じ feature の `--lib experiment::capture::tests` と `--lib research_state` | 公開採取3成功、B1の研究境界2成功。 |
| `npm run build`、`npm test`、`npm run format:check` | 成功。UI単体57件。 |
| `playwright test`、Chrome、専用ポート41751 | 32成功。通常の箱庭画面の入力・明示承認・停止・未開始。 |
| `python -B -m unittest scripts.tests.test_selected_evaluation_result scripts.tests.test_local_evaluation_result` | 4成功。従来 v1/v2 と固定 Garden。 |
| `cargo check -p mederium-desktop --features app-shell,custom-protocol --locked --offline` | 通常版の製品 feature で成功。 |
| `python -B scripts/test_tauri_startup.py` | 3成功。通常ビルド設定と既存の保存先ポリシーを確認。 |
| `cargo fmt --all -- --check`、`git diff --check`、`python -B scripts/check_docs.py`、`python -B scripts/check_product.py` | 成功。 |

資源枠テストの初回は型が存在せず Red。別の Red は正常応答の provider usage を外しても推定値で台帳が精算されたケース。通常版の推定会計を維持し、比較側でプロバイダー報告・精算を独立に判断するよう変更後、欠測時の後続生成を抑止できることを確認した。

## セキュリティ検証

通常の Tauri コマンドは main ウィンドウの既存許可に四つ追加した。呼出側から DB や出力先、接続 URL、資格情報を指定するフィールドを設けていない。権限、モデル版、経路、費用根拠、停止と期限を Native 側で確認する。比較の各要求は準備・会話・記憶に区分した割当を消費する。比較の状態・プロバイダー報告・口座の精算は別に確認し、Unknown は元の実行 ID のまま保存する。通常会計が推定精算した場合でも、v3 に報告欠測を記録して後続を開始しない。

固定ドライブの既存パス pin、排他ロック、新規ファイルと置換なし発行を共有する。比較中は永続化した開始マーカーと各試行の開始意図を保持し、保存を検証した終端でマーカーを解放する。先行試行の確認不能時に別の場所へ書き直す経路はない。公開列の SQLite 読み取りは同一トランザクションで固定境界内をページングし、最大4,096イベント、8 MiB。公開物は許可済み列と明示確認された定義を含む。内面・記憶・生プロンプト・資格メタデータを含める DTO は追加していない。

依存追加は0。Rust・React・Python の既存依存と Windows API を再利用し、ロックファイルとライセンス構成に差分はない。独立レビューは次工程。

## 未検証

実 WebView2 の操作、実電源断、実モデル・実API・707e・認証秘密・課金、実環境の100正常ターン、旧管理下 NR の正式試行、#222 の採点と実比較。製品の評価専用定義は承認した集合計画として保存する。編集途中のドラフトを再起動後に呼び出す機能は今回の運用に含まない。比較のロックを手動で開放する製品操作は未決。固定 Garden と既存観察および実研究のデータは、合成試験の入力に使用していない。

push、PR、マージ、マージ後回帰、専用 worktree の削除は独立レビュー前の今回の工程外。
