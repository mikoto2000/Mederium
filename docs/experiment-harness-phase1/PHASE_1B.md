# Phase 1b 外部制御とモデル変更

Windows x64 の専用 worker は `advance` と `resume` で `completed_turn` の絶対目標を受け取る。初期化の `fakeSettings` で登録した合成接続先だけを用いる。合成経路は .invalid の予約ドメインと in-process Fake transport を使い、外部送信と資格情報読出しを拒否する。Fake にも Native の経路・モデル検証、計数契約、世界予算、記憶整理、ターン確定を適用する。公式 provider 専用の事前計数は合成接続先に付与せず、既存の互換 Responses の事後計上へ通す。

## 状態と操作

- 初期化は `Empty → Paused`。開始は `Running`。停止要求を受理すると `Draining` となり、既に許可された処理を終了させる。次のサイクル前に専用 driver lease 内で停止要求と永続カウンタを確認する。
- 正常数は `simulation_turns` の `spoken` と `silent` を数える。ターン行の物理番号は別に返す。目標到達を、準備・記憶・計数・生成より先に判定する。
- `ReadyStopped` は停止意図、ターン、Memory、処理中の書込み、通信、結果、使用量、口座と残留予約の照合で判定。既存の Native 制約または異常で安全確認ができない時は `Blocked` になる。
- `pause` は残目標を保持し、`resume` は同じ絶対目標を明示する。操作 journal の `stop` はその目標の再開を失効させる。EOF 時は現在の処理を drain する。
- `previewChange` は住人と新プロフィールを指定し、revision と経路・モデル版を含む digest を返す。 `applyChange` は同じ差分と明示的な承認参照を要求する。対象全員の設定変更と receipt が同一トランザクションで確定する。変更だけで run intent は生まれない。
- `--reopen` は既存試行を明示して所有ロックを再取得する。G2 の復旧後、正常数と停止境界を journal の目標と照合する。目標到達済みなら完了 receipt を補い、途中なら明示再開が必要。Unknown や不整合が残れば Blocked を維持する。
- 確定した失敗には `anomalyClass` と `anomalyId` を返す。精算と停止境界を確認できる失敗を `continuable` とし、Unknown や判定不能な異常は `blocking`。Phase 1 は最初の異常で停止する。

## Phase 0 との調整

Phase 1b の実験設計版は一つの Fake 用設定と stop-first。実験横断の方針参照、期限付きの利用許可参照、共有資源予約は Phase 2a／2b の接続点とする。worker は同じ operation ID と同じ入力に保存済みの結果を返す。許可を共有する実 API や同じ execution ID を再送する操作は提供しない。

関係する要件は EH-D01/D02、R1、R08/R09/R10/R29〜R33/R35/R36/R38、AC09/10/16/28/77〜100。Native の共通契約は維持し、実行目標、操作 journal と Fake 入口は実験 feature に限定する。

## 観測予定と公開 receipt の補足

R6 の `observeAt` は進行と同じトランザクションで登録し、確定境界の採取を次のサイクルより先に済ませる。到達済み予定の欠損は Blocked として再照合する。 `checkpoint` では R8 の耐久意図を先に記録し、公開済み成果物の再検証で同じ receipt を復旧できる。
