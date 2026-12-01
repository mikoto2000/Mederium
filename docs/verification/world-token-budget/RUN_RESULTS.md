# Phase C1 世界トークン予算

base main76c0344、専用codex/world-token-budget。[draft PR37](https://github.com/mikoto2000/Mederium/pull/37)で進行中。A/B/C0は通常merge/main回帰/cleanup済み。R29/AC77〜82/ADR0020。C1は隔離実装であり、製品runtimeのG2切替はC3、旧経路撤去はC4。

## 短いTDD

- resources::usage未定義Red→6件Green。部分報告totalと既知成分/補完成分の矛盾を追加Red→7件Green。原報告の内数/totalを監査用に保持するgetterを追加Red→8件Green。価格型と独立、根拠/完全coverage/Unknown/内数/checked上界を定義。
- resources::world未定義Red→7件Green。明示policy/ManualとUncapped、一括cohort/負残量/途中cap変更、Unknown hold保持/超過全量/冪等target、全低元気witness、Dormantと明示intent/guardを検証。
- domain all-targets Clippy成功、新依存なし。既存の料金/旧予算型は中間実装の間だけ残し、追加完成/恒久互換層は作らない。

- ResourceLedgerの未定義Red→初期設定/冪等command/再open/外国DB拒否の4件Green。worldとperiodの所有者FK不足を追加Red→複合FK/照会owner条件で5件Green。新世代の初期schemaを別moduleで保持し、旧Storeへのmigrationやruntime選択は変更しない。
- native対象Clippy、製品境界検査、差分空白検査に成功。上限なしにもcycleを保持し、cap/cycle/timezone変更で現在period/消費/holdをresetしない（新cycle適用は次period、手動は明示更新）。native/UI数量は十進文字列で受渡す契約を補足。

- 時計API未定義Red→隣接期間の一回更新/時計逆行・stale session/期間飛越確認/Manual自動更新禁止をGreen。初回設定時刻がhigh-waterに残らない追加Red→初期水位を同transactionで記録。再openの同期間無補充reanchor/境界越え確認、clock最終書込失敗のperiodとactor rollback、IANA DSTを加えnative13件Green、対象Clippy成功。

- sticky reviewの定期読取で承認epochが進む追加Red→不変reviewはepoch維持。手動更新API未定義Red→明示更新/冪等receipt/次cycle適用/clock guardをGreen。旧periodの使用量/hold保持と繰越なし、receipt失敗でperiod/closure rollbackも確認しnative18件Green。手動操作の前に独立して保存した時計観測は、予算付与失敗でも消さない。

- clock review API未定義Red→server-ownedの有限preview/approvalを実装。候補UTCの現在一期間だけを計画し、古い隣接windowのままでConflictになる途中失敗を修正。5分の単調時計期限、actor session UUID、clock epoch/全設定・期間・保留snapshot、同command receiptで再確認/再起動/重複を保護。旧C/H保持、承認receipt失敗でclock/period/quote claimを全rollbackしてnative23件Green、対象Clippy成功。

- execution API未定義Red→一括予約/重複ID/送信intent/一回claimを実装。別SQLite poolの競合、途中hold保存失敗のcohort全rollback、設定/route facts変更拒否、clockの新規実観測必須、SQLからのrequest改変・hold履歴削除拒否も加え実行台帳9件Green。期間・時計23件も回帰、対象Clippy/境界/空白検査成功。
- native Rustの準備metadata/金融以外のresource claimはHTTP/資格情報/routeの送信許可ではない。C3のnative compositionが実際のcatalog/資格/route factsを読んで再検証し、既存のnetwork permitと合わせる。rendererのDTO/Deserializeや直接IPCのconstructorは追加していない。cohort reserveをIMP-041のmetadata-only BudgetReserve spanへ接続。

## 現在位置

SQLite初期設定/期間保持・自動暦更新/時計/手動更新・明示reviewの隔離23件は実装済み。原子world予約/immutable execution/intent/claimは隔離9件で確認済み。usage/result/通信facts・口座別精算/Unknown・超過guard、新tokenモデル/接続確認契約、最終CI/PR/main/cleanupは未完了。新資源はまだ実行入口へ接続していない。実LLM/有料APIなし。自己レビューと実品質を区別する。局所Red/Greenはroot .workflow-state/world-token-budgetへ保持。
