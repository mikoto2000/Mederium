# E1・E10 研究用スクリプト

[実験条件と進行判定](PLAN.md) · [比較結果](../HYBRID_EXTRACTION_RESULTS.md)

Python 3.12の標準ライブラリと既存の研究用モジュールを使用する。既存の隔離成果物の親ディレクトリを `SOURCE`、新規のGit管理外ディレクトリを `OUTPUT` とする。結果ディレクトリは用途別に分ける。

```powershell
python -B run.py SOURCE OUTPUT-offline
python -B matched_controls.py SOURCE OUTPUT-controls
python -B audit.py SOURCE OUTPUT-controls OUTPUT-controls-audit
$env:MEDERIUM_RESEARCH_ROOT = 'SOURCE'
python -B -m unittest discover -s . -p 'test_*.py'
```

オフライン実行はP1〜P3を検証し、ワイヤ、候補マニフェスト、古典的対照を出力する。実モデル送信には既存707eへの利用承認と単独利用枠を必要とする。承認済みStage 1の実行は `run.py SOURCE OUTPUT-live --live`。既存の実行先を指定すると作成時に失敗し、処理済みの試行を再送しない。既存SSH監視の配備確認、処理中・待機数、完了カウンターと既知のログを毎回照合する。

```powershell
python -B audit.py SOURCE OUTPUT-live OUTPUT-audit
python -B e1_review.py SOURCE OUTPUT-live OUTPUT-e1-review.json
```

`audit.py` は試行JSONLと出典・選択の対応表を作成する。固定P3親要約の根拠文の照合は `evidence.py` を使用する。候補文の残存を確認する指標であり、断片化による主語の曖昧さや別表現での情報保持は本文を併読して判定する。`e1_review.py` は記録済みの1種類の本文だけに手動評価を適用する。試行別測定を保持し、本文が同じ場合も試行を結合しない。

初回の記録が確定し、事前ゲートを通過した場合の続行手順。

```powershell
python -B run.py SOURCE OUTPUT-repeat --repeat-from OUTPUT-live --live
python -B h1_review.py SOURCE OUTPUT-h1-review.json OUTPUT-live OUTPUT-repeat
python -B run.py SOURCE OUTPUT-holdout --generalize-from OUTPUT-live OUTPUT-repeat --live
python -B holdout.py SOURCE OUTPUT-holdout/E10-A-S7-1-H1.json
```

続行の各実行は新規ディレクトリを使用する。前段の固定ワイヤ、送信済み件数、利用量、終端記録を照合してから実行し、前段を含む期限と利用量を判定する。
