# 用語集

| 用語 | 意味 |
|---|---|
| WORLD | 世界。共通規則と世界観の所有者 |
| PLACE | 場。環境と参加者、公開イベントの所属先。人格なし |
| AGENT | 人格・予算・個別記憶を持つ独立した住人 |
| SOUL.md | 人格・価値観・会話スタイルの Markdown 定義 |
| WORLD.md / PLACE.md | 世界観 / 現在の環境の自然言語定義 |
| TURN | 順序を表す進行単位。世界内時刻ではない |
| THEME | ユーザーが投入する公開イベント。達成目標ではない |
| ENERGY | 活動予算の残率（0〜100） |
| DESIRE | LLM が申告する発話意欲（0〜100） |
| EXPERIENCE | 本人が経験したイベントと本人限定の行動理由等 |
| MEMORY SUMMARY | 本人の LLM が生成した累積主観記憶 |
| PUBLIC EVENT | 場の参加者が経験する公開済み出来事 |
| USAGE LEDGER | 実績・予約・不明利用量の会計記録 |
| BYOK | 利用者自身の API キー・契約で推論する方式 |
| APPLICATION | UI・共通接続先・全体費用上限等の管理領域 |

## 会計・復旧の補足語

| 用語 | 意味 |
|---|---|
| BASE CAPACITY / 基本活動予算容量 | 元気分母B。確定式の許容予算に対応、手動補充では変えない |
| GRANT / 付与総量 | 会計期間内の予算総量G。補充で増加、実績の消去ではない |
| PARTIAL SETTLEMENT / 部分精算 | 一実行の口座ごとに確定/Unknownが異なる状態 |
| RESULT MISSING | 本文未取得。料金精算済みでも本文成功とは限らない |
| ACCEPTED / APPLIED REVISION | pendingを含む受理対象版 / 実際に適用した対象版。全体snapshot版とは別 |
| ACCOUNTING REVIEW REQUIRED | 復元後に閲覧はできるが未解決会計の確認まで開始できないguard |
