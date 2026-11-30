# Phase 3 の対応条件と未完了事項

Windows x64の製品経路と最新の最小観察UIを実装した。自己管理LLMの[製品試験10回](product-campaign.json)と公式Responsesの[限定計数/生成試験](COUNTED_PROVIDER_TRIAL.md)を終えた。最終のclean HEAD CI/レビュー/通常マージは[PR #7](https://github.com/mikoto2000/Mederium/pull/7)で追跡する。Phase 4のMemory Alphaは未開始であり、全機能/全OSの完成とは扱わない。

## 現在の互換条件

- 実測対象はWindows x64。G1のrelease Wry・ダミーOS保管、G2の所有window/power通知、G3のnative TLS/HTTP/経路/会計試験を個別に記録する。未検証OS/CPUへ解放しない。
- ネイティブadmissionは確認済み無課金/固定1要求料金の回数方式と、公式Responses入力計数に基づく回数/token/従量金額方式を扱う。無課金でも5口座・有限活動予算・guard・route同意を要求する。価格不明を0にしない。
- 厳密token予算と従量token料金は、公式Responses入力計数と生成を同じ不変本文/claim/periodへ結ぶ。公式HTTPSの固定snapshot（YYYY-MM-DD形式）と有効な能力/料金根拠、計数用の有限回数枠、短期receipt、全口座の条件を満たす場合だけ公開admissionへ進める。実測モデルはgpt-5.4-mini-2026-03-17。別名・任意proxy・OpenRouter/互換の厳密token上界は解放しない。UTF8 byte比率や確認checkboxを保証へ昇格させない。未知料金/usage、非ゼロcache write料金は未対応。文書化されたcache write整数0だけをResponsesで扱い、旧Unknownを成功した別実行で解放しない。
- OpenAI/OpenRouter/互換adapterの選択はpayload形式の契約で、全モデル・全課金方式の動作保証ではない。tool、音声/画像、streaming、任意追加課金、未知のusage成分は現在の本文/料金契約外。既知実績を保持し、必要な接続/契約保留を解除しない。
- IPv4 LAN/mDNS・承認済みHTTP本文・専用キーの別同意・TLS peer検証はnative境界で扱う。Windows socketのinterface強制bindingやscoped IPv6 link-localの一般対応を主張しない。DNS/全peer/OS route/通知の固定条件を満たせない経路は拒否する。
- WebViewの新しいpassword保存と一般autofillは無効化/readbackする。既に保存されたpasswordのautofill全体を無効化できるとは扱わない。JS/Tauri内部の全copyのzeroizeも保証しない。

入力tokenについて、[OpenAIの公式Cookbook](https://developers.openai.com/cookbook/examples/how_to_count_tokens_with_tiktoken)もchat messageのカウントを恒久的保証として扱っていない。[公式token counting資料](https://developers.openai.com/api/docs/guides/token-counting)の提供元照会には、別のHTTP要求・宛先/課金/予算契約が必要になる。今回その通信を暗黙に追加しない。API利用の許可や実モデルでの数回の一致だけでも、全入力の安全上界の証明にはしない。

## 体験評価

直近の本人経験を次の判断/発話へ渡す基盤はPhase 2から使う。Phase 4の圧縮・永続的な個別記憶の完成とは区別する。ローカルHTTPの3人格試験は情報境界・会計・ターンの機能試験であり、日本語の自然さ・人格一貫性・観察の楽しさは実モデルと人間による別評価を必要とする。

最新UIの確定方針は[実画面確認](LATEST_UI_CHECK.md)へ適用した。200%/全狭幅/全OS/全47画面の完成は未検証。通常版に専用DEV情報や開始後MEMORY本文を新規投影していない。

無課金の実測は回数方式で行った。共通会計の金額口座では確認済み無課金の消費は0であり、その残高は呼出回数制限を意味しない。回数を制限するには有限Requestsを使う。最新資料の無課金Money選択除外案を、採用済みの普遍domain規則へ変更していない。


## 活動・金銭分離の後続改訂

2026-11-30のR22/ADR0015は新規活動Moneyと全方式必須の金銭上限を置換する。既存保護とUnknownは保持し、明示上限なしRequestsでは料金/usage不明を許容する。過去の実API実測を新しい仕様の実接続合格として流用しない。今回の実装・未検証は[別記録](../budget-separation/RUN_RESULTS.md)を参照。
