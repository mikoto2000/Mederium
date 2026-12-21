# Phase 4-A 比較実験のための基盤拡張

現在の進捗は [Phase 4 のロードマップ](ROADMAP.md#2026-12-22-時点の進行状況jst) に記録。以下の設計レビュー時点の進捗は履歴。

2026-12-13 JST。調査対象は作業開始時に取得した [origin/main の dc8f8acad91112cad385ab78940da63e0de2a8bf](https://github.com/mikoto2000/Mederium/tree/dc8f8acad91112cad385ab78940da63e0de2a8bf)。**設計調査は PASS 維持。利用者判断 D01〜D12 を維持。指定 HEAD の独立設計レビューは PARTIAL で、P4A-IR-01〜05 の文書対応を完了した。** Phase 4-A の正式完了は独立再レビュー待ち。4-B1 は個別の実装承認待ち。

## 結論

固定した同じ時点から一つの条件だけを変えて比較したい。現行の正規復元は履歴を保存するための機能で、研究者が作った長期記憶や能力の導入には使えない。通常の判断と判断訂正は同じ用途を持つので、通信の総数や用途名の検査だけでも比較条件を守れない。

**既存の Python の試行管理と Rust DEV worker を使い続ける**。次の3点を追加する設計方針を採用した。

1. 研究起点を正規履歴から分離し、製品アダプターが状態と変更を検査する。例えば経過386、記憶版3を与えても、試行の進捗は0から始め、過去の評価実行や整理実績を作らない。
2. 比較全体の予定を固定し、独立した子を直列に進める。公開入力には一度だけ適用された証拠を残す。判断、発言資格、抽選、元気、記憶、確定は既存の製品処理を通す。
3. 実際に送る内容、要求の理由、全子で共有する残枠、先行処理の終了を最終予約時に照合する。合成24分岐の例では全体で最大90生成。予定外要求は送信前に止める。

最初のマイルストーンは、合成データを用いた DEV 専用の ResearchSeed 導入（B1）と製品処理への接続（B2）。最大の不確実性は、製品の複数の読取り・再検証経路で正規実績を捏造せず、等価な製品判定が得られるか。B2 の技術検証後に保守性・規模・残りの費用対効果も評価し、4-C の着手には利用者判断を得る。[受入・中止条件と判断ゲート](ROADMAP.md)

## レビューの順路

|確認したいこと|資料|
|---|---|
|何を再利用し、研究で何が止まったか|[現行実装の棚卸し](CURRENT_STATE.md)・[引継ぎ6項目との突合、研究側の後続差分](REQUIREMENTS_GAP.md)|
|どこに実装するか。他製品でも成立するか|[3層の責務と机上検証](GENERALITY.md)・[既存経路への接続と復旧](ARCHITECTURE.md)|
|比較で同じものと変えるものは何か|[起点と分岐](INITIAL_STATE_AND_BRANCHING.md)・[固定入力・時計・乱数](SCENARIO_AND_REPRODUCIBILITY.md)|
|送信・精算・残存処理の境界はどこか|[用途と原因、最終予約](EXECUTION_POLICY.md)・[経路3案](TRANSPORT_OPTIONS.md)・[安全契約への影響](SAFETY_AND_ACCOUNTING.md)|
|事実と評価をどう照合するか|[成果物・来歴と評価連携](ARTIFACTS_AND_EVALUATION.md)・[今回の限定試験と後続の受入計画](TEST_PLAN.md)|
|どこまで先行するか|[利用者判断12項目](DECISIONS_REQUIRED.md)・[確定した MVP と開発順序](ROADMAP.md)・[既存作業と課題候補](ISSUE_PLAN.md)|

[独立レビュー5件の対応と再レビューの確認項目](INDEPENDENT_REVIEW_RESPONSE.md) · [利用者レビュー4件の対応記録](REVIEW_RESPONSE.md)

## 調査範囲と確度

- [Phase 0](../experiment-harness-phase0/README.md)、[1](../experiment-harness-phase1/README.md)、[2](../experiment-harness-phase2/README.md)、[3a](../experiment-harness-phase3a/README.md)、[固定版の契約](../experiment-harness-baseline/CONTRACTS.md)、[3a-R](../experiment-harness-phase3a-regression/README.md)、現行の製品仕様と容量設計を、実際の Rust・Python・SQLite 定義、テストコードと照合した。現行動作の判断は main を優先。提案中の型・操作・停止理由は既存 API ではない。
- [研究 PR #138](https://github.com/mikoto2000/Mederium/pull/138) の引継ぎ点 b200683 と、公開された独立経路の技術結果 248a2e1 を区別した。独立ランナーの通信、試験、結果採点は実施していない。研究側の完了を待たず、今回の拡張も研究側の必須条件にしない。
- 設計調査時の既存の限定 Python 試験14件は成功。新方式の結合、異種製品への適合、実環境の経路・価格上界・終了証拠は未実証。実サービス確認、実 LLM・実計数・有料送信は0件。変更は設計文書のみ。新規依存、製品要件・受入基準・改善台帳の変更なし。

## Phase 3 と旧 Baseline の保護

Phase 0〜2 完了、3a・3a-R 正式 PASS、3b-1 技術準備 PASS。3b-2 の技術判断は CONDITIONAL GO、**着手は HOLD、3c は NOT READY、3d は未着手**。[PR #141 の引継ぎ](https://github.com/mikoto2000/Mederium/blob/ceff75d148c02545506bc57ca293def3bc4916b4/docs/experiment-harness-phase3b/HANDOVER_PHASE3B2.md)と [Issue #143](https://github.com/mikoto2000/Mederium/issues/143) を維持する。

再開条件は 3e-3b の収束、整理プロンプト方針、Candidate 仕様と比較版、707e の資源見通し、利用者の明示指示。条件が揃っても自動再開しない。素材・送信・保存に関する既存判断を引き継ぎ、未承認定義は実行不可のまま。本提案を新たな再開条件に加えない。

固定対象は `mederium-old-memory-600-v1`。以下は保護対象を識別する指定値で、今回の再計測値ではない。

|対象|指定値|
|---|---|
|製品基線|d919e7740997135b3b6f77bb6822d9ea05bcd9c0|
|固定 Rust・Python|19b8bafe8d276dd7ed1d7c55fdde9351769bee60|
|worker SHA-256|2193f6bc87a4b4ff3323a1a779e35b2c282db0456c0f8e945235d4f1647c085d|
|compatibleBuild|17ed1961bbd7e1694404f9a93055ddcee94a39c6e88c751686feeb6ba40bfbcd|

固定物、保全索引、判断票、実験素材、試行・journal・checkpoint、独立レビュー原本は調査用 DB に使わない。固定版へは適用せず、再ビルド・再走・環境変更もしない。
