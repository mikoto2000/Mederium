# 固定BaselineとPhase 3bへの引き継ぎ

AR-01〜AR-03 修正後の記録は [今回の検証](AR_VERIFICATION.md) に記載する。以下は初回実装時の記録。

| 対象 | 識別子と扱い |
| --- | --- |
| 試験仕様 | `mederium-old-memory-600-v1`。100経験ターンで古い20%を整理し、相対目標50%、summary-v2 |
| 製品基線 | `d919e7740997135b3b6f77bb6822d9ea05bcd9c0` |
| 固定実装 | `19b8bafe8d276dd7ed1d7c55fdde9351769bee60` のPythonとRust |
| 固定Windows x64 worker SHA-256 | `2193f6bc87a4b4ff3323a1a779e35b2c282db0456c0f8e945235d4f1647c085d` |
| 保全庫 | `%USERPROFILE%/.codex/mederium-baselines/mederium-old-memory-600-v1/` |

保全庫のmanifest、CLOSEOUT、HANDOVER、world-schemaの調査記録、独立レビュー原本を読み取り専用で参照した。2種類の索引の全エントリをファイル内容から再ハッシュし、review.zipのCRCも検査した。索引件数・前後照合は[検証記録](VERIFICATION.md)に記す。旧版のjournal・checkpoint・承認・定義・workerを使う際はmanifestが指す固定組み合わせを使用する。

| owner / worker / 定義 | 確認方法・結果 |
| --- | --- |
| 旧 / 旧 / 旧 | 保全済み検証とハッシュ。旧600ターンの再走行は省略 |
| 新 / 新 / 新 | 共通fixture、実worker、長時間合成試験 |
| 新 / 旧 / 新 | 固定exeへ副作用のない照会。開始はUnsupportedProductDefinitionContract、exit 3 |
| 旧 / 新 / 旧 | source.zipの旧ハーネスだけを一時ディレクトリに展開し、独立した合成定義で確認。起動直後に拒否、旧CLIはTransportClosed、exit 3 |
| 新 / 新 / 旧 | 旧WORLDや版欠落を検証で拒否。旧checkpointを移行する経路は設けない |

過去の読取専用reportで使うE2検査は、凍結定義に旧WORLDの2項目がある旧版に限って元の欠測規則を適用する。後付けの容量値は生成しない。新規初期化・再開の版検査は独立して旧定義を拒否する。

混用2件とも、合成試行のworkerディレクトリは未作成、開始要求の前後でjournalのSHA-256は同一だった。

Phase 3bの対象は引き続き上記の旧Baseline。独立レビュー・マージ・利用者承認の後に、保全庫のPHASE3B_HANDOVER.mdに従い素材・送信範囲・料金上界・資格情報・TLS経路・発行元の監視・利用権・保存先を実環境について確認する。現行main向けの合成試験は候補版の動作確認であり、実モデルの比較データはまだない。[Phase 3a 決定事項](../experiment-harness-phase3a/DECISIONS_REQUIRED.md)
