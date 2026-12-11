# 全体構成と責務

採用する構成。通常シェル・C5・実験 worker は同じ Native 実行経路に合流する。Python CLI が製品に共通の進行管理とアダプターの呼び出しを担う。専用 Rust worker とは継承した標準入出力の JSON Lines で通信する。初期は listener を追加しない。

| 層 | 配置する責務 |
|---|---|
| 製品共通処理 | domain/engine のターン・抽選・元気・情報境界、ResourceDriver/NativeCycle の進行、ResourceGateway の通信と検証、G2 の記憶・会計・永続化・復旧。Tauri や実験定義は依存先に入れない |
| DEV Rust worker | `experiment-dev` の専用 bin（仮名）。起動時に隔離 root/ロック/キーを束縛し、既存 backend を構成。進行境界、異常の安全分類、最終 dispatch の利用上限強制、状態・観測・完全 checkpoint を継承パイプへ提供 |
| Mederium アダプター | 正常ターン、住人、経路・モデル束縛、設定の取り込み、切替差分、ターン/記憶イベントへの変換。製品で許される操作と必要な承認手順を解釈 |
| 外部ハーネス | 実験定義の検証・凍結、単一 owner、子プロセス、進行 journal、予算方針、サーバー使用権、イベント収集、成果物検証、評価器実行 |
| Mederium 評価器 | 保存済み会話・行動・記憶から品質資料と評点を作る。推論・製品状態への書込み権限を持たない |

**製品経路の共有。** Tauri の setup から純粋な Native 組立を必要な分だけ抽出し、通常・DEV から同じ driver/gateway を呼ぶ。renderer の状態、通常 IPC、SQL の裏書きから制御しない。既存の WebView 専用安全策には触れず、ヘッドレスでは同等の資格情報・経路・owner の前提を Native 側で成立させる。実験 feature と通常 `app-shell`、Memory Inspector の誤同梱を build/test で拒否する。C5 観測を headless へ再利用する場合はその計測部と Tauri shell の feature の結合だけを切る。機能選択とコンパイラ最適化に追加の分離は不要。通常配布の検査対象はコマンド・capability・UI asset・writer・環境変数・文字列マーカーを含む。[現行 manifest](../../crates/mederium-desktop/Cargo.toml)・[現行バイナリ検査](../../scripts/check_resource_diagnostic_binary.py)

**言語。** Rust は同一プロセスの gate/会計と型付き保存境界に適し、外部 CLI は既存の Python 分析・標準ライブラリの subprocess、JSON、SQLite との親和性が高い。TypeScript は製品 UI を共有する利点が薄く、PowerShell は Windows の起動や補助操作に絞る。全 Rust は単一配布が必要になった段階で検討する。Phase 2 は既存 repo に小さな Python CLI と Mederium アダプターを置く。外部依存は必要性とライセンスを導入時に確認し、初期は標準ライブラリを優先する。

**一試行の経路。** ハーネスが設定・許可・資源を確認 → 製品アダプターが型付き要求を作成 → 子 worker が正本を操作 → ハーネスが receipt/cursor/manifest を検証 → オフライン評価器に必要な範囲だけ渡す。run 条件や評価結果から Native 実行へ逆に命令を作る経路は設けない。[操作契約](CONTROL_INTERFACE.md)・[観測契約](OBSERVABILITY.md)

**予算と拡張。** G2 は既存の会計正本。CLI は有限の許可・資源条件・安全に確定した失敗に対する方針を管理し、DEV worker は dispatch を強制する。追加の予算記録は試行横断の有限枠を保持する。将来の判断待ちは製品別 capability として扱い、製品横断の共通化は2製品目の適用後に判断する。 [安全性](SECURITY_AND_ISOLATION.md)・[操作契約](CONTROL_INTERFACE.md)
