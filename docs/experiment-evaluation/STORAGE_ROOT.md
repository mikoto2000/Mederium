# Windows Fake 評価の保存先を指定する

[#225](https://github.com/mikoto2000/Mederium/issues/225) は Windows x64 の管理下 Native worker による合成データのオフライン Fake 評価を対象にします。通常製品、実観察、研究用 B1 の保存先はそれぞれ従来の手順を使います。明示ルートの HTTPS と資格情報コマンドは拒否されます。#224 の実行は独立した実体確認と承認が必要です。

## 保存ルートの準備

ローカル固定ドライブの絶対パスを選びます。親は実在する通常ディレクトリ、ルートは新規の末尾ディレクトリか空の専用ディレクトリです。初期化済みルートでは同じ実体を使って別の評価 journal を作成できます。ASCII のドライブ文字で始まる長さ88 UTF-16コード単位以内のパスを指定します。この上限は Win32 SQLite の checkpoint 一時 DB と補助ファイルまでの長さを確保します。UNC、別名、reparse point、製品・DEV・既定評価領域との包含関係、初期化済み明示ルートの入れ子を拒否します。新規ルートの名前と既存の祖先は正規の表記を使います。

審査対象の Windows x64 Native 実行物と worker 対応表に加え、独立レビュー担当者が管理する承認記録を用意します。明示ルート用の表は [既存の表](MANAGED_EVALUATION.md#windows-worker-の登録と起動) に次の差分を適用します。

- `version` は `2`、`storageRootContract` は `3` にします。
- `gitSha` は独立レビュー済みソースの完全な SHA を記録します。
- `target` は `x86_64-pc-windows-msvc`、`features` は `["experiment-dev"]` とします。
- 保守担当はソース、定義契約、製品版と schema、`compatibleBuild`、実行物の SHA-256 を照合します。CLI は実行物を固定し、実行物 SHA-256、静的な Native 保存契約、対象、feature、製品版、schema、`compatibleBuild` を照合してから先へ進みます。

独立承認記録は `{"version":1,"kind":"reviewedExperimentStorageWorker","worker":{...}}` の形式です。`worker` に承認した対応表 v2 の全項目を記録します。CLI は候補の対応表と承認記録を別ファイルとして読み取り、ソース SHA と実行物の SHA-256 を含む全項目が一致した場合だけ実行物を起動します。承認記録は独立管理の場所に保管し、`--worker-approval` で絶対パスを渡します。承認記録と対応表は評価ルートとは別に保管してください。試験コードが一時領域に生成する合成対応表と合成承認記録は、実行物の独立承認には使いません。

### 独立承認の発行元を確認する

1. リポジトリの管理者が、承認を発行できる担当者と承認記録の保管先を、候補作成者と別の管理記録で指定します。保管先は発行担当者が書き込みを管理し、利用者が読み取れる領域を使います。
2. 独立した発行担当者が、レビュー対象のソース SHA、ビルド構成、`compatibleBuild`、実行物 SHA-256 を照合します。承認するときは、発行者のアカウント、発行日時、対象のレビュー記録への参照、承認 JSON の SHA-256 を、発行元を確認できる管理記録に残します。
3. 操作者は管理者が指定した承認保管先から JSON を取得し、管理記録上の発行者とハッシュを確認してから `--worker-approval` に渡します。CLI は取得済みファイルと候補の内容を照合します。発行元の確認は操作者が管理記録を使って行います。

候補作成者が渡すのは候補対応表、実行物、照合・試験原本です。承認記録の発行元と独立承認はレビュー工程で確定します。

## CLI と Native の利用手順

PowerShell で、合成 Fake 定義・worker・対応表・独立承認記録の絶対パスを `$definition`、`$worker`、`$record`、`$approval` に設定します。以下の例は2フェーズ以上の定義を使います。短い空きパスに `$root` を設定してください。

```powershell
$root = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Temp\mederium-fake-01'
$journal = Join-Path $root 'journals\run.sqlite'
$workerArgs = @('--worker', $worker, '--worker-record', $record, '--worker-approval', $approval)
$storageArgs = @('--storage-root', $root)

python -B -m scripts.evaluation validate $definition
python -B -m scripts.evaluation init $definition $journal @storageArgs @workerArgs
python -B -m scripts.evaluation start $journal --through-phase 1 @storageArgs @workerArgs
python -B -m scripts.evaluation status $journal @storageArgs
python -B -m scripts.evaluation resume $journal @storageArgs @workerArgs
python -B -m scripts.evaluation artifacts $journal @storageArgs
python -B -m scripts.evaluation events $journal --phase 1 --output (Join-Path $root 'exports\events.jsonl') @storageArgs
python -B -m scripts.evaluation report $journal --output (Join-Path $root 'exports\report.json') @storageArgs
```

管理操作は `validate` を除き毎回、同じ `--storage-root` を指定します。journal は `journals` 直下の `.sqlite`、明示出力は `exports` 直下に置きます。ファイル名には英数字で始まる最大64文字の英数字・ハイフン・アンダースコアの名前と、英数字の拡張子を使います。拡張子込みで96文字以内です。出力は排他的に新規作成します。CLI の標準出力は従来どおり JSON です。操作者がリダイレクトを使う場合は `exports` を指定してください。

管理 CLI は Native に `--storage-root <R> <journalファイル名> <確定plan SHA-256>` を付けます。初期化と起動は同じ Native 保存契約を使います。通常の pipe と別プロセスの `allocation-status`、`allocation-update`、監視停止も同じ引数と台帳を使います。モニターの `--outbox` は `<R>\exports\outbox`、`--inbox` は独立した発行元の既存読取先を指定します。署名・割当・時限・停止契約は引き続き適用されます。

## 永続化先

| 対象 | 明示ルート | 省略時 |
|---|---|---|
| 評価ルートと来歴 | `<R>/.mederium-evaluation-root.json`。版 2、ルート UUID、パス、Windows ディレクトリ ID | 用いない |
| 管理 DB、計画、owner、SQLite 補助ファイル | `<R>/journals/`。journal v3、`<journal>.plan.json`、`<journal>.owner`、Native 初回起動記録 `<journal>.native` | 操作者が指定する journal と同じフォルダ。v1/v2 |
| Native 試行、計画、試行 owner | `<R>/experiments/<E>/trials/<T>/`。明示試行の `storage-plan.json`、`owner.lock` | LocalAppData の `dev.mederium.experiment/experiments/<E>/trials/<T>/` |
| 試行 DB と SQLite 補助ファイル | 試行内の `generation-2/mederium.db`、`mederium.lock`、SQLite 補助ファイル。DB 本体にルート・実験・試行・計画の所属を記録 | 既定試行内の同名ファイル |
| 観測、収集、checkpoint、診断 | 試行内の `observations/`、`captures/`、`checkpoints/`、`diagnostics/`。checkpoint の staging、診断を有効にした場合のセッションログを含む | 既定試行内の同名フォルダ |
| 予算、予約、usage、精算、監視停止 | `<R>/admission/` の `budget-v1.sqlite` と SQLite 補助ファイル、`budget-v1.initialized`、`monitor-stop-<E>-<T>`。台帳本体にルートの所属を記録。journal 側の停止受領記録は `journals/` | LocalAppData の `dev.mederium.experiment/admission/` と操作者指定 journal |
| イベント、報告、監視要求 | イベントの元記録は試行 DB、受領記録は journal。JSONL・JSON 出力は `<R>/exports/`、監視要求は `<R>/exports/outbox/` | 操作者指定の出力先・監視 outbox |

定義、worker と独立対応表、予算・価格・発行元承認の入力原本は既存の保管先から読み取ります。通常製品の Tauri 保存先、B1 研究用 DB、観察データは評価ルートの構成要素に含まれません。

## 再開、復旧、互換性

明示ルートの journal v3 はルート UUID、実験・試行 ID、journal の位置、計画 digest を保持します。Native はルートの実体、計画記録、journal v3 本体を照合し、初期化設定、承認参照、収集と予算の範囲を確定 plan に限定します。保護対象ディレクトリはリンク先の実体も重複検査します。初回起動記録を journals に残し、再開と割当制御ではその記録と試行の `storage-plan.json` の両方を確認します。異なるルート、移動・複製したルート、改名した journal、ルート指定の省略、既存 v1/v2 への後付けを拒否します。同じルート内で、元と子の両方が収集指定のない計画に限り、確定 checkpoint の fork を使えます。子 journal の作成時に、元試行 ID、元計画 digest、フェーズ、確定 checkpoint 受領記録からなる来歴の digest を plan 記録に含めます。Native は子 DB を作る前に、要求の元試行、checkpoint ID と必須の manifest digest、同根の元 journal と Native DB に残った確定受領、元試行と checkpoint の内部所属を読み取り専用で照合します。元と子の計画および予算承認は CLI と同じ条件で検査し、子試行の所属は復元トランザクションで確定します。

ルート・試行・計画の内部所属は、SQLite の書込み接続、スキーマ移行、復旧の前にメインファイルから読み取ります。照合中は正規ファイルのハンドルを保持します。ルートの識別記録、台帳、一度起動を記録した試行 DB の欠落や所属不一致で開始・再開を止めます。SQLite の確定前の補助ファイルを検出した管理 CLI は回復を自動実行せず、既存ファイルを保全します。既定領域へのフォールバックはありません。途中で停止した場合は元のルート、journal、試行、台帳を保全し、同じパスの証跡を確認します。Unknown と元記憶の既存契約、同一 execution ID の自動再送禁止は引き続き適用されます。

独立レビュー前の明示ルート版 1 は、追加の内部所属を持たないため再利用を拒否します。保全した検証物からの移行手順はありません。来歴 digest を持たないレビュー前の明示ルート fork は復元を拒否します。従来の journal v1/v2 と固定 worker 対応表 v1 は、`--storage-root` を付けずに [既存の手順](MANAGED_EVALUATION.md) で利用します。明示ルートの境界は、ローカルディレクトリとファイルのピン留め、Windows のアクセス制御、独立承認を前提とします。同一 Windows ユーザー権限で記録と実行物を任意に書き換えられる主体は、別ユーザーとして隔離されません。


## 検証の範囲

[#225](https://github.com/mikoto2000/Mederium/issues/225) の受入条件を、保存経路、別ルート・再開、既定領域との重複、停止・異常時保全、関連回帰で確認します。関連する既存要件は R23/AC55、R33/AC95–100、AC114・115、R43/AC124–127、B1 IR-06 です。依存ライブラリの追加はありません。

Windows の合成試験には `scripts/tests/test_experiment_storage_root.py` を使います。`MEDERIUM_TEST_SCOPED_WORKER` に試験用ビルドの絶対パスを設定し、短い専用一時領域を利用できる環境から `python -B -m unittest scripts.tests.test_experiment_storage_root -v` を実行します。試験は合成 Fake、合成割当、合成発行元の拒否応答を使います。製品ワークフローの Windows ジョブにも同じ試験を含めます。固定 worker の実行回帰と通常 CI の状態は独立レビュー時に確認します。
