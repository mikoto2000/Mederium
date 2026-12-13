# 関連作業と課題の分割案

2026-12-13 の GitHub の状態と調査対象 main の[改善台帳](../product/IMPROVEMENT_BACKLOG.md)を分けて記録する。以下の見出しは登録候補。起票、採番、採否・状態の更新、実装開始はいずれも行わない。

## 既存作業で扱うもの

|参照・状態|引き継ぐ範囲と境界|
|---|---|
|[PR #123](https://github.com/mikoto2000/Mederium/pull/123) 54f6181、[#133](https://github.com/mikoto2000/Mederium/pull/133) 77195db、[#134](https://github.com/mikoto2000/Mederium/pull/134) f5844db、マージ済み|既存 CLI、制約、600ターン計画、E1〜4・F01〜04 は再実装しない。旧版の復元可否と現行製品の受理範囲は別管理|
|[#132](https://github.com/mikoto2000/Mederium/pull/132) 4fffb0f、[#135](https://github.com/mikoto2000/Mederium/pull/135) ff5ab4b、[#137](https://github.com/mikoto2000/Mederium/pull/137) 744f2ee、マージ済み|容量、評価版、AR-01〜03 を現行制約とする。研究による初期値と製品による評価の区別が追加点|
|[#144](https://github.com/mikoto2000/Mederium/pull/144) マージ済み|現行の Responses 能力・利用量の照合を使う。互換先の実機確認、DEV の平文経路許可にはならない|
|[Issue #139](https://github.com/mikoto2000/Mederium/issues/139) closed、IMP-079 採用・完了、[PR #142](https://github.com/mikoto2000/Mederium/pull/142) マージ済み、[登録 PR #140](https://github.com/mikoto2000/Mederium/pull/140) は Draft|[通常版と DEV fixture の分離・有限待ち](../experiment-harness-phase3a-regression/DEV_FIXTURE_TESTS.md)を PR #142 から取り込み済み。最新 main dc8f8ac に #142 のマージ点 cf81bdc が含まれる。IMP-079 の採用・完了記録と DEV 検証手順を、[受信待ち・通信制御](../../crates/mederium-desktop/src/transport.rs)および[テスト補助](../../crates/mederium-desktop/tests/support/resource_c5.rs)と照合した。#140 の完了は依存条件に含めない。後続の通信回帰に既存構成を利用する|
|[Issue #102](https://github.com/mikoto2000/Mederium/issues/102) closed、IMP-072 採用・完了|R40 / AC118 の補正処理は存続。研究試行の後続送信を拒否する差分に限定|
|[#109](https://github.com/mikoto2000/Mederium/issues/109) closed、IMP-073 採用・検証中、[#116](https://github.com/mikoto2000/Mederium/issues/116) open|R23 / AC55 の評価や長期体験の調査は個別の製品・評価課題。Issue 終了を検証完了と読み替えない|
|[#130](https://github.com/mikoto2000/Mederium/issues/130) open、IMP-077 未決定|他 OS の秘密保管は別課題。研究入口を通常版へ追加する理由にしない|
|[PR #138](https://github.com/mikoto2000/Mederium/pull/138) Draft、[PR #141](https://github.com/mikoto2000/Mederium/pull/141) Draft、[Issue #143](https://github.com/mikoto2000/Mederium/issues/143) open|研究独立ランナーと旧 Baseline の保留は独立して維持。終了条件や担当を今回の設計へ移さない|

表の短い SHA は PR の head。main 上のマージ点とは区別する。

## 設計レビュー後の分割候補

|区分|登録するなら何を一単位とするか|閉じるための証拠|
|---|---|---|
|全体追跡 Issue|D01〜D12、マイルストーン、各子課題、別途判断、独立レビューを索引化|各段階の承認・受入・残件のリンクが揃う|
|内部 4-B1|型、隔離、来歴・原子的導入、永続形式と段階別実行拒否|異常終了時の隔離、原本保全、正規実績0、最新通常版・対象旧版と旧 DEV 操作の拒否|
|内部 4-B2|製品の既存ドメイン処理へ接続|等価状態の試験、読取り境界と通常版の影響一覧|
|B2 後の利用者判断|B2 の技術証跡、実績と残見積もり、保守性・価値を追跡 Issue 内の専用項目で記録|GO／CONDITIONAL GO／HOLD／NO GO と根拠を記録。4-C の着手承認を別に記録|
|新規 4-C|比較集合・型付き分岐。固定入力の適用と時計・抽選の再開を別レビュー|共通射影一致、子の独立、再起動後も適用一回|
|既存制御の拡張 4-D|原因・親の凍結と用途別予約を一対で審査|禁止経路0、上限競合、停止直列化、保留維持|
|既存制御の拡張 4-F 基本|発行元の完了証拠と比較全体の停止|方式に応じた要求相関・排他観測・契約の検証、欠測時の停止・保留と独立した解放検査|
|既存採取の拡張 4-G 基本|起点、適用、実際の増分、欠測と集計の受渡し|予定集合・元出典・集計の独立照合と漏洩の負例|
|新規 4-H|合成24分岐と非 Mederium の適合試験|[統合受入](TEST_PLAN.md)の予定・実績・未実行の一致|
|別途判断 4-E、F 実環境向け、G 評価拡張|管理下の経路ごとの適合、提供元別監視、追加保全・匿名化は分割|個々の信頼モデル、適用条件、保持権限、明示的な利用不可条件|

独立設計レビュー後、全体追跡と B1・B2 を開発管理の候補とする。C・D・F 基本・G 基本・H は後続の内部課題。4-E、実環境向け F、評価拡張 G は必要時に別途判断する。追跡の登録と実装着手承認を分ける。

ResearchSeed、比較制御、用途別予約、終了証拠、成果物連携は実験基盤の内部開発課題。通常利用の記憶容量・整理品質・可視性・接続・UI・回復等に独立の製品要件や不具合を発見した場合は、既存 R/AC と IMP の重複を確認して製品改善の候補にする。今回、新たな製品 IMP の採用・採番対象は設けない。

H/R/M の記憶作成、特定の問い・採点票・正解、24分岐という設定値、研究での実送信手順は研究側に留める。共通化候補は[移行時の照合条件](REQUIREMENTS_GAP.md)の範囲。既存 Phase 4 の盲検・反復と小規模縮小、Phase 5 の第二製品、Phase 6 の共通化・移植判断を重複起票しない。
