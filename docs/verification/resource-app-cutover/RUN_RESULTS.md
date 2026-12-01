# C3b-2 登録・公開DTO・製品入口のG2切替

専用codex/resource-app-cutover、base main411f057（PR43/44のCI/main回帰/cleanup後）。R29〜R32、AC83/90/94の部分証拠、ADR0020、IMP-031/043。実API・有料LLMなし。[計画](../../development/ENERGY_WORLD_TOKENS_PLAN.md)。

## 断面1: 通常画面の許可リストDTO

EnergyGaugeとplayer_snapshotの未定義API Redをそれぞれ確認し、Nativeの元気から表示比と定性的な段階だけを作るDTO、同一read transactionで定義・公開住人・参加・公開履歴を読むprojectionを追加した。内面・Memory・評価理由・元気raw/capacity/level・活動kindをSerializeしない。モデルprofileも旧課金分類を含まない型へ射影する。ゲージは保留控除後のavailableと固定capacityを使う既存domainを参照し、Reactにルールを移さない。

2件の試験で、異なるcapacityでも同じ表示比、Pending、負残高、Selfイベント・未定義種別・公開payloadの余分な理由を非公開にすること、snapshotが実行/intentを作らないことを確認。Native lib Clippy/空白検査成功。新依存なし。OSキー/HTTPなし。製品入口とIPCはこの断面ではまだ旧Alphaのまま。登録時一回評価・管理操作・必要UI・App/Power/Inspectorの原子的切替と全CIは未完了であり、C3全体/IMP完了ではない。


## 断面2: 登録の明示確認と一回だけの評価

未定義Driver APIのRedから、登録定義/Pending/command receiptを同一transactionで保存し、最初の呼出しの確認だけを現在のNative readinessへ結合した。通常保存・起動・後日の設定変更・同command再送は評価を起動しない。設定不足ならPendingで保存し、有効な評価が受信済みならusage Unknownや超過時のgatewayエラーでも保存済みAssessedを正本にする。開始intentを作らず、必要な評価は共通停止中lease/時計/network/取消しと既存Native Staminaの計数・新R・一回claim・精算を使う。テスト差替えはcfg(test)だけでrendererへ公開しない。

登録再送/確認変更拒否/別command重複拒否/通常rename後Pending維持の試験1件、Pending書込み障害のatomic rollbackと設定不足で計数/生成0の試験1件、公開DTO2件が成功。固定localhost TLS追加1件は既知/Unknown/超過の3ケース・HTTP6回で、各登録のmetadata claim1/生成claim1/評価attempt1、空SOULの実応答level3/full固定capacity、再送0、Paused/intent0を確認した。WorldはそれぞれC40/H0、C0/H53、C1200/H0を保持する。既存6ケースのNative Stamina試験を置換せず追加した。

Native全targets Clippyと空白検査が成功。テストfixture初回のArc所有権と定数SQLの型誤りは修正して再確認。新依存・実LLM/有料API・OSキー/信頼設定変更なし。実OS watcherを含む全体経路ではなく、同じNative gatewayと固定TLSの証拠。App/Power/Inspector/IPC/UIの切替・最新全CIは引き続き未完了。


## 断面3: 停止中設定・時計/usage確認と新しい違反証拠

R29〜R32 / AC78/80/81/83/90の部分証拠。世界トークン設定をNative時計・同じ停止中leaseから保存し、量は正規形の10進文字列で受け取る。モデルtoken設定とNative modeの明示選択、時計確認、provider statementのusage確認/承認も同じleaseへ接続した。rendererから時計・乱数・正規化usage provenance・予約上限を受け取らない。読み取り用設定DTOに旧料金/Requests/住人別予算を含めない。設定や確認で活動intentを作らない。

未定義APIのRedから、9007199254740993 tokenの厳密保存/表示、同command再送、旧金銭field/数値入力拒否、Native gate閉鎖、健全な時計に不要な承認を出さないこと、時計の飛びに対する明示確認を検証した。時計試験の最初のfixtureは健全な時計に確認を求めてGateClosedとなったため、実際のclock reviewを作るfixtureへ直した。

自己レビューで「Unknown隔離を承認probeで解除後、手動usage補完で超過した同じ実行ID」がNative connection guardを通るRedを確認した。新規schemaの隔離証拠へevidence_revisionを追加し、違反usage revisionごとに新しいSecurityRejectedを記録する。過去のUnknown/違反の解除は新しい違反の承認にしない。新しい記録のINSERT失敗時もdurableなterminal factsから送信を閉じる。同じrevisionの再処理は記録を増やさない。未リリースのG2 schemaを直接更新し、旧DB変換/移行/コピー/削除は追加していない。

2回のusage補完と隔離保存障害あり/なしで、各新revisionの隔離、冪等な再処理、旧usage履歴保全を確認。Driverからのusage承認も、隔離書込みに失敗して受信facts/既知精算が残り、同command再送は不足分だけを補完して生成を増やさないことを確認した。口座別精算・隔離・care boundaryは独立して試みる。

接続probe/Stamina再試行の確認/承認にも、秒ごとに進む時計でStaleBudgetSnapshotとなるRedがあった。C3b-1 Memoryと同じくactorで直前に観測した一つのreadingを使い、各操作1回観測/確認・承認通信0/旧H549維持を確認した。Native送信境界での新しい観測は維持する。

最新Native desktop lib240 passed / 0 failed / 26 ignored、対象integration6 passed、全targets Clippy、全resource固定TLS11件/HTTP131、製品境界/資料219件/台帳12/空白検査が成功。新依存・実LLM/有料API/OSキー/信頼設定変更なし。固定TLSで実tokenizer精度・モデル品質・実OS watcher全経路は主張しない。製品IPC/UI/App/Power/Inspector切替と全標準CIは未完了。


## 断面4: Native経路確認と操作開始epoch

R29〜R32 / AC79/80/81/83/94の部分証拠。経路確認API未定義のRedから、同じ停止中leaseを使うNative DNS/ネットワーク観測・再観測・G2経路承認を追加した。rendererからroute snapshotは受け取らない。新しい確認は他の停止中handleを失効させ、電源変更で確認handleを使えなくする。再起動後の同command再送は保存済みreceiptだけで、新しいDNS観測やhandleの復元を行わない。

NativePower変更を登録のclock事前観測に注入したところ、中断前の処理が新しいadmission/flightを開き直し、差替えbackendへ入るRedを確認した。leaseと送信permitを操作開始時のepochへ結合し、Stop/電源変更でepochを無効化する。古いleaseからsignalを再有効化しても送信permitは閉じたまま。登録/直接評価のadmissionはclock観測より前に取得し、Pauseで閉じた信号も開き直さない。Native送信は引き続き現在のsignal/networkとsourceを照合し、共通停止中leaseで前後を再確認する。

追加5件で、経路handleの電源失効/再起動receipt、DNS中の共通lease保持とsnapshot取得・電源取消し/drop、Stop後に信号だけ再有効化しても旧操作のpermitが閉じること、登録事前確認中の電源/Pause後のbackend起動0を確認した。DNS fixture初回はinterface無しとして既存の必須観測条件により拒否されたため、実際に観測したinterfaceを返すfixtureへ修正した。製品側のinterface検証を弱めていない。

最新Native desktop lib245 passed / 0 failed / 26 ignored、全resource固定TLS11件/HTTP131、Native全targets Clippyが成功。新依存・実LLM/有料API/OSキー/信頼設定変更なし。共通Native runnerの固定TLSと差替えclock/networkによる証拠であり、実OS電源通知を含む製品全経路の証拠ではない。モデル一覧・公開管理/IPC/必要UI・App/Power/読み取り専用Inspectorの原子的G2切替と全CIは未完了。


## 断面5: モデル一覧は別の一回metadata GET

未定義API Redから、固定/v1/modelsのGETを同じ停止中backend/lease/時計/network/取消しへ接続した。Nativeで接続revision・現在のDNS/経路同意・G2専用credential adapterを確認し、10秒接続/5秒body idle/20秒total/2MiB/4096モデルの既存上限を使う。rendererからURL/任意HTTP/資格値は受け取らない。モデルIDと明記された上限の一覧は提案情報で、token能力契約の自動作成/承認やLLM生成を行わない。

新schema25で、固定の取得ID・接続revision/表示名・Native UTC/World/期間を持つimmutableなmetadata claimとoutcomeを保存する。LLMのresource execution/World/元気とは別口座ではなく、独立したmetadata通信記録である。HTTP前にclaimを保存し、同じIDは応答喪失や記録障害後も再送しない。transportのNotDispatched/Unknown/ResponseHeadersからUnsent/Unknown/Failedを区別し、outcome無しも未確定として残す。raw body/モデル一覧本文/資格情報/URLはこの記録へ保存しない。任意の一覧取得の失敗で、生成能力を自動否定/承認したり接続隔離を解除したりしない。

localhostの追加2件/4 HTTPで、未承認時HTTP前の拒否、正常GET1回・mutex/Txを待機へ持ち越さないこと、モデル能力契約/LLM実行0、同ID再送0、応答header喪失のUnknown、不正モデル情報のFailed、outcome保存障害でclaim保全、immutable記録を確認した。Native全targets Clippyが成功。直前の断面4の全lib245/ignored26・固定TLS11件/131 HTTPとは別の局所証拠であり、この断面後の全標準CIは未実施。

新依存・実LLM/有料API/OSキー利用・信頼設定変更なし。この追加試験はauth noneの固定HTTPと差替えnetworkによる証拠で、実G2 OS vault+Bearer全経路ではない。公開管理/IPC/必要UIとApp/Power/読み取り専用Inspectorの原子的G2切替は引き続き未完了。


## 断面6: 予算変更からのDormant再評価・明示手動更新

R29〜R32 / AC77/79/81/82/94の部分証拠。製品設定portがDormantの予算変更を拒むGateClosedと、Native PLACE等の入力が変わっても最低Rを再評価しないRedを確認した。予算設定は単一leaseで現在の処理が終わったidle境界に限り、Paused/Stoppedだけでなく既存intentのRunning待機/Dormantでも保存できるようにした。既存admissionを開き直さず、intent無しなら閉じたままにする。時計異常時はintentを止める。

Dormantの再評価stampへ既にNativeで計算済みのstatic input fingerprintを加えた。予算量/期間/消費だけでなく、membership/PLACE/モデル等が変わって最低Rが変わり得る場合に一度再評価する。入力と予算が同じpollではbackendへ入らない。追加の時計/抽選乱数を読まず、prep UUIDをstampに含めない。

手動期間更新API未定義のRedから、Native時計・同じlease・現在のworld revisionで明示更新するportを追加した。自動周期を任意にリセットする入口ではなく、既存ledgerのManual制約を使う。同commandは同receiptで期間を増やさず、元期間のC/H・Unknown履歴を残す。新期間へ移っても旧H549があれば通常guardはAccountingReviewRequiredのまま。

追加3件でDormantの既存intentとadmissionだけの維持、Paused後の設定では開始しないこと、Native入力変更時の一回再評価、同一入力pollで追加処理0、手動更新のreceipt再送/旧Hと履歴保全を確認した。前2件はcontrollerの条件付きbackendで、実HTTPの資金不足/復旧証拠へ読み替えない。

最新Native desktop lib250 passed / 0 failed / 26 ignored、全resource固定TLS11件/HTTP131、Native全targets Clippyが成功。モデル一覧の固定HTTP4回は上の断面5と別枠。新依存・実LLM/有料API/OSキー/信頼設定変更なし。公開管理/IPC/必要UIとApp/Power/読み取り専用Inspectorの原子的G2切替・全標準CIは未完了。


## 断面7: 登録と招待を分離したまま製品へ接続

G2の隔離基盤は登録時にpresent=1を置いていたが、現在のAlphaの登録/サンプル作成は招待を自動設定しない。未決Q52の表示例onを製品切替で採用しないため、[未決事項](../../product/OPEN_ISSUES.md)へ差を記録し、G2登録も招待待ちへ整合した。作成後参加の既定設定/選択UIは未決のまま。登録後は一回評価の有無にかかわらず別の明示招待を使う。

サンプル/個別登録/renameで勝手に参加しないRedから、登録とPending/参加待ちを同一transactionで作る共通処理へ集約した。既存参加状態はmetadata保存で変えない。通常turn fixtureは初期参加をテスト側で明示し、登録→招待→退出・themeの試験では両方向の公開通知とLLM実行0を保持した。初回の回帰は退出を前提としたfixture1件と固定TLSの初期参加fixture1件が失敗したため、製品側を戻さず、各fixtureの初期状態/操作を明示して再確認した。

全Rust workspace708 passed / 0 failed / 26 ignored、全resource固定TLS11件/HTTP131、Native全targets Clippyが成功。新依存・実LLM/有料API/OSキー/信頼設定変更なし。旧DBの互換・移行・削除・コピーではなく、製品の招待操作を保つ整合である。公開管理DTOと画面/製品入口の切替・全標準CIは引き続き未完了。


## 断面8: G2画面用のservice/adapter

未定義moduleのRedから、新しい公開protocol型とTauri専用adapterを追加した。トークン量は文字列のまま、管理のaccepted/applied revisionを保持してNativeへ渡す。登録の確認bool、設定保存、確認/承認/実行は別の明示RPCで、adapterが推論・再送・モデル能力承認を追加しない。credentialは既存と同じbinary入力で送り、拒否時もbufferをzero化する。key read、旧金銭/Requests/住人別予算、mock/mode切替、保存先/旧DB移行のAPIを設けない。

追加3件で、snapshot/保存/登録から余分な評価や開始を呼ばないこと、2^53を超える量の厳密転送、受理/適用revision、失敗時の1回呼出し、binary credential bufferの拒否後zero化とread API無しを確認。全UI83 passed / 0 failed、TypeScript/Prettierが成功。新依存なし。固定依存は専用worktreeへlockfile通り導入した。

このadapterはまだmain.tsxやNativeの製品registryへ接続していない。公開管理/残るsnapshot fieldと画面・App/Power/Inspectorの原子的切替は後続で、旧gatewayとの混在や新しい利用者向け切替flagは追加していない。実LLM/有料API/キー利用なし。最新全標準CIとC3全体は未完了。

## 断面9: 保存値と受理済み変更の公開管理投影

AC79/90/94の部分証拠。公開snapshotへ保存済みcatalogと受理済みpreviewを分けて追加し、accepted/applied revision、参加変更、公開theme通知とpending結果を同じ読み取りtransactionで投影した。変更入力は現行ResourceChangeだけを列挙し、内部Profileの旧billingClassを出力・入力から除外する。未知のkindや余分なprofileフィールドは拒否する。

未定義PlayerChangeのRedを確認し、公開管理投影3件が成功。Native全targets Clippyと差分検査が成功。保存済み値が未適用変更で書き換わらないこと、受理済みrevisionと値、旧課金フィールドの遮断を確認した。新依存・実LLM/有料API/キー利用なし。画面/製品入口の切替と全標準CIは引き続き未完了。

## 断面10: 評価・会計・復旧の公開状態と初回評価前ガード

AC77/78/80/83/90/94の部分証拠。Pendingを初回評価可能/既存試行の復旧待ちにNativeで分け、成功済み評価には再試行IDを出さない。初回評価は登録時と明示評価の共通ガードで、既存attempt、通常会計guard、未確認予算・固定出力上限にも足りない残量をcount通信前に拒否する。承認付きStaminaRetryは別経路のまま維持した。

世界残量は文字列、Uncappedはnullで公開し、過去期間H/Unknown等による通常会計guardを読み取りだけで投影する。公開snapshotには最大100件の実行会計と記憶の復旧通知、credential metadataを追加。秘密を読むvaultは呼ばず、既存credential metadata処理を同じread transactionで使える形へ共通化した。会計は実行時の接続名/モデル名、scope、usage各量とH/Rだけを列挙し、agent/purpose/内部identityを出さない。Unknownは空欄と状態を保持し、hold行の欠落をゼロ扱いしない。

未定義API/欠落fieldのRedから、binding5件と公開snapshot/設定5件が成功。失敗後の無承認再評価禁止、出力上限にも足りない予算でmetadata claim0、名前変更後も実行時名称保持、正常な評価結果+Unknownで元気確定済み・H40/残量4960/guard維持、理由非公開を確認した。共通初回ガード変更時のNative lib251 passed/26 ignored、固定TLS11件、最終Native全targets Clippyが成功。追加管理投影後の全標準CIは未実施。新依存・実LLM/有料API/OSキー読み出しなし。画面・製品入口の原子的切替は引き続き未完了。

## 断面11: 現行公開DTOだけで描画する観察画面

AC90の部分証拠。既存のファンタジー観察スタイルと小円形封筒を使う独立ResourceObserverを追加した。元気はNative ratioをCSS transformだけに使い、通常文字/ARIA/hidden/dataへ数値・容量・内部活動kindを出さない。PendingはNativeの準備待ちラベルを保つ。公開会話/参加者/活動/テーマだけを描き、描画時に評価や開始を呼ばない。テーマの同時送信は同期refで抑止し、閲覧中は新着で末尾へ強制移動しない。

module欠落のRedから、割合がCSSに限られること、準備待ちに架空のゼロを入れないこと、公開出来事/参加者/封筒と描画時service呼出し0を追加2件で確認。全UI85 passed/0 failed、Prettier、製品構造checkと差分検査が成功。まだmain.tsx/Native registryへ接続していない。新依存・実LLM/有料API/キー利用なし。製品入口の原子的切替、実画面検証、全標準CIは未完了。

## 断面12: 登録確定・準備待ち・世界トークン設定の画面部品

AC77/83/90の部分証拠。新しい公開protocolだけを受けるWORLD/住人/世界トークンのeditorを追加した。登録後のWORLD/SOULはreadOnlyで、名前/モデル等の編集を分ける。新規住人は同一form中で安定したUUIDと同期in-flight guardを持ち、外部送信・世界トークン/API料金を説明する一回評価の確認は初期未選択。設定不足/未確認は準備待ちで保存でき、後日の設定だけで自動評価しないことと招待が別操作であることを示す。

世界上限はCappedの十進文字列またはUncappedのnullで保存する。上限なしは継続料金の確認を要し、周期/タイムゾーンと過去C/Hの保全を説明する。金銭/Requests/住人別walletを増やさない。module欠落のRedから、確定定義の読み取り専用、新規一回確認の未選択/説明、2^53超の文字列上限と旧wallet非表示を追加3件で確認。全UI88 passed/0 failed、Prettier/差分検査が成功。実submit/Native registry/実画面の検証と製品入口切替、全標準CIは未完了。新依存・実LLM/有料API/キー利用なし。

## 断面13: サンプル確認と公開管理画面の接続

AC77/83/90/94の部分証拠。新しいserviceを使う管理画面を追加。初回はローカルのサンプル案を読み、内容確認後の登録確定でのみ保存する。登録/評価/招待と世界設定/期間更新/お世話を別の明示操作にし、確定定義はeditorへ読み取り専用で渡す。住人の元気は段階ラベルと描画比率だけで、世界のC/H/残量はNativeの十進文字列をそのまま表示する。旧DBは存在の案内だけで、移行/削除/コピーの操作を出さない。

module欠落のRedから、ローカル初期導線・描画時service呼出し0・移行操作無し、Native残量/準備待ち/明示招待/内部元気値無しを追加2件で確認。全UI90 passed/0 failed、Prettierと差分検査が成功。Native管理投影までの全Rust workspaceは711 passed/0 failed/26 ignored（81 suites、admin-workspace.log）。

管理画面部品はまだ製品入口へ接続していない。接続・モデル準備/復旧の必要操作、Native registry/App/Power/Inspectorの原子的G2切替、実画面検証・全標準CIは未完了。新依存・実LLM/有料API/キー利用なし。

## 断面14: 通知駆動のG2 background schedulerと終了待ち

AC81/82/94の部分証拠。G2 DriverへNative backendを使うbackground入口を追加し、起動/管理変更/世界予算変更/お世話/電源の通知または15秒以内の時計heartbeatまで待機する構成にした。次の期限はドメインの既に観測した単調時計値から求め、待ち時間計算のために時計/抽選乱数を追加取得しない。owner gate喪失はintentを外し、復帰だけでは自動再開しない。新しいruntime mode selectorはない。

終了要求は一度だけ受け付け、既存のoperation epoch/flightを無効化する。idle待ちは短周期pollではなく、lease解放の通知を登録してからbusyを確認し、通知の取りこぼしを避ける。元flightの終了前にidleを返さない。

API欠落のRedから、3件でPaused起動時backend0、Startで即時起床、Dormantの同一入力でbackend1回のまま、管理変更で一回再評価、短い固定時計試験の高速idle loop抑止、owner gate喪失/復帰でbackend0・intent無し、shutdownの一回受付/元flight待ちを確認した。全Native targets Clippyが成功。この局所試験を長時間CPU測定や実OS電源通知の証拠に読み替えない。新依存・実LLM/有料API/OSキー利用なし。製品App/Power/Inspector/registryへの原子的接続、性能計測spanのG2実行経路への引継ぎ、実画面・最新全標準CIは後続。

## 断面15: 所有ウィンドウの電源通知受け口をG2へ対応

AC81/82/94の部分証拠。既存のowned HWND/subclass/登録解除処理を維持し、通知受け口をNativePowerSinkへ集約してG2 Driverの同期epoch無効化へ渡せるようにした。Focus/visibilityは電源通知へ変換しない。IPCへHWND/receiver/擬似電源通知は追加しない。現在の旧製品/検証callerも同じ受け口を使い、後続でG2 callerへ切り替える。

trait欠落のRedから、電源message分類とG2へのSuspend/Resume伝達の2件が成功。再開だけでintentを戻さず、fixtureの既存評価以外の実行を増やさない。Native全targets Clippyに加え、app-shell/custom-protocol/secret-boundary-proof/playable-proof/tauri/testの全targets Clippyが成功。最初の補助checkはtauri/test feature無しで既存registryテストを含めたため失敗し、標準CIと同じfeatureで検証し直した。

この追加試験はNative受け口/分類の証拠で、G2 Driverを実際の所有ウィンドウへ設置した全経路証拠ではない。新依存・実LLM/有料API/OSキー利用なし。原子的な製品setup切替と実ウィンドウ検証、最新全標準CIは後続。

## 断面16: G2 Appの読込・操作・エラー表示

AC90/94の部分証拠。新しいserviceだけを使うResourceAppを追加し、観察と管理をまとめた。Native snapshotを受け取るまで残量/状態を仮置きしない。同時readは一つにまとめ、操作は同期refで重複を抑止し、古いread完了→明示操作一回→保存結果readの順で確認する。失敗した操作を自動再送しない。非表示中はUI read pollを控えるだけで、Nativeの会話/power stateを変更しない。pollエラーは操作のfeedbackと分け、読込復帰で古いpollエラーを消す。

エラーは既知codeの日本語だけを表示し、任意のNative/transport文字列を反射しない。module欠落のRedに加え、未知名constructorがObject prototypeからfunctionへ解決されるRedを確認し、own propertyのallowlistだけへ修正した。初期読込に仮の残量・runtime modeを作らずserviceを呼ばないSSR試験、任意の本文/例外/object/prototype名を反射しない試験を追加。全UI92 passed/0 failed、Prettier、フロントエンドbuildと差分検査が成功。

SSRと型/buildの証拠であり、実ブラウザのsubmit/Native registry/製品起動の検証ではない。main.tsxはまだ旧入口のまま。接続/モデル/必要復旧UI、Native IPC、App/Power/Inspectorの原子的切替、性能計測spanの引継ぎ、実画面/全標準CIは後続。新依存・実LLM/有料API/キー利用なし。

## 断面17: 接続・モデル・キー・経路の明示準備

AC77/78/80/83/90/94の部分証拠。管理画面へ接続/モデルの段階表示を接続した。接続先と認証、APIキー登録/削除、Nativeの経路確認/承認、明示モデル一覧GET、固定ID/上限の手入力、モデル安全条件の確認、外部送信の有効化を別の操作にした。保存や一覧取得だけで能力確定・持続力評価・会話を開始しない。キーはReact stateへ置かず、送信前に入力欄を消し、既存binary adapterへ渡す。raw read APIは増やさない。

手入力に架空のcontext/output能力値を初期設定せず、総出力にreasoning等を含む根拠を別途確認する。Nativeが現在許可するResponses経路、外部送信とAPI料金を明記。既存モデル変更でC/H・確定元気をリセットしない。反映待ちの接続/モデルのpreviewは編集に使い、Nativeの現行revisionへ反映されるまで送信/キー/安全条件の操作を控える。

経路確認の中間結果で共通dialogが閉じないようcloseOnSuccess=falseを追加し、既存dialogの既定動作は維持した。新規接続/モデルformは成功した後だけ新しいUUIDへ移り、同じ登録の意図を再送しない。

module欠落のRedから、描画でservice呼出し0、送信先/料金/手入力/総出力/キーpassword表示、旧walletや能力の自動採用無し、受理済みpreviewと適用前のネットワーク操作抑止を追加2件で確認。全UI94 passed/0 failed、Prettier/フロントbuild/製品構造check/差分検査が成功。SSR・型/buildの証拠であり、実submit/キー保護/経路承認の全経路は未検証。Native registry/App/Power/Inspectorの原子的切替、必要な復旧UI、実画面/最新全標準CIは後続。新依存・実LLM/有料API/OSキー利用なし。

## 断面18: 住人のモデル選択と評価確認に現在の送信先を表示

AC83/90の部分証拠。住人editorで選んだモデルの接続名/API URLを表示し、個別の持続力評価の確認にも現在適用済みの送信先を出す。登録/モデル選択には適用済みcatalogを使い、未反映または適用失敗の編集previewを実送信先として案内しない。編集用previewとNative送信sourceの区別を維持した。

送信先が表示されないRedから、登録済みモデルの確認した接続名/URLの表示を追加1件で確認。全UI95 passed/0 failed、Prettier/差分検査が成功。反映前のモデル能力を自動採用せず、Nativeの現行source確認と予約・一回claimを置き換えない。実submit/Native全経路/最新全標準CIと製品入口切替は引き続き後続。新依存・実LLM/有料API/キー利用なし。

## 断面19: 有限復旧・利用実績・時計の確認画面

AC80/81/83/90/94の部分証拠。Nativeのreview→表示内容の承認→明示実行を使う復旧画面を追加。持続力再試行・接続確認・記憶整理は今回のtoken/metadata/生成上限と元Hを表示し、確認画面を開く/見積を作るだけでは推論を送らない。実行ボタンの一操作で承認と実行を一回ずつ呼び、試行時にUIのquoteを外して自動再送しない。成功済み持続力の再評価は出さない。

Unknown実績は空欄と状態で表示し、プロバイダー明細の入力/出力は空欄から明示確認して承認する。Nativeの時計候補・期間・残るHだけを確認し、ブラウザ時計を候補として渡さず、承認で会話を自動再開しない。記憶通知は所有者と復旧操作だけで、元記憶/木/失敗本文を出さない。通常の実績表にはagent/purpose/金銭を出さない。

module欠落のRedから、2^53超の上限文字列/元H/料金・有限回数と描画時実行0、Unknown空欄/保留/保存名称/描画時service呼出し0を追加2件で確認。全UI97 passed/0 failed、Prettier/フロントbuild/差分検査が成功。Knownで精算receiptだけ欠けた状態の専用修復操作は未実装で、実績を捏造して埋めない。

SSR・型/buildの部分証拠。実submit/停止要求と未開始RPCの競合/Native全経路は未検証。Native側の操作開始世代をUIの明示意図へ結び付けた入口と中断UI、App/Power/Inspector/registryの原子的切替、最新全標準CIは後続。新依存・実LLM/有料API/キー利用なし。

## 断面20: 停止前の遅延操作をNativeの元世代へ結び付ける

AC79/80/82/94の部分証拠。画面が以前に送った操作のRPCがStop後に初めて処理される場合、処理開始時の新epochだけを捕まえると古い意図を再開できてしまう。Native snapshotから得るプロセス固有session/epochのOperationContextを追加し、IPC用Start/初回評価/モデル一覧の入口では元contextを取得したleaseへ結び付けて確認する。contextは予算/接続/鍵/通信の許可を代替しない。登録は不変定義とPendingを保全し、古いcontextでは確認済みでも評価を始めない。

adapterはこのcontextを文字列のまま引き継ぎ、Stop時に破棄する。停止前に始めたsnapshot応答でも復活させず、新しいsnapshot無しにネットワーク操作を送らない。missing contextを旧形式へフォールバックしない。Nativeの元epoch/flightと確認済みusage/Hを保持し、承認付き復旧の既存capabilityは変更しない。

API欠落とadapter未拒否のRedから、Native2件でStop前contextのStart/評価/GETをHTTP前に拒否、登録はPending、metadata0/追加生成0、別session拒否、2^53超epochの文字列保全、数値/非正規の十進文字列/未知field拒否を確認。adapter2件でStop後のfresh snapshot必須・古いreadによる復活無しを確認。Native全lib258 passed/0 failed/26 ignored、実App/検証bin全targets Clippy、同ガードを通す登録fixtureを含む固定resource TLS11件と再度Native全targets Clippyが成功。UIはこの断面まで99件成功。新依存・実LLM/有料API/OSキー利用なし。

新入口はまだ製品registryへ接続していない。実RPCの順序/原子的App/Power/Inspector切替と最新全標準CIの証拠は後続。これを既存Rust内部入口を使う旧製品の修正完了とは扱わない。

## 断面21: 待機中・送信中の中断要求を画面へ接続

AC79/80/82/90の部分証拠。画面の操作順序を単一のgateへ集約し、古いreadを待つ間に停止要求があれば、その後のwrite/RPCを送らない。送信済みの処理では結果readを保ち、失敗や中断を自動再送しない。gateはUIの要求順序だけを扱い、実際の開始/通信/費用/保留はNativeで判定する。

ResourceAppに全体の停止要求ボタンと、busyな共通dialogの停止要求を追加。通常の操作queueを通さずStopだけを要求し、新しい開始・推論を割り込ませない。停止中は新しい操作を控え、Nativeの保存状態を読み直す。画面非表示はNative停止へ変換しない。旧Appのfeedbackには新callbackが無いため、既定dialog挙動を変更しない。製品文言も実装名ではなく時刻・送信先・安全条件を説明する形へ整えた。

module欠落のRedから、古いread待機中の中断でwrite0、送信済み処理の重複0と結果read維持、失敗一回のままで次の明示意図を受け付けることを追加2件で確認。全UI101 passed/0 failed、Prettier/フロントbuild/製品構造check/差分検査が成功。Nativeとの実RPC順序・実dialogでの中断は未検証であり、断面20の元contextを使う製品registryへ原子的に接続してから確認する。新依存・実LLM/有料API/キー利用なし。

## 断面22: App・Power・InspectorをG2へ原子的に切替

AC79〜90/94の部分証拠。通常AppはResourceDriver・Generation2Store・ResourceAppへ接続し、registry/build permissions/CSPの30コマンドを一致させた。旧料金・回数・Mock/step・秘密取得のIPCを登録しない。Start/評価/モデル一覧/登録は元OperationContextへ結び付ける。型不正のJSON/raw入力も固定エラーとし、原入力を返さない。G2専用ディレクトリとlockだけを開き、旧DBの互換処理・移行・コピーを行わない。

Memory Inspectorは独立した開発者保存先のG2 DBをreadonly/query_onlyで開く。25個のschemaと世代を検査し、回復処理や鍵アクセスを行わない。Pendingの元気を仮の値で埋めず、世界トークン／実行・口座別の診断を開発者側だけへ返す。既存Memory・checkpointを変えない試験2件と、実registry3件が成功。

過去の有料campaignのCLI・文書は現仕様から退役し、過去文書をHISTORICALとして保全した。現行playable binaryはG2のPending3名・無通信画面fixtureのみ（2件成功）。counted binaryは有限Alpha計画の検証のみ（3件成功）で、鍵・通信・推論の実行経路を持たない。これらは500正常ターンや実モデル品質の代替証拠ではない。

実Wry Debugの通常registry/raw入力/OS保管/同ID再実行なし/秘密非返却/削除が成功し、cleanupComplete=true。G2 OS保管から固定localhost TLSへのBearer取得とcount/生成・Known/Unknown/超過の事実・保留を確認し、試験所有のUUIDダミー鍵を削除した。所有HWNDへの合成通知でfocusでは継続・suspendで意図無効化・resumeで自動再開なし・破棄時subscription解放を確認した。実際のOSスリープ試験とは区別する。

Phase Aの計測を新Driver cycle/turn/待機/count/送信/decision/utterance/summary/発言抽選へ接続。共通transportのheaders/body、資源ledgerの予約/精算spanを維持し、業務時計・乱数・リクエストを追加しない。最新全標準CI・Release Wry・統合レビューはこの断面の後続で確認する。C4/C5と関連IMPの採用/実装中は継続。

## C3b-2統合とmain回帰

[PR45](https://github.com/mikoto2000/Mederium/pull/45)を検証済みhead ad01b560aa0ae8ba7426fdd3fb1768d5b4d0a36b指定で通常merge c999e96a3e320d0b1a43224ff9ced859ebca0dfdした。標準52項目を同headで新規実行し全成功、流用0。Rust workspace717 passed/0 failed/28 ignored、UI101、固定resource TLS12件/143 HTTP、Native5件が成功。通常/開発者のDebug・Release、registry/資格情報namespace/profile/read-only Inspector/Clippy/資料/台帳と隔離安全試験を含む。全52ログのSHA256・22コミット・実Wry binary/結果/ログのSHA256を[manifest](CI_RESULTS.json)へ記録した。

確定コードの実Wry Debug/Releaseはいずれもpassed=true、dummyOnly=true、cleanupComplete=true、実推論無効。独自root証明書を固定localhost clientだけへ渡し、OSの証明書信頼は変更していない。G2 OS credentialのBearer送信と同じNativeの会計を検証し、試験所有UUIDのダミー鍵を削除した。所有HWNDの合成電源通知は実OSスリープとは区別する。WebView終了時のChrome class解放の診断出力があったが、試験判定・OS鍵削除・process終了は成功した。秘密本文/そのhashは証跡へ記録しない。

検証headとmerge後mainのtreeはともにe6e95ee3796fb31327f402f0c247b40f3c2f1318。mainでRust717/0/28 ignored、UI101/0、製品境界/資料/台帳12/ambient4が成功した。main回帰の3ログのSHA256もmanifestへ記録した。各断面の当時の未完了記載を保持し、この節を現在の統合状況とする。

自己レビューは同一担当であり第三者レビューではない。GitHub review/thread/comment各0、Documentation/Product Foundationはdisabled_manually、検証head/merge mainのworkflow実行0。READMEの承認済みローカルCI・自己レビュー代替に従い、強制や保護迂回なしでマージした。新依存なし。実LLM/有料API・実モデル品質・実tokenizer精度・実OSスリープは未検証。

App/Power/readonly Inspectorの通常入口はG2へ切替済み。C4の活気/残量アラート/任意期間の利用量/CSV/旧内部経路撤去、C5の独立診断build/500正常Fakeターン/性能比較/有限Alpha計画は継続し、IMP-026/031/043全体の完了とはしない。記録追補を別PRで通常mergeし、main資料回帰と専用worktree/ブランチの安全なcleanup後にC4へ進む。
