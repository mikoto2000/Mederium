# 旧管理下評価の利用・保守手順

[#198](https://github.com/mikoto2000/Mederium/issues/198) の承認済み範囲は、同一リポジトリ内の隔離実行、成果物管理、固定合成採点、収集なしの正規チェックポイント復元です。実装基点は `d5d8dc41d2328e729e218e6a3c047b9b45bde7ac`。#198 当時は通常版の Tauri コマンド、Rust の実験 worker、製品 DB と公開 wire を変更していません。B1 は `canAdvance=false`、B2 は HOLD です。[B1 の拒否契約](../experiment-harness-phase4-b1/EXECUTION_DENIAL.md)

| 入口 | 用途 |
|---|---|
| `python -B -m scripts.evaluation` | 管理下の評価実行とレポート |
| `python -B -m scripts.evaluation synthetic --storage-root <絶対パス>` | [固定オフライン Fake 評価の読み取り専用プレビュー](SYNTHETIC.md) |
| `python -B -m scripts.experiment_harness` | 既存 CLI。従来の非管理・非 fork 試行と管理下試行を扱う。管理下試行の worker 起動・fork には対応表が必要 |
| `python -B -m scripts.evaluation.scoring [ratings.json]` | 固定素材の検証と保存済み合成評定のオフライン採点 |
| `scripts.experiment_harness.research_worker.open_managed` | B1 の管理下 pipe。静的契約照会後に既存の8操作を使う |

通常製品は従来どおりの保存先とキーストアを使います。正規実験 worker は LocalAppData known folder の `dev.mederium.experiment/experiments`、B1 は `dev.mederium.experiment/research-experiments` を使います。評価 journal、採点入力、レポートは操作者が指定した非公開フォルダに置きます。採点に worker、資格情報、ネットワークは不要です。

#225 の Windows オフライン Fake 評価は CLI と Native に同じ保存先を指定できます。[明示ルートの準備、保存先一覧、運用手順](STORAGE_ROOT.md)

#222 の世界・場の体験比較は[オフライン評価器設計](EXPERIENCE_EVALUATION_DESIGN.md)、[固定合成素材の仕様](EXPERIENCE_EVALUATION_FIXTURES.md)、[初回比較準備案](EXPERIENCE_COMPARISON_PLAN.md)を参照します。
- Issue #222 の[オフライン評価 CLI](EXPERIENCE_EVALUATOR.md)と[合成検証記録](EXPERIENCE_EVALUATION_RESULTS.md)。

## Windows worker の登録と起動

保守担当はレビュー済みの固定基点から次のビルドを作成します。承認済みのビルドと対応表は別々の管理元から受け取り、対応表は未検証の worker や成果物から生成しません。対応表と実行物を、他の利用者が書き込めないローカルの固定ドライブ上に保管します。表の `compatibleBuild` は下記ビルドの Cargo build-script 出力から、`binarySha256` は現物から採取します。

```powershell
cargo +1.99.1 build --offline --locked -p mederium-desktop --features experiment-dev --bin mederium-experiment-dev
Get-ChildItem target/debug/build/mederium-desktop-*/output | Select-String MEDERIUM_EXPERIMENT_BUILD
Get-FileHash target/debug/mederium-experiment-dev.exe -Algorithm SHA256
```

表はバージョン1の JSON です。digest と指紋は小文字64桁で記録します。

```json
{
  "version": 1,
  "gitSha": "d5d8dc41d2328e729e218e6a3c047b9b45bde7ac",
  "target": "x86_64-pc-windows-msvc",
  "features": ["experiment-dev"],
  "definitionContract": "mederium-resident-memory-v2",
  "productVersion": "0.1.0",
  "schema": 52,
  "compatibleBuild": "<MEDERIUM_EXPERIMENT_BUILD>",
  "binarySha256": "<SHA-256>"
}
```

`--worker` と `--worker-record` には絶対パスを指定します。`MEDERIUM_WORKER_RECORD` でも対応表を指定できます。同じ worker 照合手順が start、resume、監視、資格情報、B1 の管理下起動に適用されます。管理下の正規試行は `scripts.evaluation init` または旧 CLI の `init --managed` で作成します。対応表の環境変数を設定した状態での旧 CLI の `init` も管理下になります。作成時に journal v2 と、その隣の `<journal名>.plan.json` に全計画の digest、実験 ID、試行 ID を確定します。管理下 journal は旧 CLI に切り替えても、worker を起動するたびに確定記録と対応表を照合します。確定記録を journal から再発行する手順はありません。欠落・不一致時は元ファイルを保全してください。

従来の journal v1 は対応表の指定・環境変数なしで旧 CLI の非 fork 操作を継続できます。v1 は作成時の確定記録がないため、管理下の起動・fork には新規の管理下試行が必要です。確定記録は journal と同じ非公開の管理領域で保全し、両方を独立に管理します。ローカルに書込み権限を持つ主体が両方を変更できる場合の真正性はこの方式の保証範囲外です。バイナリは Windows の共有モードで起動完了まで書込み・置換を拒否し、祖先ディレクトリの置換と reparse point を検査します。対応表への信頼はローカルの保管と確認に基づきます。直接 pipe 起動は worker 側の検査を使います。

既存 journal を書込み可能な SQLite 接続で開く前に、ファイルの入れ替えを防止したうえで SQLite ヘッダーから管理区分を読み取ります。v2 は副作用のない読み取りで計画確定記録を確認し、worker を使う操作では対応表・実体・静的契約を確認します。同時実行による一時的な rollback journal は短時間だけ非書込みで再確認します。v2 の回復用 rollback journal、WAL、SHM が残る場合は `SourceJournalUnsettled` で止まり、DB 本体と回復用ファイルを保持します。従来の v1 の正規非管理操作は、管理下の記録がないことと、worker を使う場合は静的契約を確認したうえで、通常の SQLite 回復を行えます。

管理下 v2 の `status`、`artifacts`、`events`、`report` は Windows 標準 SQLite VFS の短い読取り専用トランザクションで、計画と進捗、操作、照合に必要な受領記録を同じ確定済み状態から取得します。接続とロックを解放した後、取得済みの状態を用いて成果物の照合と出力を行います。rollback 形式の確認から SQLite が共有ロックを取得するまでは、同じ DB ファイル上の Windows 共有ロックで WAL への切替を防ぎます。回復用ファイルが残る状態では出力せず `SourceJournalUnsettled` で止まります。読取トランザクション完了後に `events` と `report` の出力ファイルを排他的に作成します。既存の出力ファイルと元 journal は保全されます。[SQLite の分離保証](https://www.sqlite.org/isolation.html)

## 合成の正規チェックポイントを復元する

PowerShell 7 で、準備済みの worker、対応表、作成済みの空の非公開検証フォルダの絶対パスを先に変数 `$worker`、`$record`、`$trialDir` に設定します。次の手順は既存の素材から収集指定のない固定 Fake 計画を作ります。

```powershell
$plan = Get-Content scripts/experiment_harness/examples/fake-600.json -Raw | ConvertFrom-Json -AsHashtable
$plan.experimentId = [guid]::NewGuid().ToString()
$plan.setup.Remove('baselineEvidence')
for ($index = 0; $index -lt $plan.phases.Count; $index++) {
    $phase = $plan.phases[$index]
    $phase.target = $index + 1
    $phase.options.observeAt = @($phase.target)
    $phase.options.Remove('capture')
}
$definition = Join-Path $trialDir 'plan.json'
$parent = Join-Path $trialDir 'parent.sqlite'
$child = Join-Path $trialDir 'child.sqlite'
$plan | ConvertTo-Json -Depth 30 | Set-Content -LiteralPath $definition -Encoding utf8NoBOM
$approvedWorker = @('--worker', $worker, '--worker-record', $record)
python -B -m scripts.evaluation validate $definition
python -B -m scripts.evaluation init $definition $parent
python -B -m scripts.evaluation start $parent --through-phase 1 @approvedWorker
python -B -m scripts.evaluation fork $parent $child --phase 1 @approvedWorker
python -B -m scripts.evaluation resume $child @approvedWorker
python -B -m scripts.evaluation artifacts $child
python -B -m scripts.evaluation report $child
```

親は停止済み、フェーズ境界で一時停止中、または完了済みで、対象フェーズの確定 receipt が必要です。WAL、残留 journal、処理中の操作がある場合は拒否します。親子の全計画を収集なしとし、既存の `fake-600.json` をそのまま使う場合は非 fork で実行します。承認付き Fake と HTTPS の後続フェーズには、既存の凍結条件に従った子専用の grant と、必要な別割当を使います。親の承認と台帳は切替元の照合に使います。HTTPS は既存フィクスチャのループバックで検証します。

fork の順序は worker 対応表・実体、元 journal の計画と作成時の独立した確定記録、操作・receipt、Native の元 receipt と manifest・状態ファイル、静的契約照会、子 journal・owner lock、既存 Native 復元です。静的契約照会の不一致では子を作成しません。Python は元 journal と元 Native DB を書込み・復旧なしで読み、Native は復元時の検査を行います。Native の初期化 digest とハーネスの全計画 digest は別の値です。Fake と HTTPS の全計画を元 journal と作成時の確定記録で照合し、HTTPS ではスナップショットの凍結計画も照合します。

## 採点・成果物の来歴

固定採点器・テスト・素材の7ファイルは [採点索引](../../scripts/evaluation/scoring/index.json) に記録します。出所は [固定研究ツリー](https://github.com/mikoto2000/Mederium/tree/6faa2e7a27e4778f009d0f3d29f7ab1cfab3860f/verification/memory-comparison-phase3e3b) です。旧実験手順と判断は固定 SHA と現行の [研究文書](../../verification/memory-comparison-phase3e3b/README.md) から参照します。採点が比較するのは同じチェックポイントの両方にある評定です。点数、対応件数、欠測 ID、対応0件の null、重複・不正点の拒否は固定版のままです。`ratings.json` はレビュー済みの合成評定だけを含め、`baseline` と `candidate` の下にチェックポイント文字列ごとの `{"id": "...", "score": 0.5}` 配列を置きます。

```powershell
python -B -m scripts.evaluation.scoring
$ratings = Join-Path $trialDir 'ratings.json'
python -B -m scripts.evaluation.scoring $ratings
python -B -m unittest discover -s scripts/evaluation/scoring/memory-comparison-phase3e3b -p test_score.py
```

成果物管理は `artifacts` の検証、`events` の順序付き JSONL、`report` の確認と排他的出力を提供します。通常製品と standalone worker の厳密な複数ターン等価性は時計・乱数の固定条件を満たさないため未判定です。standalone では起点、正常完了数、停止・再開、収集なしの継続、親子台帳の境界を確認します。Native の決定的 fixture は対応する固定入力の範囲で判断します。

## 検証と切り戻し

`MEDERIUM_TEST_WORKER` と `MEDERIUM_WORKER_RECORD` を設定し、以下を専用 worktree で実行します。長時間検証は合成の非 fork 600 ターンです。

```powershell
python -B -m unittest discover -s scripts/tests -p 'test_experiment*.py'
python -B -m unittest discover -s scripts/tests -p 'test_research*.py'
$env:MEDERIUM_TEST_600 = '1'
python -B -m unittest -v scripts.tests.test_experiment_campaign_acceptance
$env:RUST_MIN_STACK = '8388608'
cargo +1.99.1 test --offline --locked -p mederium-desktop --features experiment-dev --lib --test experiment_worker
```

切り戻しは、固定基点の旧 launcher、同じ基点の検証済み worker、固定研究 SHA と切替前の文書索引を一組で使います。保守担当は不一致、境界違反、説明できない差、参照欠損があれば新規の起動を止めます。進行中の試行、Unknown、元 journal と台帳を元の所有者のまま保全し、既存試行の上書きや異なる版での途中再開を避けます。旧 checkout での確認は別の隔離試行を作成して実施します。切替は独立 GO、対応表と保管物の確認、所有者のマージ承認後に進めます。

関連する既存要件は R23/AC55、R33/AC95–100、AC114・115、R43/AC124–127、B1 IR-06。要件・IMP の採否変更はありません。追加のライブラリ依存はありません。採点器と固定素材は同リポジトリの MIT ライセンス下の固定 Git blob を使用します。[MIT License](../../LICENSE)
