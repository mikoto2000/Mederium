# 初めての2条件比較と体験評価

[Issue #243](https://github.com/mikoto2000/Mederium/issues/243) の「日常ラウンジ」と「マイクラ肝試し」を題材に、切替前の通常版での独立 Fresh 比較と結果の採点を記録しています。接続設定なしで合成評価を試したら、[合成の比較結果を読む](#5-合成の比較結果を読む)へ進むと、公開ファイルの読取からレポート確認まで練習できます。

#243 の実比較、人間校正、707e を含む実環境確認は未実施です。実際の定義の利用・保存、送信、公開範囲、試行の開始は別途承認が必要です。

[#283 の CLI 手順](CLI_EVALUATION.md) では、専用ワークスペースから固定合成、比較計画の確認、別端末での停止、再開と結果照合を行います。以下の画面操作は #283 切替前の通常版が対象です。reader と採点コマンドは CLI の成果物にも使えます。

## 1. Windows で準備し、固定合成評価を試す

Windows x64、Git とリポジトリへのアクセス、Node.js 24、Rust 1.99.1（MSVC）、MSVC C++ Build Tools と Windows SDK、WebView2 Runtime、reader・評価器用の Python 3.11 以上を用意します。既存の観察環境から分離したチェックアウトを使い、`git rev-parse HEAD` で対象版を記録します。PowerShell でリポジトリ直下から起動します。[開発ガイド](../../DEVELOPMENT.md#起動とビルド)

```powershell
npm ci --ignore-scripts
if ($LASTEXITCODE -ne 0) { throw '依存の準備に失敗しました' }
npm run tauri dev
```

**箱庭 → 合成評価** を開き、「庭 v1」、最大2ターン、費用0、送信先なし、画面に出る `local-evaluation` の保存先を確認します。Debug は worktree 別の開発領域、Release は通常アプリデータ領域の配下を使います。[開発保存先](../verification/DEVELOPMENT_STORAGE.md)

1. **評価を開始** し、結果ファイル欄で `result.json` の親フォルダーを確認します。正常完了では1ターン目に発話、2ターン目に明示沈黙があり、両ターンに公開行動があります。
2. 別の合成試行で実行中に **評価を停止** すると、受理済みターンの境界で停止します。停止操作より先に2ターンが終わった場合は正常完了です。
3. リポジトリ直下で、以下のパスを各試行について結果ファイルの親フォルダーに差し替えます。JSON の `completion.state` で `completed`、`stopped`、`interrupted` を区別します。開始記録だけなら未確定です。[固定合成の出力契約](LOCAL_EVALUATION.md#結果ファイルを読む)

```powershell
$trial = 'C:\path\to\local-evaluation\trial-id'
python -B -m scripts.evaluation.local_result $trial
$LASTEXITCODE
```

## 2. 承認後の接続とモデルを準備する

以下は #243 の実比較に向けた操作です。候補の DeepSeek V4.1 Flash 1214 の配備、実効推論設定、707e が使える時間、転送先と非課金条件は未確認です。運用者と許諾・利用枠を確認してから進みます。

1. **接続とモデル** で **接続先を追加** を開き、自己管理 LAN／ループバックの実効 API ベース URL と必要な認証を確認して **接続先を保存** します。**送信先を承認** で実際の経路、転送先、送る本文と認証の範囲を確認します。必要な **外部送信を有効にする** の操作も、許諾の範囲で行います。
2. **モデルを登録** で実際のモデル ID を登録し、**API形式とモデル情報を確認** で接続先が対応する互換 API 形式を選びます。入力はローカルで計数し、**世界のトークン予算に計上する** を有効にします。判断・発話・記憶整理の用途別推論設定、文脈上限・総出力上限・生成タイムアウト、使用量（usage）の報告を運用者と照合します。
3. 隔離した箱庭にサンプル等の世界を登録し、登録が反映されてから、対象の接続・モデルの **モデルの応答確認へ** で送信先と上限を確認します。応答確認は固定の挨拶をネットワーク送信するため、通信の許可を得たうえで実行します。設定変更後は承認・応答確認の状態を再確認します。[通常の準備と応答確認](../../README.md#観察をはじめる準備) · [比較に必要な条件](LOCAL_EVALUATION.md#2条件を比較する)

## 3. 承認された A/B 比較を設定して実行する

**箱庭 → 設定済みの箱庭で評価 → 評価方法 → 2条件の比較評価** を開きます。以下の名前・本文例は架空です。実際の比較では許諾済みの原本と確定した版を使い、各試行を履歴・記憶のない Fresh として始めます。

| 画面の項目 | #243 の候補 | 架空の入力例 |
| --- | --- | --- |
| **条件 A の世界と場** | 「いつもの日常」の WORLD とラウンジの PLACE | A WORLD「海辺の町」／「住人は夕方に集まって近況を話す。」、A PLACE「談話室」／「窓際に丸いテーブルがある。」 |
| **条件 B の世界と場** | 独自のマインクラフト WORLD と肝試しマップの PLACE | B WORLD「ブロックの谷」／「日が沈むと道が暗くなる。」、B PLACE「廃坑の入口」／「松明の道をたどると鐘のある広間に着く。」 |
| **条件間で変える定義** | WORLD と PLACE の両方 | WORLD と PLACE の両方を選択 |
| **共通の3住人** | A/B で同じ3人・同じ SOUL | アカリ「先に歩くが、仲間を待つ。」、スズ「見つけたことを短く伝える。」、ナギ「困ったら道順を尋ねる。」 |
| **比較で使う共通モデル** | 確認済みの登録モデルを1件 | 運用者が確認したモデルを選択 |
| **条件ごとの反復**／**各試行の正常ターン数**／**ターン間隔（秒）** | 1回／100／60 | この候補では A1 → B1 の順で1試行ずつ |

WORLD・PLACE・SOUL はそれぞれ「名前」と「本文」を入力します。世界・場・住人3人が登録済みなら **現在の定義を転記** で比較フォームにコピーし、必要な欄を編集できます。WORLD と PLACE を同時に変えるため、結果は両条件の探索的な体験差として扱います。[初回比較準備案](EXPERIENCE_COMPARISON_PLAN.md)

[開始前の校正手順](#243-の開始前に校正を記録する)に沿って、校正方法と採用規則の版、固定合成票での校正結果を記録します。

1. **比較条件を確認** を開き、**実効の WORLD・PLACE・SOUL**、差分、実行順、モデル・接続・契約の版、用途別推論設定、ローカル概算、送信内容、公開収集範囲と保存先を確認します。100正常ターンの場合は最大2,136要求/試行、合計4,272要求です。トークン枠と製品期限は実効の文脈上限・タイムアウト等から計算された画面値を使います。[比較の資源上限](LOCAL_EVALUATION.md#比較の資源上限)
2. 費用上限は **0（自己管理・非課金の場合）** を確認します。金額入力欄はありません。費用が算定不可、接続・モデルの条件が不足、または送信・収集の内容が許諾と合わない場合は確認に戻ります。運用上の停止時刻までの枠が取れない場合は、開始前に両条件の目標を同じ数へ短縮します。変更後は **比較条件を確認** を開き直します。
3. 開始の承認を得たら **この自己管理接続と転送先で課金されないことを確認しました** を選び、**この条件で比較評価を開始** を押します。**比較試行** で A1/B1 の状態と正常ターン数を確認します。A1 の正常完了と結果の確定を確認してから B1 が始まります。
4. 終える必要がある場合は **比較評価を停止** を押します。後続試行は未開始に留まります。期限・電源イベント・上限・異常、Unknown、使用量報告の欠測、精算・公開保存・DB 解放を確認できない場合も後続へ進みません。未解決の比較が残る場合は原本を保全し、状態を確認します。再起動での自動継続と同じ実行 ID の自動再送はありません。

途中で止めた比較は、評価履歴の **再開条件を確認** から同じ比較 ID を選びます。A が途中なら A を続け、引渡しを確定してから B を開始します。B が途中なら A の公開済み結果を参照します。開始時の期限と累計使用量は保持されます。[再開の操作と公開世代](LOCAL_EVALUATION.md#保存した試行を再開する)

## 4. #243 の実比較結果を読んで採点する

承認済みの実比較を終えたあとに、この節を使います。画面の **保存先** に出る `comparison-result.json` の親フォルダー、または未確定時に表示される集合フォルダーを `$realComparisonDir` に設定します。その親の直下に、集合フォルダーと試行フォルダーが並びます。集合の `comparison-started.json` と確定済みの `comparison-result.json`、実施した試行の `selected-started.json`、`selected-result.json`、`public-events.jsonl` を一組で扱います。公開物にも定義本文が入るため、共有前に許諾を確認します。[公開成果物の構成](LOCAL_EVALUATION.md#v4-公開結果)

リポジトリ直下の PowerShell で実行します。例のパスは承認済みの集合フォルダーに差し替えます。

```powershell
$realComparisonDir = 'C:\path\to\local-evaluation\comparison-id'
$readerJson = python -B -m scripts.evaluation.comparison_result $realComparisonDir
$readerExit = $LASTEXITCODE
if ($readerExit -ne 0) {
    $readerJson
    throw "比較結果 reader の終了コード $readerExit"
}
$read = $readerJson | ConvertFrom-Json
$read.manifest.result | Format-List state, resolved
$read.manifest.result.trials | Format-Table condition, repetition, state, normalTurns, maxTurns
$read.public | ForEach-Object {
    $trialReport = $_.report
    "試行 $($trialReport.condition)$($trialReport.repetition)"
    $trialReport.result.completion | Format-List state, normal, missing, databaseReleased
    $trialReport.result.usage | Format-List requests, knownTokens, unknown, unconfirmedReportedUsage, settled
}
```

`completed` と `resolved` が揃い、A1・B1 が目標正常数に達したこと、欠測0、DB 解放済み、Unknown と未確認使用量が0、精算済みを確認します。終了コード0はファイルの照合成功です。停止・異常・未確定の見分け方は[次節](#5-合成の比較結果を読む)の状態説明を参照してください。

採点では、許諾された公開物に合わせて自分で作成した JSON を使います。[評価器の JSON 契約](EXPERIENCE_EVALUATOR.md#json-v1-契約)

- **request.json** に集合の `comparisonId` と `planSha256`、`material: "generated"`、承認の参照 `approvalRef`、計画と同じ `publicScope`、全試行の ID と許諾された評価窓、開始前に採用した規則の ID と版を記入します。
- **settings.json** に実効定義の出典版、設定節 ID、行範囲、対応する定義本文の SHA-256 を記入します。
- **ballot.json** に設定索引ファイルの SHA-256、試行・規則・窓、判定、短い根拠、公開イベント ID と設定節 ID を記入します。

次のパスはすべて例です。承認済みの入力に差し替え、出力は比較の評価保存ルート（集合フォルダーの親）の外にある、ローカル固定ドライブ上の既存親フォルダー内に新しい名前で指定します。

```powershell
$realRequestPath = 'C:\path\to\approved-inputs\request.json'
$realSettingsPath = 'C:\path\to\approved-inputs\settings.json'
$realBallotPath = 'C:\path\to\approved-inputs\ballot.json'
$realReportDir = 'C:\path\to\separate-existing-parent\first-comparison-report'
python -B -m scripts.evaluation.experience $realComparisonDir --request $realRequestPath --settings $realSettingsPath --ballot $realBallotPath --output $realReportDir
if ($LASTEXITCODE -ne 0) { throw '体験評価器が入力または出力先を受理しませんでした' }
$realReport = Get-Content -Raw -Encoding utf8 (Join-Path $realReportDir 'report.json') | ConvertFrom-Json
$realReport | Format-List state, resolved, comparisonEligible
Get-Content -Encoding utf8 (Join-Path $realReportDir 'report.md')
```

集計の読み方と根拠のたどり方は[合成レポートの例](#6-合成素材を採点してレポートを読む)で確認できます。

## 5. 合成の比較結果を読む

練習ではリポジトリ直下の PowerShell で以下を実行します。例のパスを、固定ローカルドライブ上の書き込める既存フォルダーに差し替えます。`$scratch` はまだ存在しない子フォルダーで、生成器が `source` に集合と兄弟試行、`source` と並ぶ位置に採点用の JSON を作ります。生成器は確定済みの架空の公開ファイルを組み立てます。

```powershell
$parent = (Get-Item -LiteralPath 'C:\path\to\existing-folder').FullName
$scratch = Join-Path $parent ('comparison-practice-' + [guid]::NewGuid().ToString('N'))
$syntheticComparisonDir = python -B -m scripts.tests.experience_evaluation_material $scratch
if ($LASTEXITCODE -ne 0) { throw '合成素材の作成に失敗しました' }
```

集合フォルダーを reader に渡します。次の正常例は A1・B1 ともに12正常ターンです。

```powershell
$readerJson = python -B -m scripts.evaluation.comparison_result $syntheticComparisonDir
$readerExit = $LASTEXITCODE
if ($readerExit -ne 0) {
    $readerJson
    throw "比較結果 reader の終了コード $readerExit"
}
$read = $readerJson | ConvertFrom-Json
$read.manifest.result | Format-List state, resolved
$read.manifest.result.trials | Format-Table condition, repetition, state, normalTurns, maxTurns
$read.public | ForEach-Object {
    $trialReport = $_.report
    "試行 $($trialReport.condition)$($trialReport.repetition)"
    $trialReport.result.completion | Format-List state, normal, missing, databaseReleased
    $trialReport.result.usage | Format-List requests, knownTokens, unknown, unconfirmedReportedUsage, settled
}
```

- **正常完了** は `manifest.result.state` が `completed`、`resolved` が `true`、全試行が目標数に到達し `completion.missing` が0、`databaseReleased` が `true` の状態です。`usage.unknown` と `unconfirmedReportedUsage` が0、`settled` が `true` であることも確認します。
- **停止や異常の確定記録** は reader が終了コード0を返すことがあります。試行状態、正常数・欠測、`usage` と後続の `unstarted` を確認し、部分結果は診断に使います。Unknown（通信結果が未確定）と使用量報告の欠測はそれぞれの欄で確認します。
- **開始のみ** は終了コード3と `state: unconfirmed`、不正・不足した入力の拒否は終了コード3と `error` です。発話・行動・参加・退出・明示沈黙は公開イベントで確認し、欠測は試行状態と欠測ターン数で確認します。

異常系を練習する場合は毎回新しい `$scratch` を割り当て、生成コマンドに `--case stop`、`--case unknown`、`--case storage`、`--case pending` のいずれかを加えます。最後のケースは終了コード3を確認する例です。合成の詳細は[固定合成素材の仕様](EXPERIENCE_EVALUATION_FIXTURES.md)を参照してください。

## 6. 合成素材を採点してレポートを読む

前節の**正常例**で生成した入力をそのまま使い、下表の値を確認します。[評価器の JSON 契約](EXPERIENCE_EVALUATOR.md#json-v1-契約)

| ファイル | 照合する値 |
| --- | --- |
| `request.json` | 集合の `comparisonId` と `planSha256`、`material`（練習は `synthetic`、実試行の生成物は `generated`）、承認記録の参照 `approvalRef`、計画と同じ `publicScope`、全試行の ID と対象ターンの窓、規則の ID と版。練習は規則 `silence` v1 など、各試行の1〜12ターンを指定します。 |
| `settings.json` | 承認済みの実効定義に対する設定節の索引。例えば `A-P1` は条件 A の PLACE、出典版 `fixture-v1`、1行目を示し、PLACE 本文全体の UTF-8 SHA-256 と照合します。 |
| `ballot.json` | 設定索引ファイルの SHA-256、試行 ID、規則と版、窓、評定状態、各機会の判定と理由、根拠イベント ID、設定節 ID。例えば A1 の `place-fit` の `return` は3ターン目の行動と発話、節 `A-P1` を根拠に `consistent` とします。 |

`$scratch/report` は既存の比較素材ディレクトリ `source` の外にある新規出力先です。正常例には、評定の一部を意図的に変えた校正用の合成票もあります。

```powershell
python -B -m scripts.evaluation.experience $syntheticComparisonDir --request "$scratch/request.json" --settings "$scratch/settings.json" --ballot "$scratch/ballot.json" --calibration-ballot "$scratch/calibration.json" --output "$scratch/report"
if ($LASTEXITCODE -ne 0) { throw '体験評価器が入力または出力先を受理しませんでした' }
$report = Get-Content -Raw -Encoding utf8 "$scratch/report/report.json" | ConvertFrom-Json
$report.comparisonEligible
$report.comparison.silence.status
Get-Content -Encoding utf8 "$scratch/report/report.md"
```

`report.json` と `report.md` で、集合の状態、正常数・欠測、`comparisonEligible`、規則別の `descriptive`（記述的比較）または `diagnostic-only`（診断のみ）を読みます。正常例の比較は成立し、明示沈黙率は A/B とも確定12ターン中2件です。5評価軸（世界／場の整合と活用、過剰適応）、活動（開始・進行・完了・遷移）、既存8指標の内訳は個別に読み、分母と、判定・判断不能・適用外・未評価を確認します。自然な沈黙は確定した観測です。欠測や記録のない活動終点は別に確認します。

根拠を確認するには、票の A1・`place-fit`・`return` から、レポート内の該当行を開きます。次の例ではレポートのイベント ID を使って兄弟試行の JSONL を照合し、索引の設定節を取り出します。

```powershell
$a1 = $report.trials | Where-Object { $_.condition -eq 'A' -and $_.repetition -eq 1 }
$row = $a1.rules.'place-fit'.rows | Where-Object { $_.id -eq 'return' }
$row | ConvertTo-Json -Depth 6
$eventsPath = Join-Path (Split-Path -Parent $syntheticComparisonDir) ($a1.trialId + '/public-events.jsonl')
Get-Content -LiteralPath $eventsPath -Encoding utf8 |
    ForEach-Object { $_ | ConvertFrom-Json } |
    Where-Object { $_.eventId -in $row.evidence.eventId }
$settings = Get-Content -Raw -Encoding utf8 "$scratch/settings.json" | ConvertFrom-Json
$settings.sections | Where-Object { $_.id -in $row.settings.id }
```

票がない場合は意味判定が未評価になり、明示沈黙率は request の機械規則だけで算出できます。前節の停止・Unknown・保存異常・開始のみの合成変種は request だけを `--request` に渡し、新規 `--output` を指定します。出力が作成された場合も `comparisonEligible` は `false` です。

### #243 の開始前に校正を記録する

1. 採用する規則の ID・版、対象例と窓、評定者と校正方法を決めます。本人1名が固定合成の期待票と照合する方法、または2名が独立に評定する方法を選び、実施した範囲を記録します。
2. この節の正常な固定合成素材と設定索引を使い、期待票を見る前に対象を評定します。2名の場合は同じ素材・窓・規則で別々に票を作ります。元票を保存し、1名の場合は固定期待票、2名の場合は独立したもう一方の票と、機会の採否・ラベル・根拠を照合します。ID が異なる機会は根拠を見て対応を記録します。
3. 開始前の記録に、対象素材・版、規則の ID・版、評価窓、評定者数と方法、一致・不一致の件数と代表例、裁定、未評価や残った判断のばらつき、採用した基準を残します。固定の `calibration.json` による CLI の照合は機械処理の練習です。#243 の人間校正と実比較は未実施です。[レポートと校正の契約](EXPERIENCE_EVALUATOR.md#出力と校正)
