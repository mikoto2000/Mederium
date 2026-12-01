# Phase C2 持続力・元気・回復

base main06488ee、専用codex/energy-system。A/B/C0/C1は通常merge/main回帰/cleanup済み。R30/AC83〜87/ADR0020/IMP-043。C2は隔離domain/native実装であり、製品turn/G2の切替はC3、UIはC4。実LLM/有料APIなし。

## 短いTDD

- resources::energy未定義Red→5件Green。5段階の固定容量、R>capacityの準備エラーと単なる残量不足を区別、Unknown hold保持、超過の負raw、数量訂正のtarget/delta、回復でholdを解放しないこと、i64最小値付近、75/50/25%の厳密境界と定性的labelを確認した。
- 元気の正creditはcapacityで上限を設け、過去の回復後に届いた数量訂正では全target/deltaと適用しなかったcreditを区別する。世界会計とは独立し、世界usageをclipしない。
- domain all-targets Clippy、製品境界、差分空白検査成功。新依存なし。既存の旧元気/engine/実行入口/UIは未変更。

## 現在位置

純domainの元気5件が局所Green。stamina-v1 parser/一回評価、activityKind、回復plan/care、同一poolのWorld+Energy予約/口座別精算/復旧snapshot、永続化・最終CI/PR/main/cleanupは未完了。IMP-043は採用/実装中を維持し、局所試験を製品全体や実モデル品質の完了と扱わない。
