# Phase 3 テストリスト

base: Phase 2 merge `253739c5177e4e03a9fc8340e89566688600c70d`。専用branch `codex/phase-3-budget`。R02/R03/R05/R07/R08/R09/R10/R11/NFR01、AC05/09/16/17/18/19/25/26/28/29/30/33、C03〜05/10/16/18/20/21/23/25/28/29/31/32/33/35/36を対象とする。

[現在の対応条件・制限](LIMITATIONS.md)、[製品Native経路の架空campaign手順](../../../verification/product-playable/README.md)。実行記録は[RUN_RESULTS](RUN_RESULTS.md)を参照する。

1. 純粋な残量/元気: B/G/C/H/D/債務吸収/refundを区別。補充はGだけ、B変更はGを変えない。B0、余剰、負残高、overflow、日月更新の未消費繰越なし。
2. 口座と見積り: 金銭/token/回数、app/world日月の全scope原子予約。NoChargeの0上限、価格不明Paid拒否、負残高/未吸収債務/guardは無料も拒否。reasoningとcacheの重複計数なし。
3. 期間と債務: IANAの現地日/月境界・DST・一意period、時計巻戻り/大幅前進/設定変更。旧holdはD、実績はorigin、債務のFIFO吸収/繰越/逆順訂正/refund。現在originの実績と債務調整の二重控除なし。
4. 永続化: migration1〜6を変更せず追加。口座別部分精算/並行精算/古い根拠revision/差分訂正/crash/台帳再構成、容量固定補充・リンクした全体予算のatomic更新。
5. 発話予約: 全判断精算後の最新元気と条件を固定し、当選者だけ予約。正当なperiod/price/estimate/revision変化はStale中断、同条件不足は不変条件障害、再抽選なし。
6. G1: set/deleteのみのUI、privateな送信用キー取得、URL/auth/credential revisionのbinding、OS失敗/lock相当の注入・平文fallbackなし。SQLite/ログ/エラー/DTO/fixtureへ実キーを出さない。実WebView/releaseの最小IPC/CSPと禁止commandの拒否。製品へtest bridgeを追加しない。
7. G3: HTTPS検証、明示LAN/HTTP/無認証、全DNS IP分類/pin、mDNS、redirect/proxy/retry禁止、key binding、connect/headers/body idle/total/body上限をfake/loopbackで分離。応答・usage・result・各口座を独立に保存し、未判明holdを解放しない。
8. 契約: OpenAI/OpenRouter/互換の明示profile、plain JSON厳格検証、出力途切れ/tool要求/空/上限の拒否、失敗でも既知usageを精算。モデル能力/料金/無課金の出典と検証状態、版付きpromptと本人投影を記録。
9. UI/AC33: sample3人→接続/モデル/活動/全体予算→参加→開始→観察→theme→pause/resume/stop→再起動PausedをまずFakeで検証。実績/費用/残量/保留/旧債務/エラー保留・明示精算をnative値で表示。楽しさの人間評価を機能合否と分離する。

時計の実装基準: 会計UTCの高水位を後退させない。単調時計との差はセッション内の固定anchorから評価し、累積60秒超の前進/遅れは停止確認とする。再起動後に60秒超の未観測期間があれば確認し、経過時間だけで補充しない。一度要求した確認は時刻が戻っても自動解除しない。隣接した日/月だけ自動更新し、飛越期間は承認後にも現在期一回だけ、埋合せ付与なし。これらのnative永続化/IPC/停止との統合は後続testで確認する。

timezone移行: 設定主体をAPPLICATION一つへ統一。停止中の承認後も現期間を再開せず、旧境界から新設定を適用する。同じ暦日/月が新zoneで再び現れても再付与しない。例: UTCの11月が12月1日00:00Zに終わるときNYへ変えるなら、移行期は同時刻から1月1日05:00Zまでの12月枠一回で、5時間後に二回目を付与しない。nativeは旧期最終日の次の暦日/月を新zoneへ変換し、domainはその下限を守るUTC期間を選ぶ。各口座の旧hold/実績/過去の会計と、手動口座の付与量を保持する。

実LLMの旧LAN補完campaignは完了済み・期限切れ。残り7回を再利用せず、製品G1/G2/G3と実接続準備後に新しい用途/回数/出力/期限の明示許可を得る。通常テストは有料API/実LLMへ接続しない。P4圧縮、P5全26画面/ZIP、Web/同期/クラウドは今回P3へ前倒ししない。

10. 正確入力計数: native不変pair、専用有限回数+4金銭0の予約、単一claim/原子的数値receipt、同生成IDの取消後再試行拒否、失効/設定変更/context超過拒否、他候補計数後の最新revision再計画、上界違反でも既知実績を保持し隔離する（native10 tests）。継続driver/全候補の抽選前計数、quote/承認/復旧、同意/結果UI、local TLSの3方式精算を統合検証した。公式提供元では固定snapshotの計数70/生成入力70・出力10、0.0000975 USDの精算・キー削除を確認した。日付付き固定版ID必須・元気/個別処理段階の非投影も回帰検証する。[限定実機証跡](COUNTED_PROVIDER_RESULT.json)を参照。
