# 状態遷移（基本設計案）

```mermaid
stateDiagram-v2
    [*] --> Stopped
    Stopped --> Running: 明示開始
    Running --> Pausing: 一時停止要求
    Pausing --> Paused: 安全境界
    Paused --> Running: 再開
    Running --> BudgetWaiting: 全員活動不能
    BudgetWaiting --> Running: 補充・再開条件成立
    Running --> Error: 重大エラー
    Error --> Paused: 復旧
    Running --> Stopping: 停止要求
    Stopping --> Stopped: 保存完了
    Paused --> Stopped: 停止
    BudgetWaiting --> Stopped: 停止
```

ターン: Preparing → Compacting → Selecting → Evaluating → Arbitrating → Generating → Committing → Completed。候補なしは Silent → Committing。生成失敗は Failed → Committing（継続可の場合）。重大エラーは Error。沈黙は稼働状態ではない。

AGENT: 未参加 / 待機 / 要約中 / 判断中 / 傾聴 / 発話中 / 予算待ち / エラー。推論: Reserved → Sent → Settled または Unknown。送信前キャンセルは Release 可。送信後は利用量確認なしに解放しない。

完全な遷移表（許可コマンド、再入、永続化境界、強制終了、競合、復旧）は Codex が基本設計で作成する。再起動は一時停止復元の案。管理画面への遷移で稼働を停止しない。
