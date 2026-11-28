# 基本設計: LLM 接続

状態: 提案、接続未実施。関連 R03/R05〜R09、AC03/05〜09。

実行環境分離: MVPはRust/reqwestとOSキーストアを使用する。Provider Adapterのモデル能力/出力/usage正規化と、transport/資格情報の取出しをmoduleで分離し、HTTP型・認証材料をdomainへ渡さない。将来のFetchは同じ論理request/result契約を満たす候補であり、MVPには実装しない。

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

将来Webの接続候補ではCORS/preflight/必要header、HTTPS pageからのloopback HTTP、redirect、abort後の課金不明を再評価する。CORS無効化や運営proxyを既定解決策にしない。OpenRouter OAuth PKCEは[公式ガイド](https://openrouter.ai/docs/guides/overview/auth/oauth)にフローが示されるが、Mederiumでのcallback・state/PKCE verifier・認可範囲・失効・ブラウザ保管・費用上限は未検証。MVPのログイン/認証方式へ追加しない。

判断は [PROMPT_SPECIFICATION](PROMPT_SPECIFICATION.md) の JSON を厳格検証。発話・要約は UTF-8 text、空白のみ/長さ超過/途中切れ/ツール要求を拒否。usage が確定した失敗も精算する。余計な JSON key、文字列 bool、範囲外 Desire を補正しない。修復のための追加 LLM 呼出しはしない。

提案初期値: connect 10秒、全体120秒（設定10〜600秒）、response body 2 MiB。出力目安は判断256、発話512、要約1024 token だが、各用途上限は AGENT の最大出力とモデル能力以下に制限する。上限不足なら設定不整合として検出。値は Q17 の検証待ち。

HTTP 自動再試行なし。DNS/TLS/認証/429/5xx/timeout を分類し、送信済みか不明なら Unknown。明確な未送信の失敗のみ予約解放可。429 の待機中もターン多重化なし。次ターンの新しい判断は再送と区別し、接続障害は一度の失敗後対象を保留し、手動確認で解除する。timeout で中止しても課金取消を保証しない。

## 記憶圧縮

業務規則と文脈計算の正本は [MEMORY_MANAGEMENT](../simulation/MEMORY_MANAGEMENT.md)。Adapterは能力profileとtoken見積り・課金上限を供給し、分割対象やhead切替を独自に変更しない。
