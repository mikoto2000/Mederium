# Phase 4-B2-1 停止時の技術調査

基点は Phase 4-B1 正式完了コミット `b7ea914160cf0e02b151c187f5e4d7273d1bb54a`。B2-1 を実施し、B2-2 の着手前で停止する。単一の型付き読取り境界で始点を投影しても、現行 Native の開始・送信直前・確定を同じ正規契約で通す方法は確認できなかった。読取りだけを差し替えると、残高、時点の照合、確定済み実績の意味が食い違う。Phase 4-A の [B2 中止条件](../experiment-harness-phase4-design/ROADMAP.md) に従い、通常製品の処理には変更を加えない。

## 再利用できる処理と必要な接続

| 領域 | 既存処理と境界 | B2 で残る判断 |
| --- | --- | --- |
| 世界・場・参加、本人投影 | [scene の load_in](../../crates/mederium-desktop/src/generation2/scene.rs) は現在の所属、正規評価状態、元気の JOIN を使い、本人経験と長期本文を同じトランザクションで合成する。抽選対象は Native の source 検証も通す。 | 同じ型の Scene を得るだけでは参加資格と再検証を共有できない。研究起点の本人経験と開始後の経験を、異なる座標を区別したまま射影する境界が必要。 |
| プロンプト・判断・抽選・出力 | [エンジン](../../crates/mederium-engine/src/resource_turn.rs) の Turn と Context、[ワイヤ組立](../../crates/mederium-desktop/src/resource_payload.rs)、[Native runner](../../crates/mederium-desktop/src/resource_turn_runner.rs) の応答検証・固定の抽選方式を利用できる。 | 研究側で runner のループを書き直すと判断のやり直し、計数、発言資格、出力違反時の停止が乖離する。取引と応答根拠の受け渡しを先に設計する。 |
| 元気・回復・世界予算 | [元気のスキーマ](../../crates/mederium-desktop/schema/resources_0012.sql) は残高の外部キーを評価根拠に束縛し、評価を execution に束縛する。[制度上の負担・精算](../../crates/mederium-desktop/src/resource_ledger/energy.rs) と [回復](../../crates/mederium-desktop/src/resource_ledger/care.rs) はその残高に対して更新する。Native は判断の後に残高を読み直す。 | 研究指定の残高を同じ表へ入れるには正規評価を要求する。評価根拠を捏造せず経過後の残高と使用根拠を扱える、専用の取引境界が必要。 |
| 送信と確定 | [source_in と再検証](../../crates/mederium-desktop/src/resource_binding.rs) は正規の評価・接続元状態を複数箇所で見る。[begin_turn／normal_commit_in](../../crates/mederium-desktop/src/generation2/turns.rs) は scene の指紋を再検査し、決定・発話の execution と結果・利用量等の精算証拠を検査したうえで公開イベント・本人経験・行動・正常結果を同じ取引で確定する。 | 試験専用であっても、不足している証拠を正常な製品実績として入力する方針は採れない。開始と確定の両方で利用できる境界を切り出す設計が必要。 |
| H1 整理要否と H1 実行 | [active_memory_in](../../crates/mederium-desktop/src/memory/commit.rs) は実ターン・本人イベントを照会し、[記憶スキーマ](../../crates/mederium-desktop/schema/resources_0015.sql) は本文の出典を整理 job に束縛する。 | 起点の来歴付き本文・経験を、開始後の物理ターンと混同せずに既存の容量／整理要否へ供給する境界が必要。一般の研究 H1 実行は対象外。 |

小さく検証できる仮説は、研究起点と正規根拠を表す型を共通ドメインの手前に置き、まず本人投影と H1 要否の純粋な入力を抽出すること。その後も送信直前と確定に同じ由来を渡せるか別途調べる必要がある。現在の DTO を Scene に変換するだけのテストでは、連続 Native ターンの成立、予算処理、正規の確定との等価性は証明できない。

## Characterization と到達範囲

[通常製品の統合試験](../../crates/mederium-desktop/tests/generation2_turn.rs) に、同じ世界条件と在席した2住人のもとで、既存の正規評価処理を行う人数を0・1・2人としたケースを追加する。未評価だけなら `GateClosed`、混在では評価済みだけが判断対象になり、全員評価済みなら両方が対象となることを固定する。準備で評価・元気・execution の追加、ターン・記憶整理 job の作成がないことも照合する。テストの SQL 初期化は合成の通常製品 DB の範囲で、研究状態を正規 DB に投入しない。

検証コマンドは `cargo +1.99.1 test --offline --locked -p mederium-desktop --test generation2_turn`。Windows debug では #171 の既存手順に従い `RUST_MIN_STACK=8388608` を使用する。9件成功（新規 characterization 1件を含む）。`mederium-engine` は11件成功。既存契約を固定する characterization のコミットは `1f78b83`。B2-2 以降の製品差分を見送ったため、その実装に対する Red／Green／Refactor は行っていない。

研究容器、通常／DEV 入口、B1 の版・digest・試行 ID・receipt・IR-06 観測、H1 製品処理にはコード差分なし。既存の安全契約と長時間回帰の根拠は [B1 統合記録](../experiment-harness-phase4-b1/POST_MERGE_REGRESSION.md) と [正式完了記録](https://github.com/mikoto2000/Mederium/pull/152#issuecomment-7836133617) に限って再利用する。研究側の複数ターン、等価性・許容差分、変更後の全長時間回帰は未実証。GitHub CI、物理電源断、実サービス試験はこの判定の証拠に含まれない。

技術判定 **PARTIAL**。B2 実装の独立受入レビューに対して **NOT READY**。ドラフトは停止根拠と characterization のレビュー用。Phase 3b-2 以降 HOLD、Phase 3c NOT READY。4-C は未着手。
