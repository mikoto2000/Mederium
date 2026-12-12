# Phase 1a プロトコル

以下はPhase 1a時点の電文例。現行workerは起動時に製品定義契約を照合し、helloに `definitionContract` を含める。[現行の定義・照会手順](../experiment-harness-phase3a-regression/DEFINITION_CONTRACT.md)

親が worker の stdin/stdout を接続する。Phase 1a時点の起動引数は実験 ID、試行 ID の順。要求行は LF を含めて最大 1 MiB。過大・途中終了の行は `InvalidInput` を返し、セッションを終了する。値の破損や未対応メソッドのエラーに入力本文は含まれない。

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

## Phase 1b／1c の追加操作

`initialize.params.fakeSettings` は任意。指定する場合は `connectionId`、`profileId`、`model`、`worldTokenLimit` と、任意の `alternateModels` を渡す。代替モデルは `connectionId`、`profileId`、`model` を持つ。宛先は worker が作る試験用予約ドメイン。先に登録した別プロフィールへの変更だけが可能。

以下は要求の `method` と `params` の例。各行を先頭のエンベロープに入れて送る。状態変更では `expectedRevision` に直近の状態版を指定し、新しい操作には新しい UUID を使う。

```json
{"method":"advance","params":{"unit":"completed_turn","target":500}}
{"method":"pause","params":{"reason":"capture a boundary"}}
{"method":"resume","params":{"unit":"completed_turn","target":500}}
{"method":"stop","params":{"reason":"end the phase"}}
{"method":"previewChange","params":{"agentIds":["33333333-3333-4333-8333-333333333333"],"profileId":"44444444-4444-4444-8444-444444444444"}}
{"method":"applyChange","params":{"change":{"agentIds":["33333333-3333-4333-8333-333333333333"],"profileId":"44444444-4444-4444-8444-444444444444"},"previewDigest":"<preview の応答値>","approvalRef":"55555555-5555-4555-8555-555555555555"}}
{"method":"events","params":{"afterSeq":0,"limit":128}}
{"method":"observe","params":{"completedTurns":500,"publicTranscript":true,"memoryDiffs":true,"approvalRef":"55555555-5555-4555-8555-555555555555"}}
{"method":"checkpoint","params":{"completedTurns":500}}
{"method":"restore","params":{"sourceTrialId":"22222222-2222-4222-8222-222222222222","checkpointId":"66666666-6666-4666-8666-666666666666","manifestDigest":"<checkpoint の応答値>"}}
```

`advance`／`resume` の受付は `accepted` で返り、停止時に同じ操作 ID の `completed` が届く。進行中の停止要求は `accepted` の後、進行操作の完了時に停止 receipt が保存される。同じ停止要求を再送して receipt を取得できる。 `status` が返す最新 revision と過去の receipt の revision は用途が異なる。

`events` は `nextCursor`、`watermark`、`complete` を返す。 `observe` と `checkpoint` の応答には `kind`、`artifactId`、`digest`、`eventWatermark` が含まれる。 `restore` は新しい試行 ID で起動した worker に revision 0 で送る。既存試行の復旧は別の起動オプション `--reopen` を使う。

| コード | 追加の主な条件 |
|---|---|
| `Busy` | 進行中に別の進行・終了を要求 |
| `QuiescenceRequired` | モデル変更、checkpoint または復元の停止境界が未成立 |
| `ArtifactIncomplete` | 観測境界不一致、上限、書込みや公開の失敗 |
| `IncompatibleSnapshot` | ソース不一致、観測の誤使用、未公開、破損、非互換などで復元を拒否 |

## R6〜R9 の追加契約

```json
{"method":"advance","params":{"unit":"completed_turn","target":50,"observeAt":[{"completedTurns":25},{"completedTurns":50}]}}
{"method":"observe","params":{"completedTurns":25}}
{"method":"capturePage","params":{"completedTurns":600,"after":0,"limit":128,"approvalRef":"55555555-5555-4555-8555-555555555555"}}
{"method":"capturePage","params":{"memoryJobId":"66666666-6666-4666-8666-666666666666","after":0,"limit":128,"approvalRef":"55555555-5555-4555-8555-555555555555"}}
```

観測予定の項目は `observe` と同型。本文スコープを指定したときは、その承認参照を含めて同じ条件で取得する。 `capturePage` の `after` は対象集合の連続 cursor、`sourceSequence` は元データの順序。最終ページまで `hasMore` と `nextCursor` を使い、全ページに渡って `sourceCount`、`omittedRows`、`sourceComplete` と保存ファイルの digest を確認する。 `complete:true` はその応答に省略がなく次ページがないことを表すため、先行ページの省略件数も検査する。

イベントの `seq` は投影順、`recordedAt` と `sessionElapsedMs` は投影時の時計。 `occurredUtcMs` は確定した製品由来の時刻がある場合だけ値を持つ。 `sourceOrder` の物理ターン、タイムライン内 sequence、状態・usage revision と `refs` の関連 ID は別に扱う。復元時に複製されたイベントは元試行・セッション・digest を保持する。
