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

## モデル別の計上設定と利用量表示

- モデルプロファイルで計上設定を保存し、既存 G2 の設定・実行 snapshot に値がなければ対象とする。既定値の JSON 形状を維持するため既存 snapshot の照合ハッシュを変えない。
- 実行時に固定した対象設定を世界精算に使用する。除外した要求には世界の予約枠を割り当てず、利用実績・元気消費は保存する。世界使用量が上限以上の場合は設定によらず新規要求を拒否する。元気・計上対象モデルの旧予約と上界契約は引き続き切替対象。
- 通常版のモデル編集にチェックボックス、利用量画面と CSV に計上対象と計上量を追加。対象外の判明分を集計し、生成対象外の通信は計上設定を空欄とする。
- Red は旧 DTO の既定値欠落、旧実行の計上フラグ拒否、利用量投影の列欠落を個別に確認。設定 5 件、台帳 47 件、除外分の利用量・CSV、デスクトップテストの型検査、UI build と UI 44 件を確認した。実サーバーを使用していない。

## Native transport 開始順序と互換送信形式

- 確定済み世界使用量の更新と通常 Native の transport 初回 poll を同一ストア内で順序付ける。transport が応答待ちになったら調停を解放する。ロックの獲得後に現在の clock、permit、接続・モデルの構成を再確認する。
- Chat Completions 用の凍結ペイロードに同じ system/user メッセージを使う。最大出力を指定し、非ストリーミング・ツールなしで送る形式を固定した。互換ペイロードは Responses の事前入力計数に使用しない。
- 初回 poll までの調停のテスト 1 件、ペイロード構造 4 件と Responses 応答 2 件が成功。互換HTTPを通常版入口で選択する変更、及び事前計数の必須条件解除は未完。

## 互換応答の使用量推定

- 完了した互換 Chat 応答で provider の使用量が欠けた場合、取得したテキストと実際の凍結送信ボディから概算する。報告値は優先する。HTTP失敗で出力が取得できないときは未確定のまま保持する。
- 互換 Chat 推定のテスト 1 件で Red → Green。上記のtransport開始順序と互換ペイロードを含むコード efd0db9 では Rust workspace 回帰が成功した（デスクトップ lib 205 成功、21 除外）。通常版の Chat 統合と AC95 全体は未検証。
