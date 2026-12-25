# 通常版の評価を使う

固定の合成評価で操作を試し、登録済みの定義で住人1人を評価したり、同じ3人で2つの世界・場の条件を比べたりできます。各試行は専用の保存先を使います。アプリの起動方法は[開発ガイド](../../DEVELOPMENT.md#起動とビルド)を参照してください。

| 目的 | 「箱庭」から開始・停止する | 結果を読む |
| --- | --- | --- |
| 接続設定なしで試す | **合成評価** → **評価を開始**。世界の登録前から「庭 v1」を最大2正常ターン、費用0、送信先なしで試せます。**評価を停止** で受理済みターンの境界で停止します。[手順](LOCAL_EVALUATION.md) | 試行フォルダーを `scripts.evaluation.local_result` に渡します。[`started.json` と `result.json`](LOCAL_EVALUATION.md#結果ファイルを読む) |
| 設定済みの箱庭で住人1人を評価する | **設定済みの箱庭で評価 → 評価方法 → 単一住人の評価**。住人・モデル・1〜100正常ターンを選び、**条件を確認** → **この条件で評価を開始**。現在の WORLD・PLACE と選んだ SOUL を空の試行状態で使います。停止は **選択評価を停止**。[手順](LOCAL_EVALUATION.md#設定済みの箱庭で評価する) | 試行フォルダーを `scripts.evaluation.selected_result` に渡します。[`selected-started.json` と `selected-result.json`（v1/v2/v4）](LOCAL_EVALUATION.md#設定済みの箱庭で評価する) |
| 同じ3人・同じモデルで A/B を比較する | **設定済みの箱庭で評価 → 評価方法 → 2条件の比較評価**。共通の SOUL・モデル、A/B の WORLD・PLACE、変更対象を指定し、**比較条件を確認** → **この条件で比較評価を開始**。各1〜2反復、各1〜100正常ターンを独立した Fresh 試行として固定順で実行します。停止は **比較評価を停止**。[手順](LOCAL_EVALUATION.md#2条件を比較する) | 集合フォルダーを `scripts.evaluation.comparison_result` に渡します。[比較集合と子試行の v4 成果物](LOCAL_EVALUATION.md#v4-公開結果) |

単一・比較の開始には通常の送信経路の承認と、自己管理の接続先・転送先で課金されないことの確認が必要です。保存先は画面の表示を確認してください。reader が終了コード0を返したら、結果内の完了状態と正常ターン数を確認します。

保存済みの単一・比較は、**保存済みの評価を見る → 再開条件を確認** から同じ試行の続行を承認します。[途中再開の利用手順](LOCAL_EVALUATION.md#保存した試行を再開する) · [設計と #253 との共有契約](RESUME_DESIGN.md)

## 比較結果をオフラインで採点する

`scripts.evaluation.experience` に比較集合のフォルダー、許諾と規則を指定した request、必要に応じて設定索引と評定票を渡します。比較の公開物を照合し、新しい出力フォルダーに `report.json` と `report.md` を作ります。reader と評価器はアプリや評価 worker を起動せず、DB や接続先を開きません。評価器の入力は旧比較 v1/v3 と、v4 の初回・再開世代です。固定の「庭 v1」と単一住人の v1/v2/v4 は表の各 reader で確認できます。[評価器の実行と入力契約](EXPERIENCE_EVALUATOR.md)

初めての場合は[比較チュートリアル](COMPARISON_TUTORIAL.md)を参照してください。Windows での準備、比較画面の設定、結果の読取、合成素材での採点まで順に確認できます。

通常版の固定応答と比較の UI・IPC・Native は合成で受入を確認済みです。体験評価器は固定合成8ケースと Native exporter の1,201イベントを照合済みです。日常ラウンジとマイクラ肝試しの実比較、人間校正、実環境確認は未実施です。[比較の合成受入](MULTI_FRESH_VERIFICATION.md) · [評価器の合成検証](EXPERIENCE_EVALUATION_RESULTS.md) · [実比較の Issue #243](https://github.com/mikoto2000/Mederium/issues/243)

## 旧管理下評価の利用と保守

旧 Windows worker・管理下 CLI・保存先・復旧・固定採点は[旧管理下評価の利用・保守手順](MANAGED_EVALUATION.md)を参照してください。明示保存ルートと独立承認は[管理下評価の保存先](STORAGE_ROOT.md)、読み取り専用プレビューは[固定オフライン合成評価の準備](SYNTHETIC.md)にあります。

### Windows worker の登録と起動

[管理下 worker の登録と起動](MANAGED_EVALUATION.md#windows-worker-の登録と起動)

### 合成の正規チェックポイントを復元する

[管理下試行のチェックポイント復元](MANAGED_EVALUATION.md#合成の正規チェックポイントを復元する)

### 採点・成果物の来歴

[旧固定採点と成果物の来歴](MANAGED_EVALUATION.md#採点成果物の来歴)

### 検証と切り戻し

[管理下評価の検証と切り戻し](MANAGED_EVALUATION.md#検証と切り戻し)
