# PR #217 独立設計レビュー指摘への対応

2026-12-23 JST。対象は [PR #217](https://github.com/mikoto2000/Mederium/pull/217) のレビュー済み `9f065b21ffe8006ab3c569edf55694ea5adad4a7` と設計基点 `fa1d93cb424e2554ba7062f742f33ae87b6c6604`。レビュー原本 `OPTION_C_INDEPENDENT_DESIGN_REVIEW.md` を独立レビュー worktree から読み、SHA-256 `92af4f8700a7c09751b1f776d76c6c23110d77f5b3482a9f4bca1db18cbb209d` を照合した。既存の設計 worktree とブランチを使用し、レビュー原本と証跡を変更していない。

開始時の公開 HEAD は指定 SHA と一致。公開 main `07089c5f80c86d7ed4d85a0d710673f90a7af2ce` は独立レビュー開始時と同じ。設計基点からの main 差分は改善台帳、#116 の観察ノート、発話判断サーベイの3文書。製品・実験実装、テスト、Actions に差分なし。#146 の追加記録と #116・#221・#222 の用途は開発順と引継ぎに反映した。#148 は正式B2条件を維持したままオープン。[公開 main の差分](https://github.com/mikoto2000/Mederium/compare/fa1d93cb424e2554ba7062f742f33ae87b6c6604...07089c5f80c86d7ed4d85a0d710673f90a7af2ce) · [用途追加の記録](https://github.com/mikoto2000/Mederium/issues/146#issuecomment-7989908836)

## 指摘別の対応

| 指摘・重要度 | 技術的根拠 | 今回の文書対応と受入条件 | 後続・独立再レビューの確認 |
| --- | --- | --- | --- |
| OC-IR-01 High | `preflight/restore_child` は親と宛先単位。既存の資源排他と `Ledger::available_for` の最終予約は比較枠の二重作成・次子起動を一括制御しない。 | [DESIGN](DESIGN.md#手動-aa-の実行者と保証境界) と [ACCEPTANCE](ACCEPTANCE.md#段階別の判定と証拠) の 02・03・11。単一担当が先に枠と宛先を付与し、親不変、独立試行、停止、終了・usage・精算・資源解放を別々に照合して次子へ。不明なら作成・起動前に停止。 | 今回は保証主体と手順の定義まで。現行拒否と手動証拠を再レビューし、後続で同じ枠の別宛先二重作成、異常・再起動、先行子未解決の次子拒否を機械的に試験する。 |
| OC-IR-02 High | 管理側で gitSha は `d5d8dc4` 固定。対応表の版・実体 SHA・build・target と feature が信頼の入口。 | [CURRENT_STATE](CURRENT_STATE.md#固定版-aa-に入る前の照合) と受入01・着手段階。保守担当から独立対応表と安全に保管された実体・承認記録を受け取り、別にハッシュ・契約を照合。未確認なので NOT READY。 | 同名 exe があることは確認したが、その承認済みの組は未特定。再レビューでは不足・中止条件を確認。実体と表の提示・照合、運転者・予算・実験の個別承認は A/A 着手前に別途行う。 |
| OC-IR-03 Medium | `budgetStatus` は trial の totals。通常 report で履歴投影・本人可視性・実ワイヤ SHA の全情報を得られない。 | [DESIGN](DESIGN.md#予算と停止の不変条件) と受入05・07・08・12。静止境界で全参加 trial の証跡を同一台帳に照合して合算し、最終予約と区別。通常観測、合成特性計測、未観測を分け、欠測や再計上で中止。 | 再レビューでは対象 trial の完全性、held/spent、継承事実、取得できる情報の境界を確認。枠競合・入力 SHA・本人投影は後続で根拠を増やす。 |
| OC-IR-04 Medium | 最新管理 worker と正規単一試行は共通。二子 fork・分岐後切替は案C固有。収集拒否は fork に適用される。 | [ROADMAP](ROADMAP.md#採用した優先順序と依存関係)、受入段階、[USE_CASES](USE_CASES.md#fresh-起点の評価に引き継ぐこと)。最新版単一 Fresh までを共通受入、#221 は非分岐の許諾付き採取、#222 の実験は #221 の必要機能受入後。 | 共通作業は一度だけ計上し、最新版の二子や限定A/Bを #221 の依存に加えていないことを再レビュー。#222 の評価設計は別承認後に並行可能。 |
| OC-IR-05 Low | 通常 fork の `comparable_plan` と `check_grants` は後続 grant 等の再発行を許し、入力JSON全体の同一性を要求しない。 | [CURRENT_STATE](CURRENT_STATE.md#分岐と進行)、DESIGN の手動 A/A、受入04。実効条件と子別に変える識別子・権利を区別。既存 fork の拒否と比較用の厳密な期待計画を維持。 | 再レビューで例外の範囲を照合。候補外の変更を拒否する A/B の正負例は実装承認後。 |

全5件は**文書対応済み**。独立側の CLOSED 判断、設計の正式完了、実行機構の受入は未実施。次回レビューでは、手動の証拠で受け入れる範囲、既存の拒否、後続の強制、固定 worker の未確認、非分岐採取と分岐採取の違い、正式ゲート維持を重点確認する。

## 検証範囲

`python -B -X utf8 scripts/check_docs.py`（Markdown 366件）、`python -B -X utf8 scripts/check_product.py`、`git diff --check fa1d93c..HEAD` は成功。変更対象文書の参照153件・見出し19件・受入14項目を照合。関連 GitHub の固定 SHA と参照対象は API で確認した。`python -B -X utf8 -m unittest -v scripts.tests.test_experiment_campaign scripts.tests.test_experiment_fork_preflight.ForkPreflightTests` は15件成功（exit 0）。GitHub CI の成功実績は確認していない。長時間 Native／Python、IR-06 は今回の差分が Markdown のみで実行コードを変えないため、独立レビューの過去証跡を参照する。対象は #214 `99e8b2d5c8547ba542eda017ff5aa72fda52a879` の Native 600・IR-06 と #152 `eb24272adb0686f24ce2fc9fb1e01ecd37ca2ab3` の Python 2系統。同一 checkpoint の二子、最新 Native の再受入、実環境の証明には使用しない。[B1 統合回帰](../experiment-harness-phase4-b1/POST_MERGE_REGRESSION.md) · [保全台帳](../experiment-harness-phase4-b2/ARTIFACT_INDEX.md)

利用者判断は、独立再レビュー後の設計承認・統合、固定版実体と対応表の所在・承認の提示、A/Aの個別許可。固定組が得られない場合の代替順序も別判断。案B凍結、Phase 4-B2 未完了・HOLD と正式受入条件、4-C 以降未承認、3b-2 以降 HOLD、3c NOT READY を維持する。
