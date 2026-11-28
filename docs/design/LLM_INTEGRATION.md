# 基本設計: LLM 接続

状態: 提案、接続未実施。関連 R03/R05〜R09、AC03/05〜09。

## Adapter とモデル能力

engine は `plan → reserve → invoke → settle` の Gateway を経由し、用途 Decision / Utterance / Summary / ConnectionTest を区別する。共通 request は execution ID、モデル revision、出力上限、型付き本人入力。共通 response は検証済み内容、normalized usage、provider request ID、利用量確度。HTTP の raw response、キー、provider error 本文を engine/UI に流さない。

OpenAI、OpenRouter、明示登録 OpenAI 互換の adapter を候補とする。MVP は非 streaming の Chat Completions を共通候補とし、Responses 専用モデルは Phase 0 の追加 adapter 合否まで利用不可。API 互換という名称だけで能力を保証しない。[OpenRouter 公式仕様](https://openrouter.ai/docs/api_reference/overview) は Chat Completions と Responses の双方を記載するが、モデル差の確認が必要（2026-11-28）。

| 能力プロファイル | 記録・利用規則 |
|---|---|
| context / output | 総文脈、可視/非可視出力、モデル ID 固定。未確認なら開始不可 |
| structured output | strict JSON schema / JSON mode / plain JSON。plain でも同じ Rust schema で検証 |
| parameters | temperature 可否・値域、max_tokens 等の対応。非対応項目を黙って無視しない |
| tokenizer | exact または実証済み安全上限。入力・system overhead を含む |
| usage | input/output/cached/reasoning、欠落・遅延・取得照会可否 |
| price | 単価の出典・通貨・時点・課金対象上限・無料根拠 |
| cancellation | timeout、応答サイズ、リダイレクト、再試行・照会特性 |

同一 AGENT は判断/発話/要約に同じモデル設定を使う。自動モデル fallback や provider routing による価格上限変化は許可しない。プロファイルの検証日・adapter 版を保存する。

## 予算と使用量

入力全体の上限 token + 最大課金出力 token に単価を掛けて切上げ予約。reasoning 等が別計上ならそれも含む。モデルの厳密な課金上限を構成できなければ有料呼出しを拒否する。cached 値引きを予約に先取りしない。無料は料金データ欠落と区別し、明示0単価に根拠を付ける。認証なしローカルもトークン/回数予約を通す。

usage が揃っても価格計算不能なら金銭分は Unknown。usage 欠落は推定を実績と偽らず hold を保持。回数方式は送信済み1回を消費できるが、金銭/トークンの Unknown は残る。provider の無料エラーが保証される場合のみ根拠付き解放。プロバイダー照会またはユーザーの根拠付き手動精算を M07 から行い、変更履歴を残す。料金改定が判明したら停止して revision 更新、過去実績の追記訂正を行う。

接続先の無料 metadata 取得は明示操作のみ。推論接続テストは用途・最大額・回数を示し、明示同意と app/world 予算の予約を通す。agent 未登録時は専用テスト用回数/token account を作る。初期設定終了やキー保存だけでは推論しない。

## 出力・失敗

判断は [PROMPT_SPECIFICATION](PROMPT_SPECIFICATION.md) の JSON を厳格検証。発話・要約は UTF-8 text、空白のみ/長さ超過/途中切れ/ツール要求を拒否。usage が確定した失敗も精算する。余計な JSON key、文字列 bool、範囲外 Desire を補正しない。修復のための追加 LLM 呼出しはしない。

提案初期値: connect 10秒、全体120秒（設定10〜600秒）、response body 2 MiB。出力目安は判断256、発話512、要約1024 token だが、各用途上限は AGENT の最大出力とモデル能力以下に制限する。上限不足なら設定不整合として検出。値は Q17 の検証待ち。

HTTP 自動再試行なし。DNS/TLS/認証/429/5xx/timeout を分類し、送信済みか不明なら Unknown。明確な未送信の失敗のみ予約解放可。429 の待機中もターン多重化なし。次ターンの新しい判断は再送と区別し、接続障害は一度の失敗後対象を保留し、手動確認で解除する。timeout で中止しても課金取消を保証しない。

## 記憶圧縮と文脈容量

既定100ターンに到達した時点で古い20ターンを圧縮し80を直接記憶として保持する。処理順は次の判断前の圧縮とターン確定直後の上限検出で実現し、100到達後に新たな判断へ100のまま渡さない。沈黙を含め本人が経験したターンの組で数え、不在期間は数えない。

文脈計算は system + SOUL + WORLD + PLACE + 参加者名 + 本人 E + summary + raw experiences + output reservation + adapter overhead。安全 margin を確保する。推奨は raw=min(8192,利用可能文脈の50%)、summary=min(2048,20%)を初期表示し、固定部分と出力を差引いた合計検証を優先する。固定部分だけで収まらなければ定義の短縮/モデル変更を案内し、黙って切捨てない（Q08）。

20%対象が一回で入らない場合は古い経験順に token 上限で分割し、staging 要約へ累積統合。中間 staging と処理範囲を保存するが active head は置換しない。全対象成功時だけ head を比較更新。失敗/Unknown は元範囲維持、手動または補充後の再開で確定済み段階の続きから進む。未知の job 段階を再送しない。

予算待ちでも在席者は全公開経験を蓄積する。上限超過は保存上限ではなく**次 LLM 入力を禁止する境界**。圧縮完了まで当人の判断を止め、他の活動可能者は続行。全員圧縮待ちなら BudgetWaiting または Paused（非予算エラー）。容量不足は世界停止、経験を自動削除しない。
