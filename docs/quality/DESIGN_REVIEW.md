# 企画改訂・基本設計レビュー記録

## 第2回レビュー・Phase 0 の最終自己レビュー（2026-11-28）

マージ後の追加照合でV05 probeが開始間隔の正本を誤解していた点を検出。後続PRでprobe/結果を正本の`max(前開始+180,前完了)`へ訂正しRed/Greenで確認。ARCHITECTURE/SIMULATION_RULESの確定仕様を変える修正ではない。最初の自己レビューで検出できなかった点も記録する。

追加5件を設計commit先行で対応し、[全結果](../verification/phase-0/SUMMARY.md)を確認。以下は自己レビューで外部承認ではない。以前の「今回未実施」は当時の履歴、現在は部分実測。

| 観点 | 所見・処理 |
|---|---|
| 企画/前14件/過剰設計 | 180/100/20、3crate、会計軸分離/新ID復旧/本人記憶/portableを維持。製品ひな形なし |
| 追加5件/状態/予算 | H08安全境界と人間intent、H09永続guard、債務A/B/C、無料0を明確化。旧pending適用文とevent公開文の矛盾を修正 |
| 記憶/異常復旧/情報分離 | scalar coverage/CAS/有限停止を実測、製品統合・品質はG4。元本文・旧hold保全 |
| キー/network/IPC | Windows dummy CRUD/loopback pin/WebView12項目PASS。全失敗/実TLS/LAN/race/releaseはG1/G3 |
| 可搬性/互換性/開始容易さ | 悪性archive/profile候補/サンプル入力測定、完全portableとUXはP5、実モデル品質未評価 |
| OS/依存/license | Windows最小probeのみ。glib問題を隠さずLinux gate、NOTICE未完、保守停止と脆弱性を区別 |
| 将来Web/テスト/整合/Phase1 | Web/WASM未着手。Red/Green・ID維持、checker拡張。ADR0012の条件付き移行、今回P1未開始 |

重大残件は操作gateを閉じた状態で記録。人間判断・未検証はSUMMARY G1〜G6/Q36〜40。PR/CIと最終main回帰は最終Git報告へ記録する。

日付: 2026-11-28。状態: 改訂依頼の文書作成/ローカルレビュー済み、PR/CI/mergeの実行状況は最終報告とGitで確認する。将来機能の実現性・アプリ動作の合格記録ではない。

## 確認した資料と差分

AGENTS/README/LICENSE、docs配下の全Markdown、HTML/CSS/JS、examplesとPNG全26枚を確認。前回の基本設計commit 9800ee0を保全して専用branchへ継承した。今回の提供方針は企画v0.4/ADR0009へ記録し、アーキテクチャ、データ/LLM/プロンプト/安全/異常/ZIP、シミュレーション詳細、UI/UX、試験/計画へ反映した。

変更文書一覧は本PRのfilesとdocs/READMEの索引を参照。AGENTS、README、docs/README、adr/README/0009、productのPROPOSAL/PRODUCT_PRINCIPLES/REQUIREMENTS/OPEN_ISSUES、design全7文書、simulationのSTATE_TRANSITIONS/EVENT_CATALOG/BUDGET_ACCOUNTING/MEMORY_MANAGEMENT、uiのUI_SPECIFICATION/UX_GUIDELINES/SCREEN_TRANSITIONS/wireframes README/HTML、qualityのACCEPTANCE_CRITERIA/REQUIREMENTS_TRACEABILITY/TEST_PLAN/本書、developmentのDESIGN_TASK/IMPLEMENTATION_PLAN/DEPENDENCY_POLICY/RELEASE_PLAN、verification/PHASE_0_PLANを対象とした。文書CIと標準ライブラリ検証scriptも追加。

変更した要求ID: NFR01/NFR02、追加AC14/AC15。R01〜R13/AC01〜AC13の既存行は不変。企画差分は将来Web/任意cloud同期/利用開始容易性と実行環境分離、キャッチコピー「壁になって推しを愛でる。」。MVPの3OS/Tauri/SQLite/OS store/BYOK/ローカル標準/独自アカウント不要/常駐運営serverなし/MITと180秒/100/20/最大1発話は維持。

## 設計レビュー結果

| 観点 | 発見/判断 | 結果・残件 |
|---|---|---|
| 境界とYAGNI | 3Crate、純粋domain/小さいengineとnative driver、UI service/adapter。Storage Provider registry/全依存WASM/分散lockを先取りしない | 採用方針を反映。具体portとWASM互換はV08/F01で評価 |
| 会計・記憶の正本 | DATA_MODELとLLMの業務説明を予算/記憶仕様へ集約 | 参照で一意化。Unknown/補充跨ぎ/段階圧縮の設計を維持、実測なし |
| portable復元 | SQLite内部dumpを契約にしない。確定checkpointと送信taskを分離、grant自動復活なし | ZIP再開で再送しない。多端末排他/合算は将来Q28 |
| UI/PNG | 会話中心の配置は保持、通常/高度設定とサンプルを詳細化 | 利用者指示でPNG再生成なし。旧コピー/旧導線の参考画像と明記、HTMLのみ新コピー |
| 依存/技術根拠 | 公式API/LICENSE/manifestの確認範囲と未確認を分離 | 一部取得失敗・採用版/推移license/OSはP0へ。未検証を採用済みにしない |
| 安全性 | S01〜09のMVP対策と試験を対応、S10〜13は将来評価へ分離 | 文書上の重大な未対処経路を残さない方針。実装監査/侵入試験は未実施 |
| 図表・要件 | architecture依存図、状態遷移図と表、UI遷移図を手動照合。15組の要求/AC、26画面、Q01〜30を追跡 | 図は概要、表が全遷移/境界の正本。Mermaidの外部rendererでの描画試験は未実施 |

未決推奨案はOPEN_ISSUES。Q23〜30はWeb/同期/開始導線/portableの技術判断、Q01〜22は既存設計からの継承。将来技術の未検証はMVPへ実装を追加する理由にしない。署名/OS/性能/モデル/API価格と全実機互換は未検証。

## 検証とGit運用

文書検証: `python scripts/check_docs.py`（リンク先・コードフェンス・表列・15組R/NFR/AC・26画面/PNG・30未決事項・9MVP検証/6将来検証・19成果物・コピー・ひな形なし）、`git diff --check`、既存R/AC行の差分不変、PNGバイナリ不変、変更範囲を確認する。ローカル実測: PASS（Markdown 56件、要求/AC 15組、画面/PNG 26件、Q 30件、V 9件/F 6件、19成果物）。git diff --checkもPASS。既存R/AC各13行とPNGはmain基点と比較して変更なし。

アプリのunit/integration/E2E/OS store/実sleep/実API/技術probe/署名/配布/侵入試験は全て未実施。通常テストの計画や公式API記載を実測成功として扱っていない。今回の文書整合に形式的Red/Greenは行わない。

Git基点main b50412a、前回設計9800ee0、改訂branch codex/platform-independent-design、worktree F:/project/mederium/.worktrees/platform-design。利用者が指定したprivate repository mikoto2000/Mederiumは当初空のため既存mainを登録し、改訂はPRで反映する。ブランチ保護/ruleset APIは契約上利用不可との403であり、規則回避はしない。最新PRのCI・レビュー・未解決指摘・merge可否を確認する。

非追跡の作業記録は共通Gitディレクトリの codex-workflows/platform-design/state.md（作業中の一時記録は.workspace内へ退避する場合がある）。merge後はmainで文書検査を実施し、PRに含まれたcleanな専用worktreeだけを通常削除する。前回設計worktreeも包含/clean/保存先を確認した場合のみ清掃する。

次に依頼すべき作業はPhase 0技術検証の開始。今回のmergeはTauriひな形・アプリ・WASM・Web/同期実装の許可ではない。

## 外部レビュー修正の検証

High7/Medium7を全件評価し設計上対応。詳細判定/対象/理由/試験/残余リスク/Phase0条件は上記対応記録。今回もP0/実API/アプリ試験未実施。文書検証は59 Markdown/26要求-AC対応/14指摘/35未決事項/12検証計画についてPASS、diff --checkもPASS。実測と再レビューの詳細は上記対応記録に保存。

## v0.6 改訂レビュー

[2026-11-29の改訂・検証記録](POST_ALPHA_DESIGN_REVIEW.md)に現状調査、採否、横断レビュー、安全性、テスト実績/未検証を集約する。旧記録を最新実績として上書きしない。
