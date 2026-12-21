# Phase 3e-3b オフライン準備報告

## 2026-12-12 の結果

| 項目 | 結果 |
| --- | --- |
| v2 正式採用 | PASS。既存スキーマv1、換算表v1、v1済み住人の容量を保持 |
| PR #135 | PASS。マージ `a3a488153c78b207c810fa5dc9679b9a0a1484bd`。検証済みツリー `2465d97e3a85cd67f226e8e2b9bd9564850a742d` と一致 |
| Phase 3e-3a 合成SOUL | PASS。30素材を各3回、契約適合・容量確定・精算は各90/90 |
| Phase 3e-3b のオフライン準備 | PASS |
| 実SOUL評価／記憶整理パイロット | NOT RUN |
| 実行開始 | 承認と707e側の開始時確認を待つ |

正式採用時の詳細は [Phase 3e-3a の採用記録](../memory-traits-phase3e3a/ADOPTION.md) に記載した。モデルを横断した品質、実SOULの品質、容量換算数値の妥当性は未検証。

## オフライン試験

| 試験 | 結果 |
| --- | --- |
| 既存の Rust 入口での発動確認 | 両方式PASS。各新規DBで同じ160ターンを投影。Baselineは100ターン目に1–20、Candidateは114ターン目に1–58を選定。生成0件 |
| SYSTEM と素材の固定 | 両方式のプロンプト版・SYSTEMハッシュと、経験系列・背景・T14・容量記録の照合PASS |
| 既存フェイクプロバイダーの非推論と精算 | 両方式PASS。Responses の `reasoning.effort=none`、0・未報告・正値を分けて検証。正値での確定拒否と既存記憶の保持、精算を確認 |
| 採点と集計 | Python 4件PASS。固定素材、欠測の扱い、採点値、重複の検証 |
| 既存の Desktop ライブラリ回帰 | Baseline 233件、Candidate 246件 PASS。時間の長い既存Chatループバック試験は各1件を単独実行した分を含む。明示無視の22件／23件は別枠 |
| 文書と製品境界 | 文書リンク、製品境界、バックログ、書式、差分 PASS |
| 隔離 | Git 管理外の新規DBと方式別ビルドキャッシュを使用。一時テスト用モジュール宣言は両 worktree から除去 |

マニフェストの発動値を未登録の状態で最初に走らせて証跡を採り、発動値を固定して再試験した。フェイク経路の結果は製品の応答・精算契約を確認する証拠で、固定素材に対する実モデルの要約品質や2回目以降の運転結果は未計測。観察を生成する通常ループは実行していない。

## 成果物と未確認事項

[素材マニフェスト](https://github.com/mikoto2000/Mederium/blob/6faa2e7a27e4778f009d0f3d29f7ab1cfab3860f/verification/memory-comparison-phase3e3b/material-manifest.json)、[容量マニフェスト](https://github.com/mikoto2000/Mederium/blob/6faa2e7a27e4778f009d0f3d29f7ab1cfab3860f/verification/memory-comparison-phase3e3b/CAPACITY_MANIFEST.json)、[採点](SCORING.md)、[承認案](APPROVAL.md) を固定した。ネイティブ試験ログ、発動のJSON、回帰ログ、採点ログ、実SOUL候補の読み取り専用照合結果はローカルの `.workflow-state/memory-summary-ab-2026-12-11/p3e-3b-preflight-01/` に保存した。

本番データ、通常利用プロファイル、サーバー設定、確定済み住人の容量は変更なし。新しい実LLM通信、モデル一覧取得、707eへの疎通は0件。現行配備、開始時の競合と残存生成、両経路の使用可能な計数・予約契約は送信前に確認する。安全に開始できない場合に製品契約を変更したり、既存処理を停止したりしない。
