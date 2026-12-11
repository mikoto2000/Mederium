# Phase 2a の操作と保全

Python の campaign は直列フェーズと単調な絶対目標、確定した異常への判断、停止要求、成果物参照を管理する。共通部分は進行単位を文字列として取り扱い、合成の completed_issue で進行・再開・条件変更を検証した。Mederium アダプターは completed_turn、承認した架空の定義、専用 DEV worker、観測・記憶のスコープ、チェックポイントと復元を担当する。Mederium の分析コードは直列進行やプロセスから独立して journal event と成果物を読む。通常製品 UI と会計を共有する入口は追加しない。

開始時に protocolVersion、capability、進行単位、owner session を確認する。実行中は同じ owner が定期的に status を読み、別の CLI は journal から最新確認結果を読む。pause と stop は SQLite の mailbox を通じて owner に伝える。制御の受付を確認した後、進行の完了と同じ operation ID の再照会で制御の結果を確認する。停止後に同じ試行で開始を再要求すると拒否する。pause と安全に照合した process interruption は明示 resume に対応する。blocking・分類不明・安全停止未確認は停止する。確定済み異常へのポリシーは同一異常の重複計数を防ぎ、正常進捗が増えた場合に連続失敗の数え直しを行う。

観測の予定は advance と一緒に登録する。過去の境界の必須観測が見つからない場合は ArtifactIncomplete。条件変更には ReadyStopped、承認参照、変更差分と digest、対応する版が必要。変更前後の同じ正常ターン数で observeCurrent を使い、住人のモデル参照以外の観測状態と記憶 job が一致することを確認する。observeCurrent は本文を採取せず、operation ID と revision に結び付いた成果物を使う。通常の observeAt の過去境界取得は Phase 1 の契約に従う。

公開本文は固定した正常ターン数、記憶は job ID を境界とする。各ページの raw UTF-8 digest と各行の本文 digest、対象境界、総数、連続 cursor、順序、重複、省略を照合する。欠損や省略があれば完全性に反映し、古い要約や時点で補作しない。ページ件数の事前見積もりは最小値。512 KiB のページ容量や job ごとの独立ページで必要枚数が増える。成果物は Rust の専用 private ディレクトリに置き、CLI の出力・journal のレポートには参照と集計のみ記録する。

checkpoint manifest の raw digest、ファイルの digest とサイズ、試行、進捗、watermark を確認する。形式・ビルド互換性と DB 内容は復元 worker が検証する。復元は別の試行 ID に限り、停止状態で終了する。次の絶対目標へ進むには明示 resume が必要となる。イベントは連続する投影 seq と出自・digest を照合する。製品時系列の分析には物理ターン番号、timeline sequence、使用量の revision、関連 ID を使う。発生時刻が提供されないイベントは欠測として扱う。

言語契約と運用上の制限は [復旧](JOURNAL_AND_RECOVERY.md)、[検証](VERIFICATION.md)、[引き継ぎ](HANDOVER_PHASE3.md) を参照。
