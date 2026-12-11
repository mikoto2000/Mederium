# Phase 0 設計レビュー対応

| 指摘 | 対応方針 | 主な変更資料 | 設計反映結果 | 実装予定 | 残課題 |
|---|---|---|---|---|---|
| R1 | 製品の安全判定を先に適用し、安全に確定した失敗だけを実験方針で扱う | [操作](CONTROL_INTERFACE.md)・[実験定義](EXPERIMENT_DEFINITION.md) | 初回は最初の異常で停止。継続・連続/累積閾値を定義。失敗の記録、正常ターン計数、再送禁止を維持 | 1b の安全分類・境界、2a の方針 | Fake で分類、到達境界、再起動時の閾値を検証 |
| R2 | 製品会計を再利用し、実験側は有限の利用許可と費用上界だけを追加 | [安全性](SECURITY_AND_ISOLATION.md)・[構成](ARCHITECTURE.md) | dispatch で強制、未確定の保留と復元時の照合、汎用会計の対象外を明記 | 2b | 予約の永続化と障害回復の詳細、対象経路の上界と価格証拠 |
| R3 | 目的別の3モードと予約の相互保護 | [安全性](SECURITY_AND_ISOLATION.md)・[実験定義](EXPERIMENT_DEFINITION.md)・[観測](OBSERVABILITY.md) | 監視付き共有の観測・欠損方針、条件の明示、暗黙の降格禁止を定義。既存30件評価の方針を維持 | 2b、3 で個別承認 | 監視能力、排他を保証できる資源、共有権利の実機確認 |
| R4 | 時系列用の観測 snapshot と復元用の完全 checkpoint を分離 | [観測](OBSERVABILITY.md)・[操作](CONTROL_INTERFACE.md)・[実験定義](EXPERIMENT_DEFINITION.md) | 確定境界で25正常ターンごとに採取する例、記憶整理前後・切替前後。完全 checkpoint は500/600、journal は中断復旧 | 1c、2a で採取条件の解釈 | 無停止取得の負荷、欠測と適合性、復元手順を Fake で検証 |
| R5 | 外部判断待ちを拡張可能な製品能力として定義 | [操作](CONTROL_INTERFACE.md)・[再利用](REUSE_STRATEGY.md) | `AwaitingDecision` を障害停止から分け、要求と選択を状態版に束縛。初期 Mederium 範囲から除外 | 5 で仕様に照らし検討 | 2製品目の実際の判断境界と介入権限の確認 |

設計の決定と適用時期は[利用者判断](DECISIONS_REQUIRED.md)、各段階の完了条件は[ロードマップ](ROADMAP.md)に記録した。
