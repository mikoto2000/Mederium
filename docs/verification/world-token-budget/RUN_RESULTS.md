# Phase C1 世界トークン予算

base main76c0344、専用codex/world-token-budget。A/B/C0は通常merge/main回帰/cleanup済み。R29/AC77〜82/ADR0020。C1は隔離実装であり、製品runtimeのG2切替はC3、旧経路撤去はC4。

## 短いTDD

- resources::usage未定義Red→6件Green。部分報告totalと既知成分/補完成分の矛盾を追加Red→7件Green。価格型と独立、根拠/完全coverage/Unknown/内数/checked上界を定義。
- resources::world未定義Red→7件Green。明示policy/ManualとUncapped、一括cohort/負残量/途中cap変更、Unknown hold保持/超過全量/冪等target、全低元気witness、Dormantと明示intent/guardを検証。
- domain all-targets Clippy成功、新依存なし。既存の料金/旧予算型は中間実装の間だけ残し、追加完成/恒久互換層は作らない。

## 現在位置

SQLiteの原子予約・execution/usage facts/口座別精算、period/時計、新tokenモデル/接続確認契約、最終CI/PR/main/cleanupは未完了。新資源はまだ実行入口へ接続していない。実LLM/有料APIなし。自己レビューと実品質を区別する。局所Red/Greenはroot .workflow-state/world-token-budgetへ保持。
