# 実験ハーネス Phase 2

Phase 2a は標準ライブラリだけの Python CLI と Mederium アダプター。Phase 2b は有限許可・外部予算・推論資源の送信制御を扱う。対象は Windows x64 の実験専用 worker。製品の実験データ、G2 の利用量と口座精算は従来の Rust 経路が管理する。

| フェーズ | 判定 | 記録 |
|---|---|---|
| 2a | PASS | [操作と保全](PHASE_2A.md)、[検証](VERIFICATION.md) |
| 2b-1 | PASS | [実 HTTPS の最終送信](REAL_TRANSPORT.md) と [料金契約](BUDGET_AND_SETTLEMENT.md) |
| 2b-2 | PASS | [資源の取得・失効・解放](JOURNAL_AND_RECOVERY.md) と [後続 usage revision の調停](BUDGET_AND_SETTLEMENT.md) |
| 2b-3 | PASS | 予算・資源制御付き500＋100ターンと復元 |
| 2b、Phase 2 全体 | PARTIAL | [R10〜R14 の対応と残作業](REVIEW_RESPONSE.md) |

- [CLI とデータ形式](CLI_REFERENCE.md)
- [永続化・復旧と移植時の契約](JOURNAL_AND_RECOVERY.md)
- [安全性レビュー](SECURITY_REVIEW.md)
- [Phase 3 引き継ぎ](HANDOVER_PHASE3.md)
- [Phase 0 の確定設計](../experiment-harness-phase0/README.md)と[Phase 1 からの引き継ぎ](../experiment-harness-phase1/HANDOVER_PHASE2.md)

[一括継続実装のチェックリスト](REMAINING_WORK.md)で最新の受入結果を確認できる。Phase 2b-1 の HTTPS・料金契約は CLI からループバックまで検証済み。
