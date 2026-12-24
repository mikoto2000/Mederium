# 案C 設計レビュー資料

2026-12-22 JST。対象は [Mederium の main fa1d93cb424e2554ba7062f742f33ae87b6c6604](https://github.com/mikoto2000/Mederium/commit/fa1d93cb424e2554ba7062f742f33ae87b6c6604)。作業開始時の取得結果は [#215](https://github.com/mikoto2000/Mederium/pull/215) の案B凍結・引継ぎ点と一致。専用ブランチ `codex/experiment-harness-phase4-option-c-design`。対象は調査・要求整理・基本設計・受入案まで。**PR #217 は main に統合済み。現行機能調査・要求整理・基本設計は正式完了**。2026-12-23 JST の差分調査・対応根拠は[指摘対応表](INDEPENDENT_REVIEW_RESPONSE.md)を参照。

## 提案の要点

正規の隔離実験で Native が正常2ターンを確定した時点を、二つの短い運転の共通起点にする。親はそのまま残す。子を1本ずつ、累計4ターンまで進める。各子で新たに確定する2ターンと、その前後の状態・会計を比べる。

- **固定版の判断**　承認済み実体・SHA・独立対応表の組が未確認のため、固定版の手動 A/A は未実施・延期。固定版での単一子の既存証跡と二子の受入条件を保全する。
- **版の制約**　固定版 `d5d8dc4` の承認済み実体と独立対応表は未確認。A/A 着手準備は NOT READY。最新版は正規 Fresh の単一試行までを共通再受入し、同一 checkpoint の二子は案C固有で後続に検証する。
- **優先順序**　設計統合済み。最新 Native の単一 Fresh 共通再受入 → #221 → #222 → 案C固有の最新二子・限定 A/B。各着手は個別承認。旧固定版の再開は別途判断する。[利用者判断と引継ぎ](PRIORITY_DECISION.md)
- **工数**　既存機能による A/A と手順整備だけなら1〜2人日。最新 Native の再受入と限定 A/B を含む場合は合計5〜10人日。詳細は[再見積もり](ROADMAP.md#工数の再見積もり)を参照。
- **中止条件**　互換性、所有権、未確定使用量、外部の処理終了、承認範囲、資料の完全性を証明できなければ次の子を開始しない。本文付き fork、実モデルの品質評価、任意記憶からの実行は範囲外。

|レビューで確認する問い|資料|
|---|---|
|どこまで既に動き、何が拒否されるか|[現行機能と要求の対応表](CURRENT_STATE.md)|
|600ターン計画や研究 #138 のどの問いに答えられるか|[UC-01〜09 と評価資料](USE_CASES.md)|
|変更をどこに限定し、何を同一と扱うか|[推奨設計、運転手順、会計・復旧、汎用性](DESIGN.md)|
|どう成功と拒否を確かめるか|[14項目の受入表と段階別試験](ACCEPTANCE.md)|
|どこで終了でき、何を別途決めるか|[計画3案、工数、Issue 候補、判断12項目](ROADMAP.md)|

特に、[管理下で認める版](CURRENT_STATE.md#調査版と実行できる版)、[変更可能な条件](DESIGN.md#条件表と許可差分)、[残存処理を理由とする中止](DESIGN.md#予算と停止の不変条件)、[既存計画との関係](ROADMAP.md#正式計画との関係)を独立レビューの重点とする。

## 位置付けと提出判定

[案Bの保全台帳](../experiment-harness-phase4-b2/ARTIFACT_INDEX.md)・[引継ぎ](../experiment-harness-phase4-b2/OPTION_C_HANDOFF.md) と [正式ロードマップ](../experiment-harness-phase4-design/ROADMAP.md) の記録を維持する。Phase 4-A・4-B1 正式完了。案Bは技術 PARTIAL で凍結、4-B2 は未完了・HOLD。正式受入条件と B2 後の利用者判断を維持する。案Cは正規状態を使う選択肢。既存の比較制御段階 Phase 4-C 以降の実装は未承認。Phase 3b-2 以降 HOLD、3c NOT READY。

| 対象 | 状態 |
| --- | --- |
| 独立設計レビュー | 前回 PARTIAL。5指摘に文書対応し、CLOSED 判定は独立再レビュー待ち。 |
| 手動 A/A と後続実装の保証範囲 | 設計上分離。運転担当の照合と機械的な拒否を別項目で判定する。 |
| 固定版の事前照合・A/A着手 | 実体照合 NOT VERIFIED、準備 NOT READY、未実施・延期。 |
| 独立再レビュー・正式統合 | PASS、OC-IR-01〜05 は設計上 CLOSED。PR #217 統合済み。 |
| 最新 Native、#221・#222 | 再受入・実装とも未着手。個別の承認・受入を待つ。 |

## 変更・検査の境界

変更は Markdown のみ。製品要件 R、AC、ADR、IMP、旧 Baseline、研究 PR、試作コードの変更なし。新規依存・ライセンス変更なし。セキュリティ上は、起点の偽装、親や兄弟の権限流用、台帳の巻戻し、未解決での次子開始、研究状態の混入、本文の過剰保存を検討し、[受入表](ACCEPTANCE.md) に拒否条件を置いた。実装の安全性審査は今後の工程。

既存オフライン試験 `python -B -m unittest scripts.tests.test_experiment_campaign scripts.tests.test_experiment_fork_preflight.ForkPreflightTests` は15件成功。合成制御と managed 事前検査が対象。新機能の実装・試験作成、worker ビルド、Native 600 再走、実利用、計数・モデル一覧・推論サービスへの接続は行っていない。文書・参照・製品境界と差分の最終検査結果は提出 PR に記録する。
