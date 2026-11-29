# 製品Native経路の架空シナリオ試験

明示許可後にだけ通信する任意binary。通常CI・製品起動から実行しない。新しい絶対ディレクトリに専用SQLiteと結果metadataを保存し、既存の利用者DB・キーを開かない。2026-11-29の会話で、下記条件による新しい製品試験1campaignの許可を取得した。旧Phase 0の許可を再利用したものではない。

- 接続候補: `http://gx10-707e.local:8888/v1`、モデル `DeepSeek-V4.1-Flash-1017`。
- 認証なし・外部有料転送なしの自己管理構成を、その試験に対して改めて確認する。
- 最大10推論、直列、自動retryなし、各 `max_tokens: 1024`、開始から30分で終了。通常経路は接続確認1件と手動step2ターン（最大8推論）で最大9件。
- 接続確認は製品の固定架空本文。ターンは架空の庭、架空の住人3名、本人のSOULと本人が経験した公開イベント/本人判断だけ。ソース以外のファイル・実個人情報・キーを読み込まない。
- 活動口座は人格ごと3回、接続確認1回。合計10回の有限枠。全体4金銭口座は0、確認済み無課金を別に登録する。自動補充なし。
- DNS/経路のnative再観察、HTTP本文例外承認、immutable契約、5口座予約、durable claim、本文採否と使用量の分離は通常製品と同じ経路を使う。試験だけのHTTPclientや再送はない。
- 通信時は専用profileの非表示blank WebView/windowを所有し、製品と同じWindows power adapterとmessage loopを登録してから開始する。アプリrenderer/追加IPC/evalはなく、既存browser profileを使わない。prepare-onlyではwindowも作らない。
- 参加抽選の結果が0になる固定乱数（拒否samplingの棄却範囲を避ける大きな100の倍数）で参加を再現し、実際の発話意思・内容はモデルに任せる。沈黙も合格し得る機能結果であり、楽しさ/自然さは別の人間評価。
- 実APIを呼ぶためのcommandは `--authorized-campaign NEW_ABSOLUTE_DIRECTORY`。この引数自体がチャットの明示許可の代わりにはならない。コード作成/compileは接続許可を意味しない。

`cargo build -p mederium-desktop --bin mederium-playable-proof --features desktop-shell,custom-protocol,playable-proof --release --locked`

`--prepare-only NEW_ABSOLUTE_DIRECTORY`では設定・有限予算・Mock初期状態の専用DB/snapshotだけを作成する。DNS/経路照会・HTTP・OS資格情報操作は行わない。準備用directoryを実通信モードへ流用しない。

承認付き継続では第3引数に元の絶対期限（UTC Unix milliseconds）を与え、30分以内の残時間だけを使う。有限枠も人格3/3/2+接続確認1の計9回へ縮める。最初の1回と合計10回を超えない。古い実行/DBを保持し、新ID/新予約で行う継続は別の明示承認を要する。自動では実行しない。

継続が2ターンの正常な沈黙で終わり、初回と合わせ8回だったため、承認済み残枠2回には通常のテーマ投入ケースを割り当てる。`--authorized-theme-case NEW_DIRECTORY ORIGINAL_DEADLINE_MS`は同じ3人格を参加させ、活動予算2/0/0・接続確認0で1ターンだけ実行する。経路は再観察/承認するが接続確認推論は重ねない。架空テーマは「青い鳥が木陰のベンチに近づき、小さな花びらをくわえている」。本人SOULは小さな発見を他の住人へ伝える性格とし、発話意思・内容の判断はモデルに任せる。総10回と元の期限を増やさない。

これは製品Rust経路の実モデル試験であり、Tauri画面全体・実スリープ・人間による体験評価の代用ではない。
