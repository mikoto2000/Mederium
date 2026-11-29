# Phase 3 の対応条件と未完了事項

作業中。Windows x64の検証済み条件で、対応済み方式を公開操作へ接続する実装まで進めた。製品経路の許可済み実LLM試験は[10回で終了](product-campaign.json)した。厳密token/従量token方式のnative実装・ローカルTLS統合を追加したが、提供元実機確認、最終CI/レビューとPhase 3全体のマージは未完了で、Playable Alpha完了とは扱わない。

## 現在の互換条件

- 実測対象はWindows x64。G1のrelease Wry・ダミーOS保管、G2の所有window/power通知、G3のnative TLS/HTTP/経路/会計試験を個別に記録する。未検証OS/CPUへ解放しない。
- ネイティブadmissionが扱うのは確認済み無課金の回数方式と、確認済み固定1要求料金の回数方式。無課金でも5口座・有限活動予算・guard・route同意を要求する。価格不明を0にしない。
- 厳密token予算と従量token料金は、公式Responses入力計数と生成を同じ不変本文/claim/periodへ結ぶnative実装まで進んだ。提供元実機確認が未完のため、通常の計数付き接続確認とターン送信は設定登録後も拒否する。限定承認済みの[実API試験](COUNTED_PROVIDER_TRIAL.md)の結果が必要で、UIのflag注入では開かない。Q33の既存方針に従い、UTF8 byte比率の推定や確認checkboxを保証へ昇格させない。計算/部分精算/債務のdomain・SQLite試験の成功と、対応する実モデルのadmissionを区別する。
- OpenAI/OpenRouter/互換adapterの選択はpayload形式の契約で、全モデル・全課金方式の動作保証ではない。tool、音声/画像、streaming、任意追加課金、未知のusage成分は現在の本文/料金契約外。既知実績を保持し、必要な接続/契約保留を解除しない。
- IPv4 LAN/mDNS・承認済みHTTP本文・専用キーの別同意・TLS peer検証はnative境界で扱う。Windows socketのinterface強制bindingやscoped IPv6 link-localの一般対応を主張しない。DNS/全peer/OS route/通知の固定条件を満たせない経路は拒否する。
- WebViewの新しいpassword保存と一般autofillは無効化/readbackする。既に保存されたpasswordのautofill全体を無効化できるとは扱わない。JS/Tauri内部の全copyのzeroizeも保証しない。

入力tokenについて、[OpenAIの公式Cookbook](https://developers.openai.com/cookbook/examples/how_to_count_tokens_with_tiktoken)もchat messageのカウントを恒久的保証として扱っていない。[公式token counting資料](https://developers.openai.com/api/docs/guides/token-counting)の提供元照会には、別のHTTP要求・宛先/課金/予算契約が必要になる。今回その通信を暗黙に追加しない。API利用の許可や実モデルでの数回の一致だけでも、全入力の安全上界の証明にはしない。

## 体験評価

直近の本人経験を次の判断/発話へ渡す基盤はPhase 2から使う。Phase 4の圧縮・永続的な個別記憶の完成とは区別する。ローカルHTTPの3人格試験は情報境界・会計・ターンの機能試験であり、日本語の自然さ・人格一貫性・観察の楽しさは実モデルと人間による別評価を必要とする。

最新UIの確定方針は[実画面確認](LATEST_UI_CHECK.md)へ適用した。200%/全狭幅/全OS/全47画面の完成は未検証。通常版に専用DEV情報や開始後MEMORY本文を新規投影していない。

無課金の実測は回数方式で行った。共通会計の金額口座では確認済み無課金の消費は0であり、その残高は呼出回数制限を意味しない。回数を制限するには有限Requestsを使う。最新資料の無課金Money選択除外案を、採用済みの普遍domain規則へ変更していない。
