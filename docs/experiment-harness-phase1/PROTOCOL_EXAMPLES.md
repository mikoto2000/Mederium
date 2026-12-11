# Phase 1a プロトコル

親が worker の stdin/stdout を接続する。起動引数は実験 ID、試行 ID の順。要求行は LF を含めて最大 1 MiB。過大・途中終了の行は `InvalidInput` を返し、セッションを終了する。値の破損や未対応メソッドのエラーに入力本文は含まれない。

```json
{"protocolVersion":1,"trialId":"22222222-2222-4222-8222-222222222222","operationId":"33333333-3333-4333-8333-333333333333","method":"hello","params":{}}
```

```json
{"operationId":"33333333-3333-4333-8333-333333333333","stateRevision":0,"status":"completed","result":{"protocolVersion":1,"ownerEpoch":"44444444-4444-4444-8444-444444444444","capabilities":["hello","status","initialize","shutdown"],"progressUnits":["completed_turn"],"realApi":false}}
```

同一試行の `status` と `shutdown` の `params` は空のオブジェクト。起動後の revision と正常ターン数は 0。初期化で revision 1 になる。Phase 1a は試行再開や操作の耐久 receipt を提供しない。

`initialize` は `expectedRevision: 0` および、以下の型付き `params` を受け付ける。

| キー | 型と制約 |
|---|---|
| `settingsVersion` | 整数 1 |
| `approvalRef` | 親が採番する非 nil UUID |
| `definitions` | `world`、`place`、`agents`。通常の G2 の定義 DTO を使う |
| `definitionsDigest` | デシリアライズした定義 DTO を JSON に戻し、キーを再帰的に昇順ソートし、空白なし UTF-8 にした値の SHA-256（小文字16進数）。住人の `iconDataUrl` と `modelProfileId` は未指定なら JSON null として含む |

世界・場所・住人の revision はすべて 0。場所と住人は世界 ID が一致し、住人は 1〜32 名で ID は一意。モデル参照は null。成功時は `completed` と `Paused`、送信意図 false を返す。既存試行への再起動は起動時の `IdConflict`。

| 固定コード | 条件 |
|---|---|
| `VersionMismatch` | プロトコル版が 1 以外 |
| `InvalidInput` | 不正な JSON、ID、引数、サイズ、初期化 digest |
| `UnsupportedCapability` | 未対応メソッド |
| `StaleRevision` | 指定版と現行版の不一致 |
| `IdConflict` | 試行 ID または初期化の再使用 |
| `ResourceUnavailable` | 保存先、所有権、ACL、ロックの確認失敗 |
| `ReadinessBlocked` | DB 準備・定義登録・初期状態の確認が失敗 |
| `TransportClosed` | プロトコル I/O の異常終了 |
