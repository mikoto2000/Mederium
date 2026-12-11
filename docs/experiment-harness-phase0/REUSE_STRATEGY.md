# 既存資産の転用と2製品目

## 記憶整理調査の確認

2026-12-11 に `F:/project/mederium/.workflow-state/memory-summary-ab-2026-12-11/` の報告・ソース・P2 の保存済み状態を読んだ。以下のパスはその配下。物理サーバーやプロセスの現在の稼働状況、P2 の確定終了は検証していない。採取ファイルを成果物へ転記しない。

| 機能 | 具体的な根拠 | 再利用 |
|---|---|---|
| リクエスト・SSE | `p0/probe.py::receive` と `p2/scripts/capture.py::receive`。P2 は無認証 HTTP、SSE と非 SSE の採取、raw/chunk/event を保存 | 合成 fixture とストリーム解析は単体ベンチマークへ。本試行は既存 Native transport を使い、このクライアントをバイパスにしない |
| タイムアウト・停止 | P2 `capture.py` の単調時間・ソケット期限と timer。P1 `trial.ps1` は終了相関と連続 idle、P2 `run.py::check_stop` / `observe.py::idle` はサーバー観測を別管理 | HTTP 切断と生成停止の区別を採用。SSH/コンテナ/GPU 固有観測は許可制の資源アダプター候補 |
| token・時間・反復 | P0 `analyze.py` / `overlap.py`、P1 `result_table.py` / `quality_metrics.py`、P2 `capture.py` と `repetition.py::measure` | reported usage、時間、反復の指標を流用。生出力・思考の採取方法は持ち込まず、P2 観測の欠測を計上 |
| データセット・中断/再開 | `p2/scripts/dataset.py`、`run.py::freeze/verify/state/run`。ハッシュ、実行順、開始印と停止 evidence、逐次保存。開始だけ残るケースは停止して照合 | 計画固定・調停の手順を採用。耐久 journal、所有権、使用量保全を追加。P2 のロックや observer の任意コマンド構成を製品へ移さない |
| 品質と統計 | P1 `QUALITY.md`、P2 `CRITERIA.md`・`blind_quality.py::packets/validate_judgments`、`analyze.py::wilson/paired`・`report.py` | 採点の固定基準・根拠・blind packet・率と区間・対応比較を製品評価器へ。住人や時点が同一会話から来るため独立標本と仮定せず、条件差・除外分母も記録 |
| 成果物 | P0/P1/P2 `REPORT.md`、P2 `experiments/manifest.json`・`status.json`・`README.md` | case×mode 別の保存と客観・主観評価の分離。調査データの公開利用可否は素材ごとに承認を得る |

## 「掲載をもって事実とする。」への適用

依頼文に基づく設計例。製品の企画正本・実装は調査対象に含めていない。

| 共通にできる契約 | Mederium の例 | 新聞側の仮例 |
|---|---|---|
| progress unit を能力照会、絶対目標を adapter が解釈 | 正常ターン 500/600 | 確定号 50/100 |
| plan phase の製品条件を型付き adapter に委譲 | モデル束縛、住人範囲 | 編集方針、介入の頻度、記者のモデル |
| 共通 envelope、payload version、opaque checkpoint | 会話・記憶 job、G2 DB | 記事・訂正・関連資料、製品独自 state |
| 採点結果と根拠の保存 | 自然さ、人格、記憶、継続性 | 面白さ、自律性、続報・回顧・深掘り、歴史の発展、矛盾の共存と訂正 |

編集長の掲載判断・取材指示は将来の `AwaitingDecision` capability の候補。製品が判断境界と選択肢を提示し、ハーネスは判断 ID・状態版・期限を保存して、人間または承認範囲内の外部方針へ渡す。検証と確定は製品、判断データの解釈はアダプターが担う。判断不能・期限切れ・介入しない選択は別の結果とする。生成記事・会話から直接操作を作らない。Phase 5 で実仕様に照らして検討し、Phase 6 は双方で実証した run/journal/イベント・レポートの共通面だけを抽出候補にする。 [外部判断待ち](CONTROL_INTERFACE.md#将来の判断待ち)
