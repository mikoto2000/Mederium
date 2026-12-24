# 固定オフライン合成評価の準備

このページは旧管理下 CLI の読み取りプレビューと固定回帰を扱います。通常版の「箱庭」から実行する固定合成・単一住人・比較評価は [通常版の評価](README.md) を参照してください。本ページの未実施・保留の記述は旧管理下の正式試行に関するものです。[#224 の通常版の単一住人評価](LOCAL_EVALUATION.md#設定済みの箱庭で評価する)は利用できます。

[#230](https://github.com/mikoto2000/Mederium/issues/230) の評価プレビューを Windows から利用できます。Windows x64 の評価 worker を対象に、同梱の架空の WORLD、PLACE、住人1名から始める固定条件を表示します。試行は Fresh 1件、並行度1、正常2ターンで打ち切り、異常時は stop-first です。収集範囲はイベント、ターン数、会計、停止の証跡です。本文採取、観察スナップショット、checkpoint、分岐は対象外です。

## 保存先を読み取り検査する

リポジトリ直下で、ローカル固定ドライブに用意した空の専用フォルダーの絶対パスを指定します。ドライブ文字と区切りを含めて88 UTF-16コード単位以内です。

```powershell
python -B -m scripts.evaluation synthetic --storage-root 'C:\path\to\empty-evaluation'
```

状態 `PreviewOnly` の JSON が標準出力に出ます。保存先の正規パス、Windows のディレクトリ ID、予定 journal パス、fixture のファイルと SHA-256、標準 JSON 化した fixture 計画の digest、定義 digest をまとめています。旧評価ルートの下、製品・観察・研究の保護領域、リンク、UNC、非空のフォルダーは拒否します。Windows の保護先を安全に照合できない場合も拒否します。ディレクトリ ID と空であることはプレビュー時点の観測です。将来開始できるようになった時点で開始直前に再検査します。

プレビューは stdout の出力で完了します。終了コード 0 は準備成功を表します。CLI 引数の誤りは 2、保存先または同梱 fixture の拒否は 3 です。任意の定義、worker、承認ファイル、接続先、起動指示を受け付ける引数はありません。

| 項目 | 固定 fixture の値 |
|---|---|
| Fake grant の有効幅 | 900秒（`conditions.fakeGrantValiditySeconds`） |
| advance 上限 | 120秒（`conditions.advanceTimeoutSeconds`） |
| 要求あたり | 1要求、32,768トークン、最大65,536 wire bytes、最大512出力トークン |
| 試行・実験それぞれ | 32要求、1,048,576トークン、Fake 費用0 |
| 世界 | 1,048,576トークン、外部 lease なし |
| 収集 | イベント、ターン数、会計、停止の証跡 |

fixture の日時と ID は固定された参照値です。プレビューで試行 ID、確定試行 plan の digest、実行物の来歴は未確定（`null`）です。900秒は fixture に記載した Fake grant の開始時刻から失効時刻までの幅です。試行全体の期限を強制して停止する処理は、開始経路の後続実装で検証します。

## 固定合成回帰を直接実行する

Windows のリポジトリ直下で、上のプレビューが標準出力に `PreviewOnly` を返し、終了コードが 0 であることを確認します。次に、同じ作業ディレクトリで既存の Python 回帰を直接起動します。回帰用の保存先、worker、承認ファイルの指定や追加の認証・確認 UI は不要です。

```powershell
python -B -m unittest -v `
    scripts.tests.test_experiment_synthetic.SyntheticPreviewTests `
    scripts.tests.test_experiment_campaign.CampaignTests `
    scripts.tests.test_experiment_harness.DefinitionTests
```

このコマンドはプレビューの読み取り境界、モックによる進行・中断、定義と journal の検証を実行します。テストは隔離された一時領域に合成データとテスト用 DB を作成します。結果は端末の標準出力・標準エラーに表示される `unittest` の一覧と集計で確認できます。PowerShell の `$LASTEXITCODE` が 0 なら実行された項目は成功です。`skipped` と表示された項目は未実行です。

この3クラスは Python のテストです。固定 fixture を Native worker で実行した隔離回帰は、[PR #231 の検証記録](https://github.com/mikoto2000/Mederium/pull/231#issuecomment-8011495109)を参照してください。プレビューは読み取り専用で、この手順から指定先に本試行 DB や永続レポートを保存する機能は未実装です。正式な管理下評価の開始は保留で、[#224 の本試行](https://github.com/mikoto2000/Mederium/issues/224)は未実施です。

## エンジンで固定合成の2ターンを確認する

リポジトリ直下で、同梱の「庭 v1」の Rust 回帰を直接起動できます。Cargo のローカルキャッシュを使い、追加認証・確認 UI は不要です。

```powershell
cargo +1.99.1 test --offline --locked -p mederium-engine --test resource_turn fixed_synthetic_two_turns_report -- --exact --show-output
```

端末に「固定合成テスト結果 v1」が出ます。決定的な Fake 応答で、1ターン目の発話と公開行動、確定した経験を受け取った2ターン目の沈黙と公開行動を確認します。両ターンの検証が通ると、対象・fixture・版、各ターンの確定結果、正常・発話・沈黙件数、固定2ターンでの終了理由を表示します。次ターンへの経験の引き渡しはテスト内のメモリで行います。

この Rust テストに保存先や定義を渡す引数はありません。結果は端末出力で確認し、テスト本体は試行 DB や永続レポートを作成しません。上の `--storage-root` は読み取りプレビューの指定です。テストはエンジンの挙動を対象とします。実モデルの会話品質、正式な Native の永続化・会計、#224 の NR 受入、試行全体の期限・手動停止を含む実行制御は別途確認が必要です。900秒は準備プレビューが示す Fake grant の有効幅です。

## 固定合成結果を保存して別プロセスで読む

Windows の信頼済みローカル toolchain で、保存用の固定テストを Cargo から直接選択します。通常のエンジン回帰では、この保存用テストは `ignored` です。

```powershell
cargo +1.99.1 test --offline --locked -p mederium-engine --test resource_turn fixed_synthetic_two_turns_save -- --exact --ignored --show-output
```

Cargo の直後に PowerShell の `$LASTEXITCODE` を確認します。今回の終了コードが `0` の場合だけ、今回の端末出力の「固定合成結果の保存先」に表示されたパスで、別プロセスの読み取り専用検証を実行します。失敗時は読み取りに進まず、保存テストを再実行してください。

```powershell
python -B -m scripts.tests.garden_result read --storage-root 'C:\path\shown\by\test'
```

保存は選択した Rust テストの中で完結します。確定した「庭 v1」の2ターンを、検査した Windows のローカルアプリデータの `Temp` 配下に新規作成した専用ディレクトリへ出力します。入力の保存先は指定できません。書込みとフラッシュを終えた同じファイルを、上書きせず UTF-8 の `result.json` として確定します。途中の `result.pending` は未完了です。失敗後は、新しいディレクトリを割り当てる保存テストを再実行してください。

`read` はファイルだけを開き、形式版・fixture 版・producer 版、順序 `[1, 2]`、両ターンの公開行動、発話1件と明示的な沈黙1件、終了理由 `FixedTurnLimitReached` を検証します。集計はファイルから導出し、`{"normal":2,"silent":1,"spoken":1}` を返します。欠けた発話フィールド、切れた JSON、一時ファイルだけの領域は拒否します。

保存対象は固定回帰の成果物です。正式な管理下実験の指定先永続化、本試行 DB、全体期限・停止、会計、正式開始と本人確認は別の受入です。既存プレビューの900秒は Fake grant の有効幅です。#224 の正式本試行は保留です。

## 独立レビュー担当へ渡す入力

JSON を [既存の独立承認経路](STORAGE_ROOT.md#独立承認の発行元を確認する) の確認資料に使います。管理者が指定した発行元から得る独立承認原本と worker 対応表が引き続き必要です。発行担当者はレビュー対象のソース SHA、ビルド手順、target、feature、`compatibleBuild`、実行物 SHA-256、定義・保存契約と schema を照合します。プレビューは対応表に必要な固定の契約項目を表示します。独立承認記録は既存の発行元が発行します。

開始は独立承認と真正な所有者確認が揃うまで保留です。Windows の本人確認方式は候補段階です。実機試験を依頼する前に、承認発行元が指定する所有者と対象 Windows ユーザーとの対応、既存 OS 設定での可用性、利用する信頼済みウィンドウ、確認内容と保存範囲を確定し、試験の許可を得ます。候補方式では、そのウィンドウに固定した試行条件を表示し、所有者本人が Windows の確認 UI で一度同意します。確認する対象は worker と独立承認の来歴、fixture と確定 plan、試行 ID、保存先実体、期限、上限、収集範囲です。中止・期限切れ・変更・所有者不一致では開始を保留します。[Windows デスクトップの確認 API](https://learn.microsoft.com/en-us/windows/win32/api/userconsentverifierinterop/nf-userconsentverifierinterop-iuserconsentverifierinterop-requestverificationforwindowasync)

CI 相当のローカル手順（[scripts/local_ci.ps1](../../scripts/local_ci.ps1)）の `evaluation-synthetic-preview` は、Windows で `python -B -m unittest -v scripts.tests.test_experiment_synthetic` を実行します。この項目には Native 実行物や承認ファイルの指定は不要です。Native 回帰では専用 worktree でビルドした評価 worker と、一時領域の合成入力を使います。正規の管理下 CLI を通す合成回帰で、定義から時刻・試行用 ID を付けたテスト用の計画を作成します。評価プレビューにテスト用 worker 入力や確認方式は公開しません。利用者向けの本人確認試験と #224 の本試行にはそれぞれ別途承認が必要です。
