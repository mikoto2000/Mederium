# Phase 2 検証記録

## Phase 2a

- Windows x64 の Python CLI と実 Debug worker で2フェーズ、Fake 切替、停止復元、成果物の再検証を確認した。別プロセスからの pause と二重 owner 拒否、Python owner の強制終了と同一操作の復旧を実プロセスで確認した。
- Phase 2a の最初の実 worker 600ターン走行は絶対目標500と600で停止し、予定観測20件と4件、各フェーズの完全 checkpoint、公開範囲501行と601行、記憶 job 20件と25件を集計した。既定 Fake の全600ターンは沈黙。発話・行動を含む公開資料は別の合成データと Native Fake 統合試験で確認する。
- Python のページ検証で合成1,200行、UTF-8 11,160バイト、重複 ID、先行ページの省略保全、イベント出自を照合した。
- Phase 1 の外部 Rust worker 回帰14件。ロック、未初期化の再開、固定境界の観測、チェックポイント復旧を含む。
- 実 LLM・有料 API は0件。電源断、実モデルの品質、Windows x64 以外は未検証。

## Phase 2b

- 予算付き実 worker の標準入出力試験で、1回枠を持続力評価に使った後の送信拒否、2回枠での1正常ターン到達、usage 欠落時の保留と worker 再起動後の保全を確認した。同じ実験で過去の checkpoint を新試行に復元し、元の承認参照や承認省略では進めないことと、元試行の消費2件が維持されることを確認した。
- SQLx の耐久テスト4件で、同時予約、同一 ID の拒否、精算再送、条件違い・期限切れ、試行分岐後の保留、3つの資源モードの条件を確認した。他試行の exclusive と対象が重なる共有 lease、期限喪失、観測欠損を拒否した。資源証拠は合成。
- Python CLI から実 Debug worker の Fake を絶対目標30と40で停止し、モデル切替、公開発話29件、最終公開範囲42行と記憶整理32件、予定観測4件を照合した。外部台帳の確定102件・4,080トークンは G2 の集計と一致し、未確定保留は0件。これは予算付きの短い外部統合試験。600ターンの試験は Phase 2a の Fake 走行と製品経路の in-process 検証。
- Phase 2b は Fake の最終送信境界までを検証した。Bearer 入力、実接続の preflight、運用資源の発行元と lease の失効・解放は未結合。[残作業](PHASE_2B.md)

## 回帰と基点

- PR #119 のマージ後の main に加え、#120 と #121 を取り込み、基点は b2043a9。追記された記憶整理候補は opt-in テストであり、この試験では既定の製品契約を使用した。
- 最新 main 取り込み後に通常 Rust ワークスペース、UI 50件、実 worker Debug／Release 各15件、Python 単体・結合16件（Release worker との結合4件）、Memory Inspector 2件、文書274ファイルを検証した。
- Diagnostic DEV の関連8件、C5 のモデル設定・予算・停止回帰1件、通常・Diagnostic DEV・Memory Inspector の3実行バイナリの実験機能非混入を確認した。Diagnostic DEV のテストでは tauri/test を明示した。C5 の当該テストは既定のテストスレッドでスタック不足となり、RUST_MIN_STACK=8388608 の再実行で通過した。
- Phase 0・Phase 1 からの追加は、外部 journal／mailbox、停止時点の比較用 observeCurrent、外部台帳と Fake の明示予算。継承パイプ、製品状態の正本、復元の適合条件は維持した。
