# Issue #222 オフライン体験評価器 v1

Windows のローカルファイル用 CLI。通常版の正規 Fresh 比較が出力する旧集合 v1／試行 v3 と、v4 の初回・再開世代を比較 reader で照合し、その後に選択した規則を適用する。対象は許諾済みの公開イベント・確定ターンと版付き設定索引。単一 v1/v2/v4 と固定 Garden は各専用 reader を使う。再開済みの子試行は JSON の `resume` に世代と再開前の正常数を記録する。正常数・採点分母・根拠 ID は同じ試行の累積公開範囲から扱う。[設計](EXPERIENCE_EVALUATION_DESIGN.md) · [合成素材](EXPERIENCE_EVALUATION_FIXTURES.md) · [初回比較準備案](EXPERIENCE_COMPARISON_PLAN.md)

## 実行

PowerShell で評価器の worktree を開き、絶対パスを指定する。`--output` は、既存の出力用親ディレクトリ内の新しい名前を選ぶ。出力先は Windows のドライブ文字で始まるローカル固定ドライブ上の絶対パス。出力名の存在確認と入力読込に先立ち、ドライブ種別と親ディレクトリ列を確認し、親を固定する。UNC、デバイス・拡張パス、ネットワークドライブ、存在しない親、再解析ポイントを含む親は拒否する。比較親ディレクトリの配下には出力できない。各入力は固定の公開成果物または指定した JSON に限る。

```powershell
python -B -m scripts.evaluation.experience $comparison --request $request --settings $settings --ballot $ballot --output $output
```

`--settings` と `--ballot` は任意。機械的な明示沈黙率は依頼ファイルだけで実行できる。5軸・活動・既存8指標で評定票がなければ未評価欄が出る。別の固定評定票を照合するときは `--calibration-ballot` を追加する。成功時は `report.json` と `report.md` を新規ディレクトリに発行する。終了コード 0 はレポートの作成成功を表す。比較の成立は `comparisonEligible` と規則別の `descriptive` で確認する。入力・出力境界の拒否は終了コード 3 と短い理由コードで返る。

## JSON v1 契約

各 JSON は UTF-8。重複キーを拒否する。`comparisonId` と `planSha256` を成果物と照合する。固定合成の生成手順は後述。

| ファイル | 内容 |
| --- | --- |
| `request.json`（64 KiB 以下） | `formatVersion: 1`、集合 ID、計画 SHA、`material`（`synthetic`／`generated`）、承認の参照 `approvalRef`、計画と同一の `publicScope`、全スロットの `trials`、実行する `rules`。各試行は `trialId` と任意の `first,last`（両端を含む。省略時はその試行の全計画ターン）。規則は `id,version` を指定する。承認参照は承認済み資料へたどるための記録。許諾の真偽は運用で確認する。 |
| `settings.json`（256 KiB 以下） | `formatVersion: 1`、集合 ID、計画 SHA、版付き `sections`。各節の `id,kind,condition,residentKey,sourceRevision,bodySha256,firstLine,lastLine` を保持する。WORLD/PLACE の `condition` は A/B、`residentKey` は null。共通 SOUL は `condition` が null、住人キーを指定。本文の UTF-8 SHA-256 と1始まりの行範囲を計画の実効本文に照合する。出典版は提供者が記録する。 |
| `ballot.json`（2 MiB 以下） | `formatVersion: 1`、集合 ID、計画 SHA、`packetId,reviewer,settingsSha256,reviews`。設定索引はファイル全体の SHA-256 で照合する。各評定は `trialId,rule,version,window,status,rows`。窓は `[first,last]`。状態は `reviewed`（窓内を確認済み）、`partial`（確認が途中）、`failed`（評定失敗、行なし）。各行の `id,label,reason,events,settings` は機会 ID、ラベル、短い裁定理由、根拠イベント ID 群、設定節 ID 群。原文の貼り付けは避ける。別の評定票も同じ契約を使う。 |

5軸は `world-fit`、`place-fit`、`world-use`、`place-use`、`overadaptation`。整合は `consistent`／`contradiction`、活用は `meaningful`／`mention-only`／`natural-nonuse`、過剰適応は `natural`／`excessive`。共通で `unknown`／`excluded`／`unreviewed` を使える。過剰適応の ID は計画1ターン目から10ターン単位の `1-10` など。計画の最後の窓は実際の長さを示し、承認範囲で切れた窓と資料欠測のある窓を別状態にする。発話も行動もない完備窓は機械的に適用外。発話・行動があっても設定との関係の有無は人が評定する。各評定のイベント根拠はすべて指定の窓内に収める。窓外イベントが混ざった試行では過剰適応が `failed` となり、A/B の当該規則の集約と差は算出しない。

- `activity` の `detail` は `ordinal,start,goal,origin,originRef,participants,continuity,marks`。発端の出所が分かる場合は許諾済み計画・運用記録の参照を入れる。公開成果物に話題投入が記録されないため、機械照合だけでは出所を確定できない。活動 ID は確認できた先頭イベントと当該行内の通番から派生する。各 `mark` は `kind,events` で、提案・計画・合意・着手・局所/全体進展・反復・休止/再開・完了主張・到達と確認・放棄・中断・遷移・継続を記録する。終点情報と終了ラベルは独立。`topic-only` は `detail: null` とし、活動の閉鎖分母に入らない。[固定票の例](../../scripts/tests/experience_evaluation_material.py)
- `legacy-eight` は `speech-repetition`、`new-information`、`spontaneous-topic`、`speaker-identification`、`spontaneous-action`、`memorable-episodes`、`recurrence`、`return-intent`。各指標 ID と `measured`／`unknown`／`unreviewed` を使う。複数の出来事を個別記録するときは `recurrence:1` のように区別する。率の分母は全発話、または話者伏せで実際に評定した発話。話者識別は `detail.assessed`、継続意欲は `detail.rating` に1〜5と共通の質問に対する理由を記録する。他の `detail` は null。自発行動には公開行動の変化を使い、過去の再登場は元イベントと後の発話を順に指定する。[既存8指標の正本](../verification/CONVERSATION_EXPERIENCE_V2.md#先行の比較手順と-89-の8指標)
- `silence` は確定正常ターンを分母とし、有効な明示沈黙イベントがあるターンを1件と数える。発話がないことだけでは沈黙に算入しない。

### 出力と校正

正本の JSON は確定ターン、公開イベントの参照列、全体／試行／評定の状態、版と照合値、評価軸の分母・内訳、打ち切りと欠測、根拠を保持する。同じ入力バイトと評価器ソースから同じ出力が得られる。出典は集合・試行に限定され、イベント参照には試行 ID・event ID・turn ID・ターン番号・sequence・住人キー・観測の種類がある。公開発話、公開行動表示、実装上の公開参加状態を識別する。観測の種類を、盤面・数量・物の移動の検証済み事実へ変換しない。報告書は公開本文・設定本文・接続先を転載しない。

各軸は判定済み、判断不能、適用外、未評価を別に数える。観測できない機会の数は推定せず、欠測ターン数を報告する。正規比較は解決済み集合と全試行の正常完了・全計画窓を要する。確定した部分窓は診断に使う。試行ごとの率と分母を先に示し、適格な規則は条件ごとの合計分子・分母、試行値の範囲、B−Aを出す。分母0では率は null。固定票のない意味判断に点を補わない。

`reviewSamples` は版付き固定 seed で試行・区間の前中末・発話/沈黙から抽出する。固定素材では事前に判定基準をそろえ、評価者は期待票を見ず、同じ公開範囲を別々に評定する。評価者の票を裁定前に保存し、同じ機会 ID の対象・ラベル・元イベント・設定箇所を照合する。片方だけの機会、適用外の不一致、ラベルと根拠の不一致を別々に確認する。機会 ID が独立評定で異なる場合は根拠を見て対応表を作り、元票は保持する。別 ID の票2件で機械比較はできるが、評価者の独立性は運用で確認する。固定素材の意図的な差分票は集計経路の検証に使う。断続観察の魅力は人が評価する。

### 合成データの再生成

次の `$scratch` には、書き込み可能なローカルディレクトリの配下で、まだ使われていない絶対パスを指定する。生成器は架空の本文と固定 ID から v3 成果物・索引・期待票を作る。

```powershell
$comparison = python -B -m scripts.tests.experience_evaluation_material $scratch
python -B -m scripts.evaluation.experience $comparison --request "$scratch/request.json" --settings "$scratch/settings.json" --ballot "$scratch/ballot.json" --calibration-ballot "$scratch/calibration.json" --output "$scratch/report"
$report = Get-Content -Raw -Encoding utf8 "$scratch/report/report.json" | ConvertFrom-Json
$report.trials[0].events | Where-Object { $_.turnNumber -eq 3 }
```

別の新規パスに `--case stop`、`unknown`、`storage`、`pending`、`1201`、`clipped`、`ambiguous` を指定できる。停止系と `1201` は依頼と比較成果物のみ。後二者は索引・票を追加し、校正票を省く。Rust の既存1,201イベントテストでは、その exporter が作った公開 JSONL のバイトを評価 CLI に渡し、全 ID・順序・ターン番号を照合する。
