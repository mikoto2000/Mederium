# Phase 1c 観測と復元

## 観測

`events` は G2 の確定ターン、公開・内部イベントのメタデータ、記憶 job、送信 claim、usage、目標とモデル変更を試行の SQLite journal に追記する。source の一意性と seq を使って重複・欠番を検出する。seq の順序は投影した journal の順序、UTC と単調経過は投影したセッションの値。元データに実時刻がある場合は claim などの製品時刻を別に保持する。詳細時間は既存の `MEDERIUM_PROFILE=1` で採取でき、試行の専用 `diagnostics/<session-id>` に保存する。

`observe` は確定済み正常数を指定する。SQLite の read transaction で住人の元気・モデル、記憶の量と状態、公開・記憶の任意本文を照合する。指定境界を取得できない時は `ArtifactIncomplete`。観測のための推論・ゲーム時計・乱数の消費はない。本文既定は無効。明示承認がある場合だけ、最大128行・1行8 KiB・1成果物512 KiBの範囲で採取できる。本文は試行の私用 `observations/` に保存し、標準出力には ID、digest、watermark を返す。本文の上限超過・資格情報の可能性は省略として記録する。試行あたり観測は最大128件。

## 完全 checkpoint と restore

`checkpoint` は停止状態の revision と正常ターン数を指定する。既存の G2 を `VACUUM INTO` で整合コピーし、staging 内で SQLite 整合性、導入済み44 schema、generation、保存内容、使用量、journal と event の watermark を照合する。DB と manifest を同期し、検証が成功したディレクトリだけを `checkpoints/<artifact-id>` として公開する。完成品は `state.sqlite` と `manifest.json` の2ファイル。アイコンなど実行に必要な製品データは G2 に含まれる。profile や観測成果物は別に保持する。試行あたり最大16件、DB ファイルごとに512 MiB。失敗した staging は復元対象にならない。

`restore` は同じ実験の終了済みソース試行と公開 checkpoint を指定する。空の別試行だけが対象。source の owner lock、保護 ACL、リンクとファイル集合、digest、SQLite 整合性、schema 履歴、製品版とビルド互換性、journal/会計を照合する。復元は停止状態で終了し、使用済みの G2 履歴は checkpoint の境界まで保持される。別試行の元 DB は変更しない。新しい試行から以前の execution ID を再送する機能はない。外部 API の利用許可、資格情報、実験横断の予算正本は復元されない。

## Phase 0 との差分と検証範囲

- 少量の耐久データは DB 外の専用 journal ではなく、隔離 G2 内の実験専用テーブルに保存した。製品の確定行を正本とし、worker journal を再構成できる。Phase 2a は自分の計画・進行 journal を別に持つ。
- 観測境界は外部から事前登録できる。統合試験はテスト時計を使い、同じ Native ドライバと成果物処理を25正常ターンごとに呼び出した。別の外部パイプ試験でプロトコルの公開入口を確認した。
- EH-D03 の本文採取は公開イベントと記憶整理の限定範囲。論理 LLM I/O 全文、外部サーバー時刻、共有資源の監視は Phase 2b／3 の承認範囲。
- EH-D06 の互換性は同じ世代・移行履歴・製品版・同じ入力ソースのビルド digest に限定した。Windows x64 の試行で検証した。物理ディスク満杯は注入した Win32 エラーで模擬し、実機の電源断試験は未実施。

## レビュー反映

`advance`／`resume` の `observeAt` で、試行あたり最大128件の有限予定を登録する。指定ターンの確定後、次の Native cycle の前に採取し、receipt と採取経過時間を記録する。クライアントが後から同じ境界と採取条件で `observe` し、検証済みの既存成果物を取得できる。過去状態の代用は行わない。未完了 staging と必須観測の欠損は明示的に扱う。

`capturePage` は時点観測と別の取得入口。確定した正常数を固定した公開会話・行動、または一つの確定記憶 job を昇順で採取する。ページにつき128行、本文値64 KiB、512 KiB、試行256ページ。上限・機微情報の省略は件数と理由で記録し、取得対象が欠ける場合は `sourceComplete:false`。本文は試行内 `captures/` のみに保存する。

checkpoint は公開前に操作意図を保存する。再送時は操作 ID と同じ公開先を検証してから receipt を返す。受付だけが残り静止境界が同じなら再試行可能。staging しかない場合は `ArtifactIncomplete`。
