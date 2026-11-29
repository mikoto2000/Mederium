# 通常版UI改善の自己レビュー

R06/R08/R14/R15/R16/R21/NFR02、AC45〜47、IMP-027。[画面別の採否](../../ui/PLAYER_UI_REVIEW.md)と併せて確認する。独立した第三者レビューや全依存の脆弱性監査を実施したとの主張ではない。

| 観点 | 確認結果 |
|---|---|
| 通常/DEV | 記憶の全状態一覧を通常snapshotのSerializeから除外し、異常時の固定通知だけを投影。review/receiptも世代・範囲・深さ・計測・staging・口座/実行IDを除外。DEVのfeature/実行ファイル/frontend/ACL/保存先分離を維持 |
| 元気 | 最新の明示指示に基づき既存予算派生0..100だけを公開。通常表示で架空のmock枠を使わず、Reactで会計・元気の再計算をしない。候補の処理段階/気分/記憶本文は公開しない |
| 有限の復旧 | nativeが生成8回の上限を選択し、通常入力で上限変更を受け付けない。Serdeのunit variantでは余剰fieldが受理される問題をテストで検出し、deny_unknown_fields付きstructへ修正。金銭/活動/補助計数の上限と旧保留を提示して承認 |
| 記憶保護・会計 | 既存quote/fingerprint/5分期限/power fence、旧Unknown/予約、世代、head CAS、元経験、成功済み候補の保護を再利用。生成/精算ロジックや容量/補充の規則は変更せず、同execution IDの再送を追加しない |
| 開始の認可 | 通常のモード/モック付与/Step入口を除去。明示Start/Resumeをactor内の同じ排他区間でnative gateと照合し、通常のモデル/経路/予算/guard検査へ渡す。同commandの失敗・成功receiptを再利用し、二重送信しない。設定保存では開始しない |
| モデル一覧 | 登録済みの現revisionと承認経路に限る固定GET /models。DNS/ネットワークを再観測し、固定IP・peer/TLS・proxy無効・redirect/自動retryなしを継承。exclusive operationとpower/network permitで保存/実行と競合させず、終了時にleaseを解放 |
| 取得データ | 20秒/idle/connect制限、本文2 MiB/4096モデル/ID200バイトの上限。既知の数値metadataだけを抽出し、未取得値をモデル名から推測しない。料金/厳密tokenの証拠にはしない。資格情報echoは既存lease検出で破棄し、本文をIPC返却しない |
| キー | rendererの読取IPCなし、既存raw入力buffer消去・OS資格情報保管を維持。ダイアログを閉じた時も入力を消去。実キーを本試験へ投入せず、通常DB/ログ/fixture/exportへ追加しない |
| UI・依存 | 通常の詳細開示はテキスト/会計表のみ。入力/編集はnative dialog、エラー時は値を保持し項目付近に表示、成功時は閉じて起点へ戻る。危険なHTML挿入なし。新規依存/ライセンス変更なし |

不足していた陽性経路として、localhostの架空モデルを用い、通常StartがMock初期状態からNativeへ移り、制約内で会話公開・精算し、同じStartを重ねても通信が増えないことを追加検証した。

実APIの新規試験は未実施。任意の互換APIのmetadata形式/能力を保証せず、取得失敗時は手入力と理由を示す。自動選択できないネットワークは拒否を維持する。full GUI入出力/default/全traceの未実装範囲は今回の完了対象へ広げない。

最終UI再レビューでは、Pendingの通常予約と障害後の不明会計を分け、正常処理中に手動精算フォームを提示しないよう修正した。また登録時の課金特性と料金入力の不一致を保存前に案内する。これは入力支援であり、実行の料金/能力/予算/guardの判断は引き続きnativeが行う。3件のRedを確認後、UI46件をGreenとした。
