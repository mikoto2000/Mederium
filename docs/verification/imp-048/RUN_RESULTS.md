# IMP-048 実行記録

2026-12-03、最新 main ada7cd7 から codex/imp-048 を分離した。先行 codex/local-openai-compatible は cd16ef5、未コミット変更なし。元の worktree の未追跡 review/ と他の worktree は保全した。

- 経路承認済み LAN snapshot で持続力評価の draft が GateClosed となる再現テストは 1 件成功。HTTP を送出する前の停止を確認した。
- Chat Completions 応答の資源契約は Red で Unsupported を確認。既存の厳格な応答 parser と同じ結果判定を使い、prompt/completion の usage を読み取るよう変更して Green。usage の欠落は未確定で、報告済みキャッシュと reasoning は合計に再加算しない。
- Responses の usage 回帰 2 件と HTTP / 資格情報 echo 拒否時の numeric evidence テスト 1 件が成功。
- デスクトップ lib 回帰（コード b1b89e8。後続は文書のみ）は 204 成功・21 除外。初回のサンドボックス内実行で失敗した loopback 系は、loopback 利用可能な再実行で transport 13 件すべて成功。先行調査の Windows CredentialUnavailable は別問題として残り、今回は明示 OS 向けの資格情報試験を実施していない。
- 安全性レビュー範囲は応答変換。送信許可・DNS・redirect・資格情報 lease の変更なし。echo 拒否時は raw body を従来どおり消去し、型付き数値だけを保持する。追加依存なし。実 LLM・利用者 LAN・有料 API への送信 0 件。

[ADR0021](../../adr/0021-postpaid-world-token-cap.md) / R33 / AC95〜100。Phase 0 と応答変換の準備段階。送信時の原子的な予算判定・計上、通常版の HTTP 発話統合、モデル設定・UI/CSV、G2 移行と旧機構撤去、長時間 Mock および全体 CI は未完了。

## 継続実装

- 通常 Native の一回限りの dispatch claim と同じ SQLite 書き込みトランザクションで、送信対象期間の確定済み使用量と上限を比較する。新規 claim は上限到達時に拒否する。既存の送信事実に対する応答保存と計上は継続できる。
- Red: 送信待ちの要求を実際に claim でき、上限到達時の拒否テストが失敗した。Green: resource_execution_storage 46 件すべて成功。上限到達は SQLite fixture で再現した。実 HTTP 開始との調停、事後計上への切替、旧予約の撤去はこの変更の検証範囲に含まない。
