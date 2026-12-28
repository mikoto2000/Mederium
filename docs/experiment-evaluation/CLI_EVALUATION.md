
# CLI でローカル評価する

Windows x64 の評価専用 CLI から固定合成、単一 Fresh、2条件 Fresh 比較を実行します。切替前の通常版と同じ評価サービスと v4 の成果物形式を使います。検証状況は [#283 検証記録](../verification/issue-283/RUN_RESULTS.md) にあります。

## 固定合成を実行する

Rust 1.99.1 の MSVC toolchain、MSVC C++ Build Tools、Windows SDK と Python 3.11 以降を使います。PowerShell をリポジトリ直下で開きます。

~~~powershell
cargo build -p mederium-desktop --locked --no-default-features --features local-evaluation-cli --bin mederium-local-evaluation
$evalCli = (Resolve-Path 'target/debug/mederium-local-evaluation.exe').Path
$evalWs = Join-Path ([System.IO.Path]::GetTempPath()) ("mederium-eval-" + [guid]::NewGuid())
& $evalCli --workspace $evalWs init
& $evalCli --workspace $evalWs start synthetic
~~~

`init` には Windows 固定ドライブ上の未作成ディレクトリを指定します。親ディレクトリは事前に作成してください。ワークスペースには設定用 G2、実行制御、結果が置かれます。固定合成は接続設定が不要で、発話と明示沈黙が各1回です。最後の JSON 行の `progress.directory` を reader に渡します。

~~~powershell
python -B -m scripts.evaluation.local_result '<progress.directory>'
~~~

## 専用設定と送信承認

`config apply` に UTF-8 の設定 JSON を渡します。以下は新規登録例です。接続先、モデル、文脈・出力上限、計数方式、用途別推論設定は利用環境で確認した値に置き換えます。開始には自己管理 LAN またはループバック経路と、利用者による非課金の確認が必要です。

~~~json
{
  "kind": "localEvaluationSettings",
  "formatVersion": 1,
  "commandId": "6182f5d8-e2d1-411f-9817-83a8d5824803",
  "connection": {
    "id": "6182f5d8-e2d1-411f-9817-83a8d5824801",
    "name": "自己管理接続",
    "url": "http://127.0.0.1:18743/v1",
    "authMode": "none",
    "revision": 0
  },
  "profile": {
    "id": "6182f5d8-e2d1-411f-9817-83a8d5824802",
    "connectionId": "6182f5d8-e2d1-411f-9817-83a8d5824801",
    "modelId": "local-model",
    "contextLimit": 4096,
    "maxOutput": 512,
    "verification": "Manual",
    "source": "管理者が確認したモデル設定",
    "confirmedAt": "",
    "revision": 0
  },
  "tokenModel": {
    "profileId": "6182f5d8-e2d1-411f-9817-83a8d5824802",
    "profileRevision": 0,
    "connectionRevision": 0,
    "revision": 0,
    "modelName": "local-model",
    "adapter": "OpenAIChatCompletions",
    "inputMethod": "Unavailable",
    "totalOutputConfirmed": false,
    "evidenceSource": "管理者が確認した API 形式"
  },
  "generationTimeoutSeconds": 500
}
~~~

~~~powershell
$connectionId = '6182f5d8-e2d1-411f-9817-83a8d5824801'
$profileId = '6182f5d8-e2d1-411f-9817-83a8d5824802'
& $evalCli --workspace $evalWs config apply --file .\settings.json
& $evalCli --workspace $evalWs route review $connectionId
~~~

`config apply` は接続先とモデルを登録し、実際の revision を返します。変更時には新しい `commandId` と対象の現行 revision を使用します。`route review` は送信先・解決先・認証・平文区分を表示します。表示に同意する場合は端末で確認語を入力します。

`authMode` が `bearer` の場合は、`credential set <接続ID>` を端末で実行します。入力を画面に表示せず、ワークスペース専用の Windows キーストアに登録します。削除は `credential delete <接続ID>` です。

応答確認が必要な場合は `model check <モデルID> --confirm-unmetered` を実行します。固定挨拶と上限の表示を確認し、`send` を入力すると1回送信します。単一 Fresh と比較を同じワークスペースで使う場合は、応答確認の前に単一条件を準備してください。比較だけの場合は、必要に応じて応答確認用の世界が専用カタログ内に作られます。

## 計画を準備し、開始する

比較は [比較計画 JSON v1](LOCAL_EVALUATION.md#比較計画-json-v1) を使います。#243 と同じ大きさで確認するときは反復1、各100正常ターン、間隔60秒を指定します。`plannedEndAt` が過ぎると CLI は開始確認値を発行しません。試行と比較全体の絶対期限は、初回開始時に Native が計画の有限枠から確定します。

単一 Fresh の `kind` は `selectedFreshSingleImport`、`formatVersion` は `1` です。比較と同じ `model`、`expectedLimits`、`plannedEndAt`、`maxTurns`、`turnIntervalSeconds` を指定します。条件配列・差分宣言・住人配列・反復の代わりに `world`、`place`、`soul` の参照を1件ずつ置きます。各参照は `name`、`path`、`formatVersion`、`sha256` を持ちます。相対パスから読み、原文バイト列の SHA-256 を照合します。`prepare-single --plan <file>` で専用カタログに単一条件を登録します。同じ条件は再利用でき、別の単一条件には新規ワークスペースを使います。

~~~powershell
$evalPlan = '.\comparison.json'
$review = & $evalCli --workspace $evalWs preview --plan $evalPlan | ConvertFrom-Json
$review
~~~

定義、順序、送信先、用途別推論、試行・総計上限を確認します。期待値の不一致は `mismatches` に表示されます。開始時には同じファイルを再読込して照合します。

~~~powershell
& $evalCli --workspace $evalWs start --plan $evalPlan --confirm $review.confirmation --confirm-unmetered
~~~

開始コマンドは終了まで前景で待ち、実行 ID と世代を JSON 行で出力します。同じワークスペースを別の端末に指定して、進捗の照会や停止を行えます。

~~~powershell
& $evalCli --workspace $evalWs status '<runId>'
& $evalCli --workspace $evalWs stop '<runId>'
& $evalCli --workspace $evalWs history
~~~

`stop` は停止要求の受付を返します。`status` の終端と `resultPath` で成果物の確定を確認します。前景端末の Ctrl+C でも停止を要求できます。強制終了後の未確定結果は `resume-preview` から再開可否を照会します。

~~~powershell
$resume = & $evalCli --workspace $evalWs resume-preview comparison '<runId>' | ConvertFrom-Json
$resume
& $evalCli --workspace $evalWs resume comparison '<runId>' --confirm $resume.decision.confirmationId --confirm-unmetered
~~~

単一の場合は `comparison` を `single` に置き換えます。`decision.kind` が `publish` の場合は `publish <kind> <runId> --confirm <confirmationId>` で追加生成なしに確定します。再開は初回の ID、絶対期限、使用済み枠、確定済みの記憶とターンを引き継ぎます。

## 結果を照合する

~~~powershell
python -B -m scripts.evaluation.selected_result '<単一の progress.directory>'
python -B -m scripts.evaluation.comparison_result '<比較の progress.directory>'
python -B -m scripts.evaluation.experience '<比較の progress.directory>' --request '<request.json>' --settings '<evaluator-settings.json>' --ballot '<ballot.json>' --output '<未作成の採点出力先>'
~~~

採点の JSON と公開データの例は [体験評価の仕様](EXPERIENCE_EVALUATOR.md) と [合成比較結果の読取](COMPARISON_TUTORIAL.md#5-合成の比較結果を読む) を参照してください。旧成果物も元の場所から対応する reader で読めます。旧通常版の未完試行の内部 DB を調べる場合は、切替前の該当ビルドと当時の保存先を使います。CLI のワークスペースには新しい試行を作成してください。

## 開発時に合成だけで照合する

次の検証は、通常の CLI と通信経路を閉じた合成専用 CLI を使います。スクリプトが新規一時領域に単一・比較 JSON、原文と SHA-256 を生成します。

~~~powershell
cargo build -p mederium-desktop --locked --no-default-features --features local-evaluation-cli --bin mederium-local-evaluation --target-dir target/issue-283-native
cargo build -p mederium-desktop --locked --no-default-features --features local-evaluation-fixture --bin mederium-local-evaluation --target-dir target/issue-283-fixture
python -B -m scripts.evaluation.check_local_cli --native-bin target/issue-283-native/debug/mederium-local-evaluation.exe --fixture-bin target/issue-283-fixture/debug/mederium-local-evaluation.exe
~~~
