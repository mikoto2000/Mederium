# DEV と通常製品の通信試験

[Issue #139](https://github.com/mikoto2000/Mederium/issues/139) と [IMP-079](../product/IMPROVEMENT_BACKLOG.md#imp-079) の受け入れ記録。製品の要件 ID と受け入れ条件の採番は変更しない。

## 再現

Windows で main `1d47fb7` の `experiment-dev` 付きライブラリ試験を実行した。全体を90秒で打ち切った後、待機していた1件を再現時だけ分離すると、264成功・14失敗・16既存の `ignored` だった。

| 件数 | 失敗箇所 | 原因 |
| --- | --- | --- |
| 8 | `transport::tests` の HTTP ソケット試験 | DEV が実験予約のないソケットを拒否し、通常製品用の応答・ヘッダー証跡のアサーションに到達しなかった |
| 4 | `registration_contracts::compatible_http` | DEV ゲートが評価・復旧・判断補正で使う通常製品用ソケットを拒否した |
| 1 | モデル一覧の GET 成功試験 | DEV が GET を拒否し、サーバーの受信通知が届かなかった |
| 1 | C5 の隔離 DB とメモリ DB の比較 | 両 DB の fixture に、Native 開始に必要な暫定記憶容量がなかった |
| 1 | モデル一覧の失敗・再送禁止試験 | DEV の GET 拒否後に、リスナーが接続を無期限に待った |

モデル一覧に期限を追加した直後は、DEV の既存の拒否を `Admission(GateClosed)` まで表示して2件とも5.21秒で終了した。

## 試験構成

Windows x64、Rust 1.99.1。DEV の署名付きループバック HTTPS には PATH 上の Python と OpenSSL が必要。Tauri 構成は先に `npm ci --ignore-scripts` と `npm run build` を実行する。

| 構成 | コマンド | 検証内容 |
| --- | --- | --- |
| 通常製品 | `cargo +1.99.1 test --workspace --locked` | 実ループバック HTTP のリクエスト行・ヘッダー・タイムアウト、モデル一覧 GET 成功、通常の登録・復旧・判断補正 |
| 通常 Tauri | `cargo +1.99.1 test -p mederium-desktop --lib --features desktop-shell,custom-protocol,tauri/test --locked` | 通常製品の試験に加え、実コマンド登録をモックランタイムで検証 |
| DEV 全ライブラリ | `cargo +1.99.1 test --locked -p mederium-desktop --features experiment-dev --lib` | Fake の互換応答・認可・精算、未予約の4エンドポイントの無通信、署名・最終予約付き HTTPS の許可と拒否、切断・タイムアウト・保留の証跡 |
| DEV Native パイプ | `cargo +1.99.1 test --locked -p mederium-desktop --features experiment-dev --test experiment_worker` | 別プロセスのワーカー、合成データ、予約・チェックポイント・再開 |

DEV 2構成は実行前に PowerShell で `$env:RUST_MIN_STACK = '8388608'` を設定する。全ライブラリ実行は `--skip` や名前フィルターなし。通常製品として許可された GET の受信・成功は通常構成で実行し、DEV では実際に GET を拒否して永続化される `Unsent`、ソケット未接続、同一 ID の再送拒否を検証する。HTTP のリクエスト行とヘッダーは通常製品の実ソケットで検査する。DEV の互換生成 fixture は同じ入力検査と応答を RawWire に接続し、署名と最終予約が必要な実ソケットの契約は DEV 専用の HTTPS fixture が検査する。

既存の `#[ignore]` が付いた環境依存試験は各構成の既定どおり任意実行。対象は OS キーストア、Windows 実機ネットワーク・電源通知、固定 localhost TLS、明示許可の実 API 実験、親試験が起動する環境変数プローブ。本対応による `#[ignore]` の追加はない。

[Product Foundation](../../.github/workflows/product.yml) は通常 workspace、DEV Native パイプ、通常 Tauri を維持し、容量表だけに絞っていた DEV ライブラリ工程を全試験へ拡張する。[ローカル標準 CI](../../scripts/local_ci.ps1) の通常構成に加え、上記 DEV 2コマンドでこの変更範囲を検証する。

## ローカル検証

| 構成 | 結果 |
| --- | --- |
| 通常製品の Rust workspace | 491成功、23既存 `ignored` |
| 通常 Tauri ライブラリ | 253成功、23既存 `ignored` |
| DEV 全ライブラリ | 278成功、16既存 `ignored`、フィルター0件 |
| DEV Native パイプ | 15成功 |
| DEV 定義・観測・合成 HTTPS の Python 契約 | 9成功 |
| Windows 通常バイナリと DEV ワーカーの識別子検査 | 合格 |
| フロントエンド単体と Chromium UI 回帰 | 52成功、18画面ケース成功 |
| 文書、台帳、製品境界、Rust 整形 | 合格。台帳検査器12件も成功 |

GitHub Actions の Product Foundation と Documentation は手動無効のため、対象の Windows 構成と文書をローカルで検証した。通常 Rust と通常 Tauri の両方で既存の500ターン試験が成功し、DEV の RawWire でも同じ試験が成功した。

## 境界レビュー

変更は Rust のテスト用コードと検証工程に限定した。実装の承認・予約照合・送信直前検査・資格情報や Unknown の扱いは差分に含まれない。DEV fixture の合成応答経路は実ソケットが開かれれば失敗する。通常の受信 fixture は accept から応答まで5秒の期限を持つ。互換応答のサーバーは停止通知または送信側の drop で accept を終了し、個々の受信と応答にも5秒の期限を設けた。期限を過ぎた Future の drop が接続を閉じる。依存関係の追加なし。実 LLM・有料 API の呼び出しは0件。
