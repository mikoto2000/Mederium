# 固定版の同一性とオフライン検証

## 参照点

|対象|照合値|
|---|---|
|計画・文書の基点（Phase 3a-R 完了）|`1d47fb74efad4c825a41367fb908ab75f5674505`|
|旧製品基線|`d919e7740997135b3b6f77bb6822d9ea05bcd9c0`|
|固定 Rust・Python|`19b8bafe8d276dd7ed1d7c55fdde9351769bee60`|
|Python harness tree|`974780aa4df814d01aea6ffe7b09904d086d6885`|
|Windows x64 worker SHA-256|`2193f6bc87a4b4ff3323a1a779e35b2c282db0456c0f8e945235d4f1647c085d`|
|compatibleBuild|`17ed1961bbd7e1694404f9a93055ddcee94a39c6e88c751686feeb6ba40bfbcd`|
|独立レビュー原本のコミット|`b325fcdfa7b422bb919aa3dff9bda8523c08b588`|

保全庫は読み取り専用の原本として扱った。開始・終了時に次を検査し、私有の `verification/start.json` と `end.json` で一致を確認。件数には重なりがある。

- `BASELINE_MANIFEST.json` と上記識別子、記憶方式、worker 本体、埋め込まれた compatibleBuild を照合。`CLOSEOUT_SHA256.json` 41/41、`evidence-sha256.json` 256/256、別保管の最終索引 194/194 が一致。
- 原本全298ファイルの相対パス、SHA-256、長さ、更新時刻を比較。既存 journal・checkpoint・レビュー資料を含む。既存試行は開かず、復元やデータ変換も行っていない。
- source、review、plan、implementation の4 ZIP の SHA-256、CRC、アーカイブのコミットを確認。source の crates、実験ハーネス、Cargo.toml、Cargo.lock 計303 blob を Git オブジェクトと照合。クレート・worker モジュール・Python の tree も照合した。
- [保全庫と別の配置](STORAGE_PLAN.md)に worker をコピーし、source.zip の `scripts/experiment_harness/` 配下14ファイルだけを同じ階層で展開。配備時と終了時に全バイトとファイル集合を照合。再ビルド、現行 main の Python 混用、観測 v3 への置換なし。

## 計画の照合

[決定表](../experiment-harness-phase3a/BASELINE_DECISIONS.md)、[運転手順](../experiment-harness-phase3a/BASELINE_RUNBOOK.md)、[観測計画](../experiment-harness-phase3a/OBSERVATION_PLAN.md)、[評価計画](../experiment-harness-phase3a/EVALUATION_PLAN.md)と[未承認案](../experiment-harness-phase3a/proposal-unapproved.json)を照合。

- さんばか用の世界1、場1、住人3名。[定義だけを新規登録](MATERIALS.md)。履歴・経験・記憶は空、途中介入なし。通常整理は100経験ターンで古い20%を対象、相対圧縮目標50%、`summary-v2`。
- 180秒間隔。正常完了の絶対目標250、500、600、同じ試行を維持。操作ごと最長24時間。250は技術的停止。1〜500は `gpt-5.4-mini-2026-03-17`、501〜600は707eの `DeepSeek-V4.1-Flash-1017` を候補とし、自動代替なし。後半の整理生成だけ非推論。実在・権限・価格・能力の確認は未実施。
- 初期1＋25刻み24＋500切替直前・直後2＝27観測。250、500、600は定期分に含む。異常停止時は別枠。500と600で完全 checkpoint。500では停止・保全後にモデルを切り替える。失敗や中断を正常数に加えない。

## 実行条件と結果

Windows AMD64、Python 3.12.10。準備領域を作業場所にし、CLI のカレントは必ず `runtime/python`。固定版の読込み元を確認した。worker は隣の `runtime/worker/mederium-experiment-dev.exe` の絶対パスを渡す。次はヘルプと未承認案の拒否を再確認するコマンド。後者は終了コード3を期待する。

~~~powershell
python -E -s -S -B -X utf8 -m scripts.experiment_harness --help
python -E -s -S -B -X utf8 -m scripts.experiment_harness validate ../../proposals/proposal-unapproved.json
~~~

[固定版 CLI](https://github.com/mikoto2000/Mederium/tree/19b8bafe8d276dd7ed1d7c55fdde9351769bee60/scripts/experiment_harness)で Phase 3a 案とローカル案の両方に対して `validate` と空きパスへの `init` を実施。各2案×3状態×2操作の計12件で拒否、journal 新設なし。

|入力|両操作の結果|
|---|---|
|元の external-awaiting-approval|3 / ExternalUseDisabled|
|mode だけ https|3 / InvalidDefinition|
|mode だけ fake|3 / UnsupportedResourceCondition|

別の新規 UUID で既存試行領域が存在しないことを確認し、固定版の `fake-600.json` だけを短縮。架空の住人1名、`baselineEvidence=1`、絶対目標1と2、それぞれ同じ番号を観測、各 estimatedRows=16。個別の試験用 journal で validate → init → start → report。実素材・実通信・本番の grant、予算、lease は使っていない。

- 2区間が Completed、正常2、materialsComplete=true。初期、定期2、切替前後の5件を確認。計測法 `visible-turn-utf8-ceil4-v1`、初期の元気未評価は欠測扱い。新容量欄なし。公開採取、両境界の観測 receipt、checkpoint の digest・DB・compatibleBuild が一致。
- 手元の追加照合で2件目にも目標1を渡した際は ObservationMismatch。照合側を各絶対目標に直し、同じ成果物で合格。再走・原本変更なし。
- 作成済み合成試行を再開フラグなしで開くと IdConflict。専用 journal と正しい試行の再オープンで hello の protocolVersion=1、realApi=false、progressUnits=[completed_turn]、必要な capability を確認。実運転時も既存パスがあれば自動採用せず、意図した復旧かを照合する。
- 証跡は私有 `verification/offline.json` とそこから参照する合成資料。実モデル生成・有料API・実計数・モデル一覧・接続確認はいずれも0件。長時間運転、実整理、実負荷と外部送信契約の実証は含まない。
