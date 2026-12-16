# 隔離導入と復旧

worker へ正規化 UUID の実験・試行 ID を渡す。Windows のローカル固定ドライブ上で、既存の保護 DACL・非 reparse ディレクトリ・所有ロックを適用する。研究ルートは `dev.mederium.experiment/research-experiments/<experiment>/trials/<trial>`。正規の `experiments` 名前空間を使う既存操作は研究試行を発見できない。

1. `researchPrepare` で試行専用の inbox を準備し、合成成果物を所定ファイル名で置く。
2. `researchInitialize` に envelope を渡す。ファイルを検証済みのハンドルから有界読取りし、来歴・型・digest を検証する。
3. `install.intent` を排他的に作成し同期する。独立形式の `state.pending` に元バイト・envelope・receipt を一緒に書き同期する。同一ディレクトリで置換なしの `MoveFileExW` により `state.seed` を公開する。
4. 再オープン時に形式・来歴・記録・receipt を再検証する。操作 fingerprint は `[experimentId, trialId, operationId, envelope]` の正規化 JSON（末尾 LF なし）の SHA-256。確定済みレコードと一致する再要求には同じ receipt を返す。

`Uninitialized` は未確定かつ intent／staging が存在しない状態。検証失敗で書込み前なら同じ試行で再要求できる。intent か staging だけが残る場合は `Quarantined`。空のファイルや破損した intent も存在で判定し、`researchPrepare` と `researchInitialize` はともに `IdConflict`。既存ファイルを保全し、不在の inbox と `state.seed` は作らない。再起動後も同じ制限を適用し、再試行は新しい UUID で行う。読取りは状態を記録し、未確定の観測は返さない。正常確定済みの同一操作への receipt 再返却は従来の照合順序を維持する。確定状態の整合性が取れない場合も読み出しを閉じる。再起動用の `--reopen` で同じ所有ロックを再取得する。通常の checkpoint・restore・fork は利用不可。

初期観測は `mederium-research-initial-observation-v1`。座標と研究で指定された能力・容量・元気・frontier・revision は、実行後の正常ターン、物理ターン、execution、整理、会計の増分（全て0）と別欄。正規評価は `assessed: null`、製品処理の等価性は `unverified`、usage は `null`。receipt の schema・capability・format・元および実効 digest で照合する。通常観測 v3 は従来の正規試行に適用する。
