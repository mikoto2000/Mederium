# Phase 1 テストリスト

2026-11-28、base `6a77ca83aff89414087a3f42490035cbe5a20454`、branch `codex/phase-1-foundation`。R01/R05/R08/R09/R10/R11/R13、NFR01/02、AC01/08/09/14/15/18/24/28を対象とする。

1. T01: 型付きID、単一世界/場、定義検証、元気の固定容量/overflow。
2. T03/C03: 全口座一括予約、並行予約、片側不足のrollback、負数拒否。
3. T03/C36/M-12: 別接続による並行精算、冪等、revision競合、訂正差分、部分精算、rollback。
4. C04/C09: durable送信意図、NotSent解放、Unknown保持、再起動Paused/intent=false、同ID再送禁止。
5. C11/C31/T07: 状態独立guard、set-only資格情報、OS store障害で平文保存なし、秘密のDB/DTO/error不在、URL編集による失効。
6. T04/T12: FakeGateway/固定時計/RNG/Store交換、domain依存0/engine依存domainのみ。
7. T06/T09/C14: サンプル・世界/場/人格/接続/モデルをUIから保存、再起動復元、二重起動拒否。
8. T07/C35: release IPC allowlist/CSP、任意SQL/HTTP/shell/キー読出し/test bridge不在。

Red/Greenの実測、未検証、安全ゲート、依存licenseはRUN_RESULTSへ記録する。実キーと実LLM送信はG1達成まで無効。G2未達なら自動連続実行は無効。
