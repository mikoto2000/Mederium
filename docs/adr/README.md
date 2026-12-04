# ADR 索引

企画会議で選択した方針の理由。詳細は各仕様を正本とする。

- [0012 Phase 0 実測範囲と解放gate](0012-phase-zero-evidence-and-gates.md)（CONDITIONAL GO、Phase1未開始）

- [0001 Tauri v2](0001-adopt-tauri.md)
- [0002 Local-first](0002-local-first.md)
- [0003 BYOK](0003-byok.md)
- [0004 純粋ターン制](0004-turn-based-simulation.md)
- [0005 WORLD / PLACE / AGENT 分離](0005-world-place-agent.md)
- [0006 予算由来の元気](0006-budget-based-energy.md)
- [0007 個別記憶](0007-agent-specific-memory.md)
- [0008 情報の非対称性](0008-information-boundaries.md)
- [0009 Tauri MVP と実行環境分離](0009-platform-independence.md)（採用方針、Web/同期の方式は未検証）

- [0010 口座別精算・基本容量・新実行復旧](0010-budget-settlement-and-recovery.md)（外部レビュー修正の設計採用案）
- [0011 独立Markdownと可搬アーカイブ](0011-portable-markdown-archive.md)（同上、未実装）

## 2026-11-29 改訂

- [0013 観察/DEV分離](0013-observer-and-developer-builds.md): Acceptedは依頼の確定方針のみ。
- [0014 defaults/能力観測](0014-defaults-and-capability-evidence.md): Proposed、具体方式は採否待ち。

- [0016 要約目標と生成枠](0016-summary-targets-and-generation-limits.md): R23/AC55、50%努力目標と原因案内。

- [ADR0017: 変更事実に結び付けるモデル確認](0017-fact-scoped-model-confirmation.md) — Accepted、R28/IMP-042。


- [0018 通常版も利用可能なローカル性能計測](0018-local-performance-profile.md): Accepted、IMP-041/R15/AC70〜72。


- [0019 登録済みWORLD・SOUL本文固定](0019-immutable-registered-definitions.md): Accepted、R01/IMP-044/AC73〜76。

- [0020 元気・世界token capの分離](0020-energy-and-world-token-cap.md): Accepted、R29〜32/IMP-043、0006/0015の対象部分の後継。

- [0021 世界トークン予算の事後計上と通常版の互換HTTP](0021-postpaid-world-token-cap.md): 採用済み仕様、R33 / AC95〜100 / IMP-048。

- [0022 停止中の登録済み定義の誤記訂正](0022-stopped-definition-correction.md): 採用済み仕様、R34 / AC101〜104 / IMP-049。
