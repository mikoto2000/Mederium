# Phase 3 実行記録

## 現在の判定と証跡

Windows x64のPlayable Alpha実装として、有限5口座・3予算方式・部分精算/Unknown/旧期/債務訂正、native送信と停止/復旧、本人経験の有限文脈、公開モード/最小観察UIを統合した。自己管理LLMの[製品試験10推論](product-campaign.json)と、公式Responsesの[入力計数＋生成](COUNTED_PROVIDER_TRIAL.md)を別の許可で実測済み。後者はclean HEAD `6b30e94`で入力70/出力10/料金0.0000975 USD、全5口座精算・保留0・専用キー削除まで合格した。過去のUnknownは保持し、追加実API許可は残さない。

最終公開前レビューで、計数契約の固定snapshot形式を必須化し、元気に加えて人格別の処理段階も通常DTOから除去した。Redは別名を受理するcontract/処理段階が残るSerialize、Greenはmodel_contract6・inference_binding15・native計数10・非投影1・UI36/build。前のclean HEADではローカルCI全25項目が合格し、今回の最終SHAも同じscripts/local_ci.ps1で検証してから通常マージする。対象SHA・CI・レビュー・マージ状態は[PR #7](https://github.com/mikoto2000/Mederium/pull/7)を正本とする。Actionsの無料枠枯渇につき、利用者が両workflowを停止しローカルCI代替を承認した。hosted成功を主張せず、保護ルールを迂回しない。

最新UIは[実画面確認](LATEST_UI_CHECK.md)、対応範囲は[LIMITATIONS](LIMITATIONS.md)、安全性は[SECURITY_REVIEW](SECURITY_REVIEW.md)。Phase 4の個別記憶/圧縮、全47画面/DEV専用ビルド、全OSと人間による楽しさ評価は今回の機能合否へ含めない。以下は実装中の時系列記録であり、各時点の「未解放/未実行」を現在の状態と混同しない。

## 最新の限定提供元試験（2026-11-29）

18:05 JSTの追加診断試験も計数/生成2通信で終了。入力70/出力10、結果Valid、固定分類unknownUsageのみtrue、精算Unknown、専用キー削除確認。全実試験の合計通信4回。公式Responsesのzero cache writeを従来parserが拒否する問題をローカルでRed確認し、Responsesだけ整数0と整合した内訳を受理する修正を追加した。既存のUnknownは変更しない。原応答がないため今回の具体的な未知fieldは断定しない。関連テストはresponse_contract 12 + inference_evidence 7が合格。詳細と数値証跡は[限定試験記録](COUNTED_PROVIDER_TRIAL.md)。

clean HEAD `d56650e` のローカルCI全25項目合格後、明示許可された計数1＋生成1を実施。入力70の一致と生成結果Validを確認したが、対応外課金条件の検出により生成の金額精算はUnknownを保持し、試験は未合格。試験キー削除確認、追加通信なし。[数値証跡と制限](COUNTED_PROVIDER_TRIAL.md)を参照。通常の計数提供元gateは閉じ、Phase 3完了/マージは未実施。

後続修正は対応外課金の固定boolean分類を追加し、原応答/任意field名/値を保存しない。旧receiptを上書きせず同一revisionの再確認を維持し、既知tokenとUnknown金額を保全する。明示nullのservice tierを標準料金確認に使わない。Red（分類未実装/明示nullの区別）→Green: response_contract 11、inference_evidence 7。通常ライブラリのrestricted実行では既知のloopback通信制限7件が失敗したため、最終ローカルCIは通信fixtureを許可した実行で確認する。

## 通常接続確認と復旧の確認画面・承認handle

R03/R05/R07/R08/C16/C28: 通常review/approve未実装のE0599、確認画面module-not-found、実IPCのCommand not foundをRed確認後、migration27に通常接続確認の承認receiptを追加した。通常/復旧で同じ固定架空本文・新ID・短期quoteを使い、追加予約とreceipt/archiveを原子保存する。復旧は元保留revisionを照合し、通常quoteを復旧capabilityとして承認しない。失敗時の全rollbackと、metadata replayに送信権限を付けないことを検証した。

UIは宛先/model/最大出力/固定本文/1実行の金銭と5scopeの数量を示し、別のcheckbox承認後に1回だけ実行する。body/価格/経路をIPCから受けず、native owner IDとprocess内handleだけを受ける。handleは最大32・同一profile置換・単調時計120秒/根拠の期限・power epochで失効する。古い/置換済み/期限切れ/スリープ前のhandleと、承認コマンドreplayが新予約/再送を作らないことをdriver unit2で確認した。

review_connection_test/approve_connection_test/cancel_connection_testを加えて25 commandのmanifest/handler/ACLを一致させた。確認中は専用leaseを持ち、取消しても進捗/会計保存が終わるまで排他を解かない。実行結果のbodyは検証済みの短文だけで、provider error/headerは返さない。GUIのnative_inference_readyはG1/G3全検証までfalseを保持し、承認IPCをGateClosedにする。

Windows明示testでは、実OSのloopback経路/通知と一時SQLite・127.0.0.1仮serverを通してnative driverのreview→承認→HTTP→header/5scope精算→replayを検証し、1 PASS。活動C1・4金銭制約の各C3・請求台帳1実行3、2回目はmetadataのみ・TCP追加接続なしを確認。通常gateway6・quote/復旧unit6・migration/reopen1・driver handle2・実IPC registry1、UI25 tests/build・全target Clippyが成功。この時点のデスクトップ全体298 PASS / 9 ignoredを確認。後述の有料課金項目guard修正後に再回帰する。実Wry/G1と世界のLive進行・資格情報/不明実績照合は次工程で、Playable Alpha完了とは扱わない。新依存なし、実API/実キー/有料利用は0。

## 接続確認専用の活動予算・管理UI

R03/R05/R07/C16/C28: ConnectionTestBudget variant/読取/overview未実装のE0599/E0609と専用フォームSSR失敗をRed確認後、追加migration26でworld所有の接続確認活動口座を管理queueへ接続した。通常AGENTの口座とは所有者・設定table・revision targetを分け、容量変更/単位・補充方式変更/初回付与の規則は共通処理へ集約した。専用口座と全体4scopeで計画し、mock100を流用しない。

integration2 testsで重複コマンドの付与なし・容量編集だけではGを増やさない・別操作の有限補充・金銭0の全体4scopeを伴う無課金回数予約・旧Unknownを保った単位切替・AGENT口座への非干渉を確認。unitでは最終設定UPDATE失敗で、旧active/revisionと新口座/初回付与まで全rollbackした。既存AGENT活動予算3 tests/rollback unitも成功。

ApplicationService/platform経由のsave_connection_test_budgetを追加し、manifest/handler/ACLを22 commandで一致させる。予算画面から共通timezoneに従う有限の初期10回を設定でき、停止条件をnativeで検証する。UI23 tests/build・通常全target Clippy成功。デスクトップworkspace294 PASS / 8 ignored、doc test・GUI全target Clippy（警告拒否）・実IPCの保存/replay/remote拒否が成功。新依存なし、実API/実キー/有料利用は0。

利用者によりProduct Foundation/Documentationの2 workflowは一時停止済み。Phase 3完了・レビュー・ローカルCI合格による通常マージの許可を採用し、hosted CIの未実行を成功扱いにはしない。

## 接続確認の専用排他leaseとpower/経路permit

R03/R07/R08/C16/C28: 未実装begin/operation fieldのE0599/E0609と、接続確認中表示のSSR失敗をRed確認。世界停止中の非simulation操作に専用leaseを設け、モデル/経路/管理編集・二重開始・新turn・時計承認をnativeで拒否する。取消しても処理が終わるまでleaseを保持し、dropで確実に解放する。power/終了で同期無効化し、復帰や次leaseで古いpermitを復活させない。確認中は時計異常の監視を続け、管理queueの適用だけ止める。

承認済み新ID復旧のnative入口は、このleaseとWindows network notificationの両permitを共通gatewayへ渡す。開始前失敗では未送信の新予約だけを解放し、旧Unknownを残す。DB/不変条件・進捗保存失敗はdriverをfail closedにする。HTTP待機中にactor lockを保持せず、接続確認が終わるまで終了待機も完了扱いにしない。公開HTTP/復旧IPCはまだ追加していない。

新規driver2 testsで排他・取消後保持・power復帰/次leaseでの旧許可無効化と、拒否した開始command IDの後日replayでも開始しないことを確認。UI21 tests/buildが成功。driver21・通常workspace289 PASS / 8 ignored、doc test・通常/GUI全target Clippy（警告拒否）、実IPC registry test・文書90/境界/format/差分検査が成功。新依存なし、製品実API/実キー/有料利用は0。

### 直近CIの状態

head dcdbd5dまではProduct/Documentationとも成功。後続3a3392dの[Product](https://github.com/mikoto2000/Mederium/actions/runs/46187237760)・[Documentation](https://github.com/mikoto2000/Mederium/actions/runs/46187237790)は全jobが約4秒・steps空で失敗し、ログ取得もBlobNotFound。テスト開始前の失敗として扱い、ローカル成功をCI成功へ置換しない。注記APIはコネクタ対象外で、非ログインbrowserからprivate repoの注記は読めず、原因は利用者から、private repositoryのGitHub Actions無料枠枯渇と確認された。アカウント/支払設定は変更せず、CIを未完了として維持する。

## モデル能力・料金の停止中編集UIと実IPC

R03/R05/R07/C16/C28: 新component未実装のmodule-not-foundと実command registryのCommand not foundをRed確認後、能力/API形式/出力parameter・確認元/日時/期限・無課金/固定/従量料金・未検証UTF-8見積りを画面から編集する導線を追加した。料金未確認を無課金へ変換せず、固定料金はエラーを含む応答ごとの契約に限定と表示する。上限保証のない見積りで厳密token/従量課金を開放しない。

ApplicationService/platform adapter経由の専用save_model_contractを追加し、manifest/handler/ACL/検査を21 commandで一致させた。native actorが停止中・run_intent=false・power/activeを確認し、3 revision CASと根拠の期限をstorageで検証する。snapshotには料金/能力のmetadataだけを返す。実IPCでremote origin拒否・不正ID拒否・USD 9007199.254740993の正確な保存/再読込・同一command replayを確認し、実推論flag=falseを保持した。

UI20 tests/build/format、実IPC registry test・GUI全target Clippy（警告拒否）が成功。GUI構成workspace289 PASS / 8 ignored、doc test・format・文書90/境界/PR差分検査も成功。実Wryでのフォーム操作とG1/G3/実gatewayの公開は未完了で、保存をEndpointTested/Playable Alphaの達成と扱わない。新依存なし、実API/実キー/有料利用は0。

## 接続保留の明示新ID・追加予約による復旧

R03/R05/R07/R08/C16/C28: 未実装review/approve/execute_recoveryのE0599をRed確認後、migration25へ復旧承認metadata/結果receiptを追加した。nativeが固定の架空本文・新UUID・最大1024出力で短期quoteを作り、追加金銭1実行分と5scopeの予約数量を十進文字列で返す。quoteは送信権限ではない。明示承認後に、保留revision・profile/契約/接続/同意・予算snapshot/時計を再照合して、承認と新予約/archiveを同一transactionへ保存する。旧executionとUnknownは変更しない。

native integrationでは旧H3に新H3を追加し、送信前に新実行を取り消した後も旧H3だけを保持する。unitでは成功確認時だけ対象保留をCAS解除し、費用C3と旧H3を並存させる。期限切れ/設定変更のquoteは承認・新予約なし。最終scope保存失敗は承認/新archive/全新Hまでrollbackする。応答待ちのprofile変更後は、費用を確定しても保留を解除しない。command receiptの再読込はmetadataだけで、HTTP実行権限を返さない。

復旧unit5・gateway integration5が成功。復旧結果receiptの保存失敗でも、保留解除/新金銭だけをrollbackして先行header/回数と旧Unknownを維持し、HTTPを呼ばないDB再適用で一度だけ確定した。通常workspace287 PASS / 8 ignored、doc test・全target Clippy（警告拒否）、format・文書90/境界/差分検査が成功。公開IPC/実用UIへのreview handle管理・同意確認/Driverへの接続は未完了で、製品実LLM利用は未開放。旧隔離LLM許可を再利用せず、実API/実キー/有料利用は0。Summaryの本文喪失復旧はPhase 4で別に扱う。

## 永続接続保留とintent直前の再検証

通信/HTTP拒否/資格情報echoの保留を、executionごとの重複しないeventとconnectionごとの単調revisionで保存する。migration24を追加し、旧1〜23は変更しない。通常prepare・予約・native intent commit・claimがactive保留と固定revisionを照合し、設定変更/停止/再起動では消さない。未完了native通信を復旧した場合も保留を作り、自動再送を止める。取消/permit失効はライフサイクル側の明示再開と区別し、機械的な接続障害へ変換しない。

未実装hold読取/intent入口のE0599をRed確認。binding13・保留保存失敗のrollback unit1・gateway4が成功。保留INSERT失敗では今回のheader/回数・金銭・保留event・最終receiptまで全rollback、既存Hを保つ。追加復旧行列と通常workspace281 PASS / 8 ignored、doc test・全target Clippy（警告拒否）・文書90/境界/差分検査が成功。明示新ID/追加予約・費用承認による保留復旧は未接続で、製品UI/gatewayを有効化しない。

## 所有者からの承認経路選択

共通gatewayのprepareはnativeの所有者/profile/connectionから最新の保存済み承認snapshotを読み、全bindingを改めて検証する。呼び出し側からURL/IP/承認revisionを受け取らず、実HTTP直前の再観測は維持する。新method未実装のE0599をRed確認後、gateway integration4（接続revision変更時の旧承認拒否を含む）・driver19・native全target Clippy（警告拒否）が成功。判断JSON parserをdriverから共通native moduleへ移した。新migration/依存なし。全体276件は直前head e2e4fa2の結果で、後続headのCIと区別する。

## 共通native gatewayの単発実行

R03/R05/R07/R08/C16/C28: 未実装moduleのE0432をRed確認後、nativeのprepare済みsnapshotから予約・private credential lease・全候補再観測・intent・一回限定claim・HTTP進捗保存・用途別検証・最終精算を接続した。単一の実行IDを消費し、自動retryや失敗時の別adapterへの切替は持たない。未送信段階の失敗は元予約を0精算し、送信後の取消は証拠に応じてUnknownを保つ。

native integration3 testsが成功。無効permit/変化したnetworkでは未送信0、localhostの正常本文と4001文字の用途不適合本文は両方とも回数1/一実行金額3を確定し、4金銭制約へ各3を反映する。同一IDの再実行は接続前Conflict。送信をserverが観測した後の取消では回数H1/各金銭H3と費用未確定を復旧後も保持する。判断JSONは既存のnative parser、発話のtrim/byte/scalar上限はdomainの共通規則を使う。HTTP/usage確定は本文採否や最終permit失効で取り消さない。

通常workspace276 PASS / 8 ignored、doc test・全target Clippy（警告拒否）、format・文書90/境界/差分検査が成功。これはnative内部の接続で、driver/公開IPC/実用UI・永続接続保留/新ID承認復旧には未接続。Summaryのcoverage/head採用はPhase 4であり、この本文検査だけで圧縮成功としない。実API/実キー/有料利用は0。

## 最終結果・未送信証拠・Unknownの原子精算

R03/R05/R07/R08/C16/C28: 未実装cancel/failure/response入口のE0599をRed確認後、migration23へnativeの最終通信receiptを追加した。claim未取得かつ生存中のNotSent/SendIntent、または元の所有claimとtransportのNotDispatched証拠がある場合だけ、CancelledBeforeSendへ単調に進め、全originのHを解放して既知0の実績/一実行費用を保存する。statusを一時的にもNotSentへ戻さず、Interrupted/Unknownや既知headerからの未送信化を禁止する。

最終応答/失敗receiptと、保持したrequest-time料金・独立usage/結果・5scope精算を同一transactionへまとめた。header確認済みなら回数1を再計上せず、不明な通信はHを残す。結果本文が未取得のMissingを、不正な本文Invalidと分けた。最終事実の異なる再適用はConflict、同一証拠と数量のDB再適用は冪等とし、HTTPを再送しない。

新規integration3とunit1が成功。intent前/claim前の取消、claim後に未送信だった取消、Unknown/headerの未送信への偽装拒否、成功応答と取消の相互排他、最終receipt失敗時の全rollbackを確認した。既に別transactionで確定したheader/回数はrollbackせず維持し、未確定金銭H3も保持する。binding integration10・会計evidence6とnative全target Clippy（警告拒否）が成功。通常workspace273 PASS / 8 ignored、doc test・全target Clippy（警告拒否）が成功。共通gateway/driver/接続保留・新ID復旧UIへはまだ未接続で、実API/実キー/有料利用は0。

## 本文待機中のHTTP事実と回数の独立保存

R03/R05/R07/R08/C16: HeaderObserver未実装E0405/E0425とrecord_native_headers未実装E0599をRed確認。実peer照合後、本文/redirect/長さ判定の前にnative observerをawaitする入口を追加し、migration22へstatus数値だけのreceiptを保存する。所有claimを要求し、HTTP事実と回数口座の実績1を同じtransactionで確定する。金銭/tokenは本文の根拠がそろうまでHを残し、ヘッダーだけで全口座を確定しない。raw header/body/key/hashは保存しない。

同じstatusのreceipt再適用は冪等、異なるstatusはConflict。保存失敗では本文処理を止め、TransportErrorには取得済みheadersの事実を残す。receiptと回数の保存失敗は両方rollbackする。回復時は確認済み回数C1を保持し、金銭H3だけUnknown、未完了結果はMissingにする。後続のusage/金額精算で回数1を再控除せず、1実行の金額3を一度だけ記録する。

新規5 tests（HTTP通知2/保存・復旧1/rollback1/実loopbackとの組合せ1）が成功。loopbackでは本文が待機中のままDBの回数C1を確認して取消し、金銭C0/H3を保持した。transport unit7・HTTP integration6・binding integration7とnative全target Clippy（警告拒否）が成功。通常workspace269 PASS / 8 ignored、doc test・全target Clippy（警告拒否）・format・文書90/境界/PR差分検査も成功。従来post_chatは隔離transport試験用の通知なしwrapperを保ち、製品共通gatewayでobserved入口を使う接続は次工程。実API/実キー/有料利用は0。

## 失効済みpermitのタスク参照解放

R07/R08/C16: すでにinvalidate済みのguardをpollした後、呼出し側taskが解放されない失敗をWeak参照でRed確認。古いepochがwake後にwakerを再登録し、世代別cleanupでは消せないことが原因だった。登録lock内で有効世代を確認し、失効済みtaskを保持しないよう修正した。新世代のwakerを旧guardのDropで消さない既存条件は保持する。

permit7 tests・fenced HTTP5 tests・native全target Clippy（警告拒否）成功。Clippyのno-op waker指摘は実際のwake有無も記録する寿命追跡testへ修正し、検査を緩めていない。直前の全体263件はclaim実装時点の結果で、本修正後の全体回帰とは区別する。実API/実キー利用は0。

## 送信直前の再照合と一回限りのdurable claim

R03/R07/R08/C16: 未実装claim_bound_dispatchのE0599をRed確認後、追加migration21にexecution ID一意のdispatch claimを保存する入口を追加した。send intentが記録済みで、5scopeすべてが未精算Heldのまま・定義activeであること、owner/turn・モデル/接続/契約/credential版・期限・時計確認・guard、再観測経路と最新の永続承認を同じwriter transactionで再確認する。commit後だけ、Serialize/Debug/Cloneのない所有tokenを返す。

同じ実行IDのclaimは常にAlreadySentとし、recover後に許可を復活させない。claim前のモデル/経路の正当な変化ではHTTPを開始せず、元Hを勝手に解放しない。資格情報の利用不可/版変更はStale、ストレージ障害はStorageとして分離した。既存の凍結条件照合と承認読取をtransaction内helperへ共有した。

binding integration6とroute consent4に加え、通常workspace263 PASS / 8 ignored、doc test・全target Clippy（警告拒否）・format・文書90/境界/PR差分検査が成功。送信意図前の拒否・durableな同ID再取得拒否・再起動後Unknown保持、send intent後の経路/モデル変更を確認した。このclaimを共通HTTP gatewayへ必須接続する工程と、未送信証拠/通信/usage/口座別の結果保存・接続保留/明示復旧は後続で、低レベルtransportの単体試験を製品の全gateway完成とは扱わない。実API/実LLMの新たな呼出しは0。

## 実行条件と5scope予約の同一transaction保存

R03/R05/R07/R08/C16/C28: 未実装module/methodのE0432/E0599をRed確認後、追加migration20で不変の実行snapshotを予約と同じwriter transactionへ保存した。nativeから取得したowner/参加turn、model/profile/connection/契約/承認/資格情報の版、料金/出力限度/prompt版/根拠と元検証時点を固定する。外部から価格/口座targetやsnapshot JSONを受け取らない。保存前に全設定・owner・停止/実行条件・時計確認状態・期間/口座revisionを再照合し、正当な変更はStaleBudgetSnapshotで全中断する。

既存予約をtransaction内helperへ抽出し、財務のCAS/不変条件障害・origin保存・guardを共有した。モデル契約読取も同じread transactionへまとめた。HTTP payloadは固定した用途別promptと選択済みmodel/output parameterから生成し、全serialized bodyのbyte長で未保証推定と1 MiB上限を評価する。実行archiveはmetadataだけで、本文/認証header/キー/キーhashを保存しない。

integration4とunit1で、新料金・新承認の直前変更による全H=0、同ID予約拒否、本人のprofileと凍結参加者による正しいActivity選択、非参加者の拒否、最後のarchive保存失敗で実行/予約/全口座revisionまで全rollback、保存済みsnapshotのUPDATE拒否、raw入力のarchive不在を確認した。旧Unknownはmodel/料金変更・期限切れ後も当時のコピーから料金3を復元し、4つの金銭制約は各3、請求台帳は合計12ではなく1実行3だけ、活動回数1として精算する。

通常workspace261 PASS / 8 ignored、doc test・全target Clippy（警告拒否）、format・文書90/境界/PR差分検査が成功。1〜19は変更せず、一時DBだけで20を適用した。HTTP前の最終再観測/dispatch許可、接続保留と明示復旧、実driver/共通gateway/資格情報UI、release WebViewはまだ未接続。Summaryの実圧縮/coverage検証はPhase 4であり、このmetadata対応を完成済みの圧縮と扱わない。実API/実キー/有料利用は0。

## モデル契約の追記保存と設定revision CAS

R03/R05/R08/C16: 未実装module E0432をRed確認後、追加migration19に契約versionとcommand receiptを分けて保存した。profile/connection/契約の3 revisionを停止中の同一transactionで照合し、契約の実数値・期限をnativeで検証する。金額表記を正規化してreceiptのinputと比較し、同ID再適用で新しい設定を巻き戻さない。契約loadも現在profile/connectionと最新契約を一つのread transactionで確認し、設定変更や期限切れでGateClosedとなる。

integration3とunit1で契約1→2後の旧fee copy保持、期限切れ後の旧receiptのmetadata再取得/再有効化なし、設定変更による利用不可、並行更新の一件だけ成功、実行中/未完了send intentの更新拒否、receipt失敗時のversion全rollbackを確認した。通常workspace256 PASS / 8 ignored、doc test・全target Clippy（警告拒否）、format・文書90/境界/PR差分検査が成功。source/金額/確認時点/revisionだけを保存し、キーやprompt本文は含めない。既存1〜18は変更せず、一時DB以外へは適用しない。

これはモデル設定のCASで、5scope予約と同一transactionで行う実行binding、過去実行用の不変profile/purpose/料金snapshot、共通gateway/設定UIはまだ未接続。新たな契約保存を実API試験の許可とは扱わない。

## モデル・料金の根拠と未保証推定のnative契約

R03/R05/R08/AC16/C16: 未実装module E0432をRed確認後、nativeのModelContractDtoと所有コピーのValidatedModelContractを追加した。Chat Completionsの明示adapter/出力上限parameter、能力・見積り・料金の各source/確認時点/期限を別々に検証する。Manual/DocVerifiedは設定の検証区分として保持し、モデル実測済みとは扱わない。Unknown価格・期限切れ・未来確認・billing classと価格種別の矛盾は利用不可。認証なし/LAN/金額欠落から無料を推定しない。

5 testsで確認済み無料と未知の区別、各根拠の独立期限、最大出力/文脈/1 MiB入力、固定回数料金の有限上界、元設定の編集から独立した旧料金、対応外adapter/parameter、未知fieldによる保証偽装、cache単価と課金項目/丸めの不整合を確認。金額は既存の十進文字列境界だけでnano USDへ変換し、新依存は追加しない。native全target Clippy（警告拒否）・formatも成功。

現在のUTF-8 byte推定は明示的に未保証。user checkbox/sourceの記述からtoken保証へ昇格せず、token厳格口座と従量Paid予約の根拠に使えない。NoChargeと、根拠付き「応答受信1回ごとの固定料金」を区別する。対応モデルの保証付きtoken推定adapterは未実装であり、純粋domainのtoken予約・実績計算の成功とは分ける。契約の永続化/設定revision CAS・実行binding・共通gateway/UIは次工程で、実API利用は0。

## 経路確認のdriver・IPC・最小UI

R03/R07/R08/AC16/C16: driverの未実装method E0599、adapterのmissing method/画面module、実command registryのCommandNotFoundを順にRed確認。ApplicationService/platform adapterから20個の明示IPCのうち確認・承認2個へ接続した。URL/IPをUI引数で受け取らず、適用済みの接続ID/版からnativeがOS解決と経路観測を行う。DNS待機中はactor lockを保持せず、復帰後のpower epochと停止条件を再確認する。確認時にも全経路を再観測し、電源イベントでprocess内の未承認reviewを破棄する。非Windowsは観測前にGateClosedとなるadapterを使い、対応済みと扱わない。

新規fake driver testはOS/HTTPなしで観測2回（表示・承認）と途中Suspend→Resume時の拒否を確認。実registryは不正ID/偽reviewとIP注入、外部origin拒否をGreen確認した。manifest/ACL/handler/構造検査のcommand集合を同時更新し、汎用HTTP/キー読取は追加しない。

UIは適用済み接続のURL/全IP/利用network/interface/認証を表示。HTTPのSOUL・記憶・会話の盗聴/改ざんと、専用制限キーの平文送信を別checkboxで確認する。TLS無効/public HTTPの例外は追加せず、interface番号は高度設定とした。期限切れ/競合/失敗時は確認し直し、自動再試行しない。Reactは本文をtextとして描画する。UI17 tests・本番build・format・文書/境界/PR全差分検査が成功。

本工程のTauri feature込み全体249 PASS / 8 ignored・doc test・全target Clippy（警告拒否）が成功。実release WebViewの描画/操作は未検証で、最小承認UIと実推論gateway・資格情報UI・pricing bindingの接続は別工程。OSのDNS/mDNS個別read-only検証と混同しない。実API・実キー・有料推論は0のまま。

## 接続経路の承認receiptと再検証

R03/R07/R08/AC16/C16: 未実装module E0432をRed確認後、追加migration18へ承認履歴とcommand receiptを分離保存した。nativeでmintする確認handleは2分・process内だけで、UIからIP集合/network snapshotを受け取らない。確認時に新たな全経路観測と一致、設定revision/最新承認revision、停止・未完了送信なしを同一transactionで確認する。送信時用getterも最新承認と現在設定・全IP/network/interfaceの一致を要求し、古い承認を指定して迂回できない。

integration4 tests・unit2 testsが成功。無認証HTTPの本文承認、Bearer HTTPの専用キーと本文の別承認、IP/network/interface変更、期限切れ・単調時計後退・process再作成、設定変更/承認競合を確認。古いcommand receiptの再取得はmetadataだけで過去の承認を復活させない。receipt保存失敗では履歴までrollbackし、実行中world/未解決send intentは承認を拒否する。native全target Clippyも成功。

追加18は一時DBで検証し、確定済み1〜17を変更しない。local network identityは秘密/本文を持たない内部記録だがexport/importの承認からは除外する必要がある。native観測・driver・最小UIへの接続は次工程で、現状でユーザー向け承認画面や実推論を有効化していない。

## driverの制御状態と送信permit

R07/R08/C16: 未実装dispatch_permitのE0599をRed確認し、driverのPause/Stop・時計確認・異常・電源・終了の既存失効箇所に単調な世代signalを接続した。再開は新しい世代を発行する。DriverPermitはsignalと毎pollの実power/closing状態を併せて検査し、制御処理との競合でも古い電源世代を有効としない。旧permitがPause→再開、Suspend→Resume→再開、終了で復活しないことを確認した。

別途CombinedPermit未実装E0433をRed確認後、独立した2許可の両方を要求する合成を追加。どちらの通知でもpending HTTPを起こして失効し、両側のwakerをRAII解除する。driver18 tests・permit6 testsとnative全target Clippy、format・文書/境界検査が成功。network watcherの製品所有と失効後のPaused保存、実gatewayはまだ未接続。mock以外の送信や実APIを有効化していない。

## HTTP中断時の通信根拠

R03/R07/R08/R11/C16: 本文timeoutで応答根拠を取得できない先行testのE0609をRed確認。TransportErrorに安全なcodeとNotDispatched/Unknown/ResponseHeaders(status)を分離し、本文のidle/total timeout、取消、permit失効、redirect/上限超過でも取得済みstatusを保持する。send future開始直前からUnknownとし、connect/TLS拒否というcodeだけで未課金と推定しない。キー照合失敗/入力echo/失効済みpermit等の送信前だけNotDispatchedとする。raw error/body/認証headerは含めない。

通常workspace238 PASS / 8 ignored、doc test・全target Clippy、format・文書/境界/全PR差分検査が成功。loopbackのnative unit5とHTTP integration6、明示TLS test1（4ケース）も成功。送信前の失効と応答受信中の失効を異なる根拠で返し、通常のusage/結果の分離も保持する。durableな送信意図の後でこの戻り値をどの口座へ適用するかは共通gatewayの工程であり、NotDispatchedを受けた自動再送やUnknown解放を追加していない。通信根拠のDB保存、profile/料金binding、driver/UIは未接続。

## network変更通知と失効する送信permit

R03/R07/R08/C16: 3先行testsの全失敗をRed確認後、単一world actor用の送信permitを追加し、HTTPの各future pollの直前に検査する経路を必須にした。登録後のinvalidate/closeで旧tokenを使えず、待機futureは通知wakerで起こして中断する。epoch飽和も許可を復活させない。完了/取消後のwaker保持と、close→activateで古いtokenが復活する失敗をそれぞれRed確認し、RAII解除とactivate時の新世代で修正した。

Windowsのinterface/route/unicast addressの3通知を登録し、callbackはOS rowを読取/解放せずepoch失効だけを実行する。初期通知を実変更と扱わない設定とし、全登録成功後だけ有効化する。解除はcallback外かつ依存lockを保持しない場所で実行し、取消失敗ならOS参照中contextを解放せずdisabledのままprocess終了まで保全する。API根拠は[NotifyIpInterfaceChange](https://learn.microsoft.com/en-us/windows/win32/api/netioapi/nf-netioapi-notifyipinterfacechange)・[CancelMibChangeNotify2](https://learn.microsoft.com/en-us/windows/win32/api/netioapi/nf-netioapi-cancelmibchangenotify2)と採用版生成定義（2026-11-29）。

追加7 tests（permit5/callback1/HTTP fence1）を含む通常workspace237 PASS / 8 ignored、doc test・全target Clippy、format・文書/境界/PR差分検査が成功。loopbackで失効済みの未接続と、受信待ち中の即中断を確認した。別途`windows_network_notifications_register_and_cancel`が1 PASS: 実Windows APIの登録3/解除と旧permit失効を確認。adapter状態は変更しない。permit必須化後のTLS明示testも1 PASS（4ケース）。通常testへOS/外部tool検証を混ぜない。

driverのpower/controlとnetwork permitの合成・失効後Pausedへの反映・HTTP通信根拠の永続化/会計への接続・承認UIは引き続き残る。この部品だけでG2/G3完成とは扱わない。先行head `3ceb5430cc27aec70ceb702ac6d9854b944ff15d`の[製品CI](https://github.com/mikoto2000/Mederium/actions/runs/46170000407)・[文書/Windows検証CI](https://github.com/mikoto2000/Mederium/actions/runs/46170000355)は全成功。

## OSのDNS/mDNSとnetwork/interface観測

R03/R07/R08/C16: 4先行testsの全失敗をRed確認後、差替え可能なAddressResolver/NetworkSourceと有限deadlineでnative routeを採る共通経路を追加。literal IPはresolverへ渡さず、hostnameはOS resolverの全候補を取得する。33番目の候補を保持して上限超過を拒否し、安全な一部だけに絞らない。解決前・route観測時・後のnetwork epochを比較し、変化/別interface/既知prefixのdirected broadcastを拒否する。/31-/32をbroadcastと誤認しない。複数interfaceのNoneを受け入れる失敗もRed確認し、一つの観測interfaceを必須とした。

Windows adapterはNLMのconnected network/adapter GUIDとIP Helperのbest route・source prefix・next hopからidentityを組み立てる。COM objectはblocking thread内で破棄し、設定/サービス状態/routeを書き換えない。固定サイズのnative sockaddrはfamilyを検査して読み、network byte order/IPv6 scopeを保持する。NLMを取得できない場合は非loopbackを許さず、loopbackはOSのreserved routeだけを使う。全候補/全profileの上限に合わせnetwork identityの文字列上限を32 KiBとし、制御文字は引き続き拒否する。

通常の対象testは5 PASS / 2 ignored、native全target Clippy・format・文書/境界/差分検査成功。別途read-only検証の`windows_read_only`フィルタで2 PASS: literal/localhostの実loopback解決とroute、依頼済みLAN名のOS mDNS解決/単一interface/NLM identityを確認した。LAN URLは一時envで渡しpublic fixtureへ保存せず、IP/name等をログ出力しない。HTTP/実LLM/認証データ/本文は送信せず、旧LLM campaignを再開していない。

API根拠は[Microsoft NLM解説](https://learn.microsoft.com/en-us/windows/win32/nla/about-the-network-list-manager-api)・[型付きNLM API](https://microsoft.github.io/windows-docs-rs/doc/windows/Win32/Networking/NetworkListManager/struct.INetworkListManager.html)と取得済みwindows0.62.2の生成定義（2026-11-29確認）。この観測だけでG3合格にはせず、送信直前の再観測/permit、network変更通知、承認の永続化/UI・共通gatewayを残す。他OSを検証済みと扱わない。

## loopback TLSの検証と接続deadline

R03/R07/R08/C16: 一時CA/leaf証明書と127.0.0.1のPython TLS fixtureを準備し、メモリ内のテストCAをまだ加えないpositive caseがConnectで失敗することをRed確認した。製品のclient builderを共通関数へrefactorし、cfg(test, windows)のprivate moduleだけで同builderへテストCAを追加した。製品のroot追加設定/IPC・TLS検証無効化は導入しない。通常builderはTLS 1.2以上・SNIあり・TLS session key logなしを明示する。HTTP3はfeatureを要求せず、early dataの経路も使わない。

`cargo test -p mederium-desktop --lib windows_loopback_tls_verification --locked --quiet -- --ignored --test-threads=1`が1 PASS（4ケース）: 信頼したテストCA+一致hostnameは200、通常builderの未信頼CAと、CAを信頼しても不一致hostnameはHTTP本文未送信で拒否。TLS handshakeだけを停滞させるcaseは50ms connect limitでConnectとなり、5秒の全体期限より先に中断した。DNS pinを使ったまま元hostnameの検証を維持する。一時証明書/鍵/CSR等を削除し、OS信頼ストアは変更しない。

観測済みGit OpenSSL/Pythonが必要な明示testとして通常実行から除外し、helperはtests/supportとcfg(test)内だけに置く。製品binaryへprocess起動/テストroot/report bridgeを含めない。native lib59 PASS / 5 ignored、HTTP6 tests・native全target Clippy・format・文書/境界/差分検査が成功。直前の通常workspace225件はTLS refactor前の結果として区別する。実providerのHTTPS/OS全root集合・他OS互換を一般化せず、OS network/interface/mDNS/最終permitと承認UI/共通gatewayの残件を継続する。

## private credential leaseとechoの独立会計

R03/R07/C16: private leaseの先行3 testsで2失敗をRed確認し、OS readerをnative crate内に限定して接続した。接続先config/credential revision・Stored状態・auth・正規化URLをOS読取前後で照合し、leaseは承認経路全体/consent revisionへ結び付ける。secret型にSerialize/Debug/Cloneを付けず、HTTPにはSensitiveなAuthorization headerだけを作る。公開IPC getterは追加しない。非simulationの接続テストを含むNotSent/SendIntentRecorded中のキー変更も拒否する。

送信JSON中の既知キーは接続前に拒否。応答のliteral/JSON escape/判断JSONを含む多段decodeを検出し、本文を消去して公開しない。通常のJSON検証に加え、JSONを含むstringは有限4段まで検査する。二段目のreasonでキーが現れる失敗をRed確認し修正した。echo拒否でも検証済みusageとHTTP statusは別に保持し、transport responseのinto_contractでCredentialEcho/HttpStatusと安全な数量だけを渡す。raw body/error/headerを会計/ドメイン/UIへ保存・返却しない。入力echoはInputCredentialEchoとし、HTTPを実行しない。

追加9 tests（private lease4・metadata読取/接続テスト排他2・HTTP wire/入力拒否/status独立3）を含め、通常workspace225 PASS / 4 ignored、doc test・全target Clippy・format・文書/境界/PR差分検査が成功。loopback wireは架空キーのliteral/Unicode escape/内側の判断JSONを使い、本文拒否後も総token2を保持した。

Windowsの明示dummy検証は`cargo test -p mederium-desktop --lib windows_dummy --locked --quiet -- --ignored --test-threads=1`で2 PASS。新規ランダムUUIDの自分のentryだけを使い、Local保存属性と保存/読取/置換/削除・metadataからの非露出を確認し、終了時削除した。既存利用者entryの列挙/読取・実APIキー・実LLM・LAN送信は行わない。OS dummyを通常testへ含めない。

これはnative経路の検証。製品のset/delete IPC/driver/UI、release実WebView、OS network/approval再検証、profile/price/用途/実行bindingは未接続。HTTP開始後のtimeout/cancel等でも取得済み通信根拠を共通gatewayへ渡す統合を残し、G1/G3とPlayable Alphaの完成を主張しない。先行head `bf64c806ce34d39b7dc4def641d87f79c2558b5d`の[製品CI](https://github.com/mikoto2000/Mederium/actions/runs/46164202259)・[文書/Windows検証CI](https://github.com/mikoto2000/Mederium/actions/runs/46164202200)は全成功。

## 資格情報操作の秘密を持たないreceipt

R03/R07/C16: 5先行testsの全失敗をRed確認後、追加migration17にcredential state/operationのmetadataだけを保存する経路を追加。secret本体/そのhash/長さは保存しない。Stopped/Paused・intentfalse・未完了turn0と接続先/資格情報revisionを確認し、新しいOS slot世代を割り当て、Indeterminate/Preparedを先にcommitする。OS保存とDB更新の途中で落ちても利用を許可しない。準備/失敗中の同IDでOS操作を自動再実行せず、明示的な新ID/新世代で復旧する。適用済み同IDに別secretが届いても比較/hash化/書き直しをせず、入力は公開wrapperのZeroizingで破棄する。

全OS効果とmetadata commitをprocess内で直列化し、接続先configの版が変わればRequiresRebindを返す。削除済みOS entryはidempotentな成功とする。新しいキーのOS保存または有効化DB commitが失敗した時に旧entryを消す不具合をRed確認し、旧entryの削除を新しいbindingのcommit後へ移動した。旧キーへ自動fallbackしない。旧entry削除の意図をCleanupPendingとして先に永続化し、失敗/中断なら新しい保存の成功と旧削除未完了を区別する。明示削除は当該connectionに記録したslotだけを処理し、旧receiptの再送で後のキーを消さない。

追加10 testsはvolatile Fake OS storeの架空値だけを使う。同ID/別secret、OS失敗と新ID復旧、OS成功後のDB失敗、置換失敗時の旧entry保全、古い削除receipt、同時操作、URL変更、invalid input、削除未完了を確認。native lib50 PASS / 3 ignored、schema6→17 upgrade/reopen、native全target Clippy、format・文書/境界/PR全差分検査を確認する。実OS storeへの新規書込/読取はこの変更では行わず、private reader/lease・実WebView/IPC・UIへはまだ未接続。G1は引き続き閉じる。workspace全体の最新回帰は先行transport headの206件で、本変更を含む全体回帰と混同しない。

先行head `40fe61a4c86f228995ef0e70a3c55f19144e817d`の[製品CI](https://github.com/mikoto2000/Mederium/actions/runs/46162769505)・[文書/Windows検証CI](https://github.com/mikoto2000/Mederium/actions/runs/46162769589)は全成功。fixture空行を直したhead `8a2564ed37c950c773b22165291c0d5a6a1701ae`も[製品](https://github.com/mikoto2000/Mederium/actions/runs/46161981750)/[文書](https://github.com/mikoto2000/Mederium/actions/runs/46161981762)とも成功し、先の空白失敗は解消した。

## 一回限りの固定経路HTTPと有限上限

R03/R07/R08/C16: transportの4先行testsがGateClosedで全失敗することをRed確認。承認済み経路からChat Completionsのpathだけを作るnative transportを追加。resolve_to_addrsで検証済み集合へ固定し、受信peerを確認する。no_proxy・redirect拒否・retry never・HTTP1・idle接続再利用なしを明示し、transportは一回で消費する。BearerはまだGateClosed。汎用HTTP IPC/送信先を選ぶagent機能は追加しない。

request 1 MiB/response最大2 MiBを強制し、Content-Lengthだけでなくchunkedの実読取量も検査する。connect limit、headersを含む全体deadline、headers受領後だけのbody idle、送信前/中のcancelを分ける。採用版の既定read/total timeoutはNoneであることをsourceで確認し、短いread_timeoutをheaders待ちへ適用しない。timeout/切断等のsafe codeは無課金の証拠ではなく、送信意図後の未確定holdを解放しない。

最初のloopback接続はsandboxの10013 PermissionDeniedで失敗し、dummy限定の診断でsocket拒否と特定した。検証権限を得た127.0.0.1の架空JSONだけで6 testsをGreen確認: 存在しないhostnameのIP固定、headers待ちがbody idleより長くても成功、redirect/503の送信回数1、idle停止と継続受信の全体期限、事前/受信中cancel、両方向の上限とchunked、別processのproxy環境変数無視。実LLM/LAN/実資格情報は0。診断用raw error出力は削除し、製品はsanitizeしたenumだけを返す。

現時点はauth-none transportの単体経路。OS network/mDNS/interface再観測、証明書拒否/hostname/TLS handshake timerの実接続試験、private credential lease/echo除去、承認の永続化/UI、profile/料金の実行binding、共通会計gateway/driverは未接続。TLS有効化のWindows buildは成功したが、これだけでTLS試験合格やG3/Playable Alpha完成とは扱わない。

通信依存追加後の通常構成workspace206 PASS / 3 ignored、doc test・全target Clippy・format・文書90/境界/PR全差分検査が成功。最新GUI全体回帰は先行会計headの196件で、通信追加後のGUI検証とは区別する。追加依存のlicenseとOSV46件の確認は[依存方針](../../development/DEPENDENCY_POLICY.md)に記録する。

## 接続承認と解決済み経路の照合

head `449812175615571b832f906297fcb27286d7d9ac`の[製品CI](https://github.com/mikoto2000/Mederium/actions/runs/46160770111)は成功、[文書/Windows検証CI](https://github.com/mikoto2000/Mederium/actions/runs/46160770150)はWindows probe成功・docs空白検査失敗。新規共通fixture末尾の余分な空行が原因で、ローカルの未コミット差分検査だけでは見落としていた。末尾を修正し、以降はCIと同じ`git show --format= --check HEAD`とPR全差分の検査も行う。後続headのCIを改めて確認する。

R03/R07/R08/C16: 6つの先行testで4失敗をRed確認し、副作用を持たないnative経路policyを追加。全解決候補を同じclassへ制限し、IPv4-mapped IPv6を正規化、localhost/.localの期待class・literal IP・portも照合する。特殊宛先/metadata/IPv4 link-local/CGNAT/translation/tunnel等は保守的に拒否する。IPv6 link-localは非0のscopeと観測interfaceの一致を要求する。公衆HTTPは例外承認でも拒否し、ローカルHTTPは本文、Bearerは専用キーと本文の別承認を必要とする。

URL全体・解決IP集合・native network context/interface・認証方式・承認revisionのいずれが変わっても再照合はGateClosed。同じ集合の順序/重複と標準port表記だけは正規化する。6 testsで30種以上のIPv4/IPv6分類、混在/未解決、誤interface、URL path/DNS集合/network/auth/revision変更、HTTP承認を確認する。外部通信/実DNS問合せ/実LLMは実行しない。

2026-11-29に[IANA IPv4](https://www.iana.org/assignments/iana-ipv4-special-registry/)/[IANA IPv6](https://www.iana.org/assignments/iana-ipv6-special-registry/)と[AWS metadata IPv6一次資料](https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/instancedata-data-retrieval.html)を確認。特殊用途の一部には到達可能な例外もあるが、今回はその範囲を一律に開放しない。これはpolicyの単体確認であり、OS resolver/mDNS/interface/network観測、subnetのdirected broadcast検査、実peer照合・DNS pin・TLS・timer/proxy/redirect/retry禁止・承認UI/永続化はまだ未接続。G3合格を意味しない。

## 実行単位の料金記録と口座別精算

R05/R07/C03〜05/C28/C32: 3つの先行testのGateClosed失敗をRed確認し、追加migration16へ許可リスト化したusage証拠と実行単位の金銭差分を保存する経路を追加。既存精算を同じtransaction内で呼べる形へrefactorし、本文の合否と別に既知の金銭/token/回数だけを5scopeへ適用する。不明口座のholdはUnknownとして保持し、4つの金銭制約の記録をprovider請求の合計にしない。同execution/revisionの同内容は再適用せず、異なる内容・古いrevision・未送信を拒否する。後続の確認/訂正revisionは同じ実行の証拠更新であり、推論の再送ではない。

新規6 testsで不正本文の既知料金、usage欠落時の回数のみ精算、後続usageでの解決/差分訂正、一回だけの金銭記録、最終口座の保存失敗による証拠/金銭/全口座のrollbackと再起動、未対応課金項目の保留、cache/reasoningを足し直さないtoken口座を確認する。後続の不完全な証拠で確認済みRespondedをInterruptedへ戻す不具合をRed確認し、既知通信状態を後退させない修正を行った。

この経路はnative内部APIで、公開IPC/実gatewayへは未接続。渡す料金は予約時に固定したtariffである必要があり、profile/priceの根拠・期限・実行bindingの保存/照合と用途別本文schemaの最終検証は後続。未接続の状態で有料送信やG1/G3達成を主張しない。raw本文・header・provider error・資格情報/そのfingerprintを新schemaへ保存しない。

GUI構成のworkspace196 PASS / 3 ignored、doc test・全target Clippy・format・文書90/境界/diff検査が成功。実schema6から16への移行/reopenでも旧Unknownとmigration1〜6のbytesを保持する。適用済み1〜15は変更せず、実アプリDBはまだ11のまま。未対応audioがusage内訳なしで返った場合にも金銭保留となることを新規parser testでRed/Green確認し、解析は計7 tests。GUI試験のtauri/test featureは検証時だけ指定し、通常製品buildへ追加しない。

## 応答本文とusageの独立した検証

R03/R05〜09/C03〜05/C32: nativeのChat Completions解析に6 testsを先置きし、5失敗をRed確認。choicesとusageを別のtyped境界で検証し、途中切れ・ツール要求・拒否・空本文・複数候補・重複key・不正usageを拒否する。結果が不正でも、検証済みの入力/総出力/cache/reasoningは保持し、cache/reasoningを二重加算しない。usage欠落/不正を0へ変換しない。非公開reasoning本文を返さず、raw provider errorを返す経路も作らない。6 testsがGreen。

[OpenAI Chat Completions一次資料](https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create)のcounter/detail/finish reasonを参照（2026-11-29）。[OpenRouterのcache説明](https://openrouter.ai/blog/tutorials/prompt-caching-sticky-routing/)はcache書込に追加料金があり得ることを明示しているため、未対応の課金項目を既存の割引型へ流用しない。既知tokenは保持するが、未知usage項目/paid cache write/audio/direct cost等があれば現料金型による金銭確定を禁止するflagを返す。名称上の互換だけで全provider対応と扱わない。

既存serde_json 1.0.154のraw_value featureのみ追加し、数値の元表現と重複keyをtyped検証まで保持する。新package/lock版変更なし。native transport・秘密echo除去・口座別の永続化への接続は後続で、製品の実送信gateは閉じたまま。先行head `43e160cf70463bad8996c91a7416711c1f598752`の[製品CI](https://github.com/mikoto2000/Mederium/actions/runs/46158116938)と[文書/Windows検証CI](https://github.com/mikoto2000/Mederium/actions/runs/46158116948)は全成功。後続変更のCI証拠とは区別する。

通常構成のworkspace187 PASS / 3 ignored、doc test・全target Clippy・format・文書90/依存境界/diff検査が成功。GUI構成の最新回帰は先行headの177件であり、本変更を含むGUI回帰とは区別する。

## 料金とusageの純粋契約

R05/C03〜05/C32: 未実装料金/usage型のE0432をRed確認後、入力/出力とcache/reasoningの内訳を分ける不変型を追加。cacheは入力の一部、reasoningは総出力の一部として検証し、再加算しない。料金不明/無課金確認済み/固定回数/トークン課金を区別し、トークン料金は保証上界がない見積りを拒否する。cache割引を予約へ先取りせず、実績の内訳・価格が足りない場合は金銭Unknownを返す。

USD nanoの整数とi128中間値で、明示したbucketごとの切上げ契約を計算する。分割したcache/非cache両方の端数により実績が見積りを1 nano超える失敗も組合せtestでRed確認し、必要な端数余裕を予約へ含めた。6 testsで各cache分割/出力範囲に対する上界、単価負値/曖昧な0/overflow、固定料金の送信確証、無料と価格欠落の区別がGreen。これは計算契約であり、providerごとの丸め・価格根拠/期限・usage形状と永続化への接続は未完了。実APIを利用していない。

domain/engine全65 tests、doc test・全target Clippy・format成功。cache単価が未判明でも、許された割引範囲の各実績が予約上界以下となることを同じ組合せtestで確認した。新しい外部依存は追加していない。

## 共通timezoneの公開操作とフォーム

adapter method欠落・共通変更フォーム欠落・実Tauri registryでの未登録command拒否をRed確認後、ApplicationServiceと専用のsave_budget_timezone IPCへ接続した。handler/manifest/local ACL/静的検査を同時に追加し、設定可能かどうかはnativeの停止条件を返す。画面でIANA境界を再計算せず、共通設定と口座別の切替予定UTCを表示する。初期全体設定と個別活動の入力から、共通設定を上書きする別導線を作らない。

GUI構成のworkspace177 PASS / 3 ignored、doc test・全target Clippy、UI14 tests/build/format、Rust format・文書90/境界/diff検査が成功。実registryで外部origin拒否、local保存、同IDの冪等性・共通revision一回・intentfalse維持を確認した。これによりQ06の設定主体の不一致を解決した。実WebViewで共通設定/時計確認の条件付き表示を操作する試験は残し、実LLM/実キーのgateを開かない。実アプリDBは11のままである。

## APPLICATION共通timezoneの保存と次境界適用

R05/R11/AC19/C21/C25: timezone DTO/Change/getterのE0432/E0599をRed確認後、追加migration15で共通設定・各口座の次境界への移行予定・各期間のIANA snapshotを保存する。通常の予算DTOは共通設定の投影とし、旧管理payloadに含まれるzoneで設定画面を巻き戻さない。古いtimezoneを表示するdriver testもRed確認して修正した。活動フォームの独立入力を取り除き、全体設定前の活動口座作成を画面では無効にした。

native integration5 testsでUTC→NYの日/月の移行と5時間後の二重補充なし、停止意図必須/凍結計画Stale、Unknownと遅延精算の保全、予定上書きで追加付与なし、個別zoneの拒否、予定中/切替後の容量変更と設定revisionの非後退、手動口座の付与・期間保持を確認した。unit testで期間のIANA snapshot保存失敗によるactive zone・予定・全資金/期間/高水位のrollbackと、再実行後の旧UTC/新NY両履歴を確認した。

workspace175 PASS / 3 ignored、doc test・通常feature全target Clippy成功。nativeの設定可能条件を画面へ渡す読取field追加後もlib40 PASS / 3 ignored・関連integration5・lib Clippy成功。活動フォームの独立zone入力2個→共通1個をSSRでRed確認後、UI12 tests/buildが成功した。共通zone変更の公開IPC・フォーム・切替予定の表示は続行中で、Q06実装整合の最終解決とGUI全体回帰はその接続後に判定する。実アプリDBは11のまま、migration15を適用していない。

## timezone移行期の変換と選択

未実装のnative変換/domain期間選択をE0432でRed確認。旧期の最終暦日/月の次を新zoneへ変換し、その暦期間を下限としてUTC移行期を選ぶ。UTC→NYの月初では5時間後に同じ12月枠を再付与せず、旧境界から新zoneの12月終了までを一回の移行期にする。飛越の無承認適用と旧境界前の適用を拒否する。IANA変換はnative、UTC期間の採用規則はdomainに分けた。native calendar5 tests、domain/engine全tests・Clippy、native lib Clippyが成功。設定保存/次境界適用と共通timezone UIの統合は続行する。

## 新口座作成の明示停止条件

予算待ちのrun intentを残したまま新口座を作れる失敗をRed確認。新口座・単位切替に共用する停止条件をStopped/Pausedかつintentfalse・未完了turn0に限定した。BudgetWaitingのまま初回付与を受けて自動再考へ進む経路を作らない。容量変更/補充の通常の安全境界は維持する。関連native11 tests・native lib Clippyが成功。timezone変更でも同じ停止条件を使う。

## 時計確認の有限付与preview・公開操作

native previewの未実装E0599、adapter method欠落、時計画面表示欠落、実Tauri registryの未登録command拒否をRed確認。nativeで口座ごとの有限付与/持越保留/対象期間を読み取り計算し、UIでは数字を計算せず十進文字列で表示する。時計のsnapshot revisionと観測UTCだけを渡す専用IPCを追加し、実際の適用時刻はnative Clock portから取得する。全画面に確認待ちを表示し、承認後も自動再開しない。

最初のGUI全体165 PASS / 3 ignored・Clippy・UI11 tests/build/formatの後、画面表示後に基本容量を変更すると古い承認で新しい付与量を適用できる失敗をRed確認した。追加migration14で口座/設定revision・付与量・期間のcanonical proposalを時計revisionへ結び付け、適用transaction内で再計算して照合する。変更時はclock/対応guard revisionも更新し、古い承認をConflictとして再確認へ戻す。秘密やそのhashをproposalへ含めない。

関連lib38 PASS / 3 ignored・calendar integration8 testsがGreen。表示後の期間境界越えも追加し、最新GUI構成の全体回帰/Clippyを実行中。実registryは注入時計で確認なし拒否→異常停止→external origin拒否→正当な承認→同ID冪等/Paused維持を検証する。実アプリのOS時計は変えず、DB11のまま保持する。APPLICATION timezoneへの統一は[Q06実装整合](../../product/OPEN_ISSUES.md)に残し、実LLM/資格情報のgateも未解放。

最終のGUI構成全体167 PASS / 3 ignored、doc test・全target Clippy、UI11 tests/build/format、文書90/境界/format/diff検査が成功。さらに旧承認IDの再送が新しい明示再開をPausedへ戻す失敗をRed確認し、Applied/Replayedを分けて停止操作まで再適用しないよう修正。そのdriver testをGreen確認後、同じGUI全体167 testsとClippyを再実行して成功した。実WebViewでの時計確認待ち表示/操作は未検証として残す。時計の純粋判定・保存・承認・公開操作の試験成功をG1/G3やPlayable Alphaの完成と混同しない。

## 時計をworld driverへ接続

時計view/承認methodの未実装E0609/E0599をRed確認後、actor所有のcalendar sessionをdriverへ接続した。起動/Paused/turn中にも注入時計を観測し、確認待ちならguardと合わせてrun intent・送信permitを落とす。隣接期間は正当なrevision変更として扱い、設定管理の次ターン適用と混同しない。承認操作も同じactorへ直列化し、native時計だけを使う。

新規driver testで固定モックの再開後にUTCだけ2日進めるとPaused/intentfalse・次request0になり、確認後も明示再開までrequest0・現在期への一回更新となることを確認した。試験準備で復旧後PausedへStartを指定してConflictになった実行は不合格とし、既存の再開契約に合わせResumeへ修正して再確認した。desktop lib38 PASS / 3 ignored、native lib Clippy成功。時計の公開操作/有限付与preview・画面表示は次工程。

## 時計確認と飛越期間の承認

未実装の承認済みrollover関数E0432、native承認/statusメソッドE0599をRed確認後、明示確認された飛越だけ現在期間へ一回移る処理を追加した。既存の隣接更新は飛越を許さないまま分ける。追加migration13のreceiptにcommand ID・承認した時計snapshot・期待revision・適用時刻/revisionだけを保存し、秘密を持たない。actorが渡す現在時計と承認snapshotが60秒超ずれた場合や古いrevisionを拒否し、UTC高水位の後退を認めない。

targeted native5 testsで同じ承認IDの冪等性/異なるpayloadの拒否、飛越後も一回の付与、別guardの保持、古い/未確認の時刻で解除できないことを確認した。旧Unknownをoriginへ残しDへ反映する追加integrationと、receipt保存失敗で期間・guard・sessionの全rollbackを行う注入試験も成功。workspace161 PASS / 3 ignored、doc test・通常feature全target Clippy・format・文書/境界検査が成功。承認後もrun intentを復元しない。公開IPC/UI/driverの直列化とTimezone変更はまだ未接続で、実アプリDB11へ13は適用していない。

## 時計と隣接期間更新の永続化

未実装nativeメソッドE0599をRed確認後、追加migration12へUTC高水位・確認理由・revisionを保存する。actor所有の時計sessionをCASで検査し、古いsessionによる巻戻しを拒否する。隣接期間だけ既存の債務/保留処理を再利用して一transactionで更新し、飛越期は付与しない。異常時はguardとPaused/intentfalseを同じtransactionへ保存し、restart後も時刻を戻すだけでは解除しない。

native integration3 testsで隣接日更新/冪等/再読込、未説明の前進/guard/復旧後の確認保持、古いsession/飛越の埋合せ付与禁止がGreen。最終口座の期間保存失敗で全口座・高水位・メモリsessionをrollbackする障害注入と、未設定mockへ実用時計を押し付けない試験も追加した。workspace156 PASS / 3 ignored、doc test・通常feature全target Clippy・format・文書/境界検査が成功。時計承認receipt・飛越後一回だけの更新・timezone次境界変更・driver/UIへの接続は未完了であり、製品での自動補充をまだ解放しない。実アプリDBは11のまま、12は一時DBでのみ検証する。

## 会計時計の純粋判定

R05/AC19/C21: 未実装時計型のE0432をRed確認後、UTC高水位・単調時計・確認状態を分ける純粋なBudgetClockを追加した。巻戻り、単調時計の後退、累積60秒超の差、再起動後60秒超の未観測期間は明示確認を要求する。確認状態は時刻を戻すだけで解除せず、高水位より古い時点の承認を拒否する。隣接期間だけをAdvanceとし、飛越/旧期間/不整合をReviewと判定する。

小さい時刻変更の繰返しがTrustedになる失敗も別testでRed確認し、比較基準を直前tickから固定anchorへ変更した。4 testsがGreen、domain/engine全57 tests・全target Clippy・format成功。これは純粋判定であり、nativeのguard/高水位/承認receipt/日月更新・Timezone変更への統合はこれから実装する。OS時計の変更や実API利用は行っていない。

予算UI統合head `bfb7f65dec4380597df9d5b16ec319f62f75185e`の[製品CI](https://github.com/mikoto2000/Mederium/actions/runs/46151348098)・[文書/Windows probes CI](https://github.com/mikoto2000/Mederium/actions/runs/46151348086)はともに全成功。後続local変更のCI合格やP3完了とは区別する。

## 予算overview・公開IPC・最小フォーム（検証中）

R05/R11/AC05/AC25: 未実装overviewのE0599をRed確認後、一つの読取transactionで適用済み設定と各口座のB/G/C/H/D・Unknown内訳・吸収/返金/未吸収・負残量を返すnative DTOを追加。モック枠を混ぜず、旧inactive口座も残す。2 integration testsで最大整数境界のJSON文字列、単位変更後の旧口座表示、旧UnknownのD/遅延実績と横断債務/現期間の負残量を確認した。

adapterメソッド欠落、予算component欠落、実Tauri registryで未登録commandの拒否をそれぞれRed確認。ApplicationService/platform adapterを通じ、全体・活動設定・活動補充だけの3 IPCを登録/manifest/ACL/境界検査へ同時追加した。任意口座作成・期間更新・秘密取得のbridgeは追加しない。adapterは十進文字列と両target revisionを渡し、fresh command IDのみで自動再試行しない。フォームはnativeの残量/元気を表示し、Reactで会計計算を行わない。

UI9 tests/build/format、native overview2 tests、通常feature全target Clippy、実command registry（mock runtime）1 testが成功。その後GUI構成を含むworkspace149 PASS / 3 ignored、doc test・GUI構成全target Clippy・Rust format・文書90/境界検査・diff検査も成功。起動中の実WebView表示/操作と最新CIはこれから確認する。G1の本番release WebView検証・G3送信・時計異常/自動補充は未完了であり、Playable Alpha完成とは区別する。

Windows x64の開発buildを実起動し、WebViewの予算タブ・全体高度設定・3人の活動フォームを目視確認。チェックボックスが中央へ離れる表示を修正し、再build/再起動でラベル左側の配置を確認した。UI9 testsとbuildも再成功。実アプリDBはschema6から凍結済み11へ移行し、既存ターン5・履歴・Alice95/Luna92・hold0・Pausedを保持、推論を自動開始しない。フォームの保存は行わず、読取専用SQLite確認で実用口座数0を確認した。設定保存/冪等性は一時DBの実IPC registry試験と分けて記録する。ウィンドウは通常の終了操作で閉じる。実LLM/実キーの利用0。

実効上限の未実装field E0609をRed確認後、native overviewからdomainのGlobalLimitsへ委譲し、app/worldの小さい方を十進文字列で表示する。リンク解除後のapp20/world4では4を返し、同額リンクを二倍へ合算しない。関連native5 tests・UI9 tests/build/format・native lib Clippy・文書/diff検査成功。OS timezone設定を変更せず、実ウィンドウは終了済みである。

## 活動口座の設定と補充

R05/C25: ActivityBudgetDto/BudgetGrantDtoと管理Changeの未実装をE0432/E0599でRed確認後、追加migration11で本人活動口座の設定を管理queueへ接続。容量変更はBだけ、補充は正量をGへ一度だけ加え、C/H/Dを消さない。単位または補充方式を変える場合は停止中の新accountを要求し、旧accountの定義をinactiveにして数量・実績・Unknown予約を残す。旧残量を新口座へ移さず、旧口座へ新規推論を予約しない。

新規integration3 testsで容量変更後の実績保持/補充receipt冪等、実行中の切替拒否/停止後の新口座と旧Unknown保全、偽単位・全体口座への本人補充拒否がGreen。追加の障害注入testでは最終設定保存の失敗により旧口座のinactive化・新口座の初回付与・管理revisionを全rollbackすることを確認した。全体144 PASS / 3 ignored、doc test・通常feature全target Clippy・format・文書90/境界検査が成功。公開IPC/UI・自動補充・clock/TZ変更・実LLMとの接続は引き続き未完了。

再起動時の受付済み新口座設定がGateClosedになる失敗を追加testでRed確認。Driver初期化でも注入ClockのUTCを管理境界へ渡すよう修正し、日次口座の初期期間/一回付与・自動再開なしをGreen確認した。desktop lib34 PASS / 3 ignored。OS時計の直接参照やepoch0へのfallbackは追加していない。

base: `253739c5177e4e03a9fc8340e89566688600c70d`。最初にREADME・資料索引・DESIGN_TASK・AGENTSを再確認し、後続のALPHA_TASKによる実装許可と過去の設計限定記録を区別した。実LLM/実キー/有料APIは使わず、G1/G3の未達経路は閉じる。

## Phase 2の終了確認

[PR #6](https://github.com/mikoto2000/Mederium/pull/6)をhead `356e5e7e95ddd4b6e3f33cd250110fafa3cb9516`の全check成功・未解決指摘なしで通常merge `253739c`。mainの[製品CI](https://github.com/mikoto2000/Mederium/actions/runs/46137259824)・[文書CI](https://github.com/mikoto2000/Mederium/actions/runs/46137259849)も成功。local mainでRust64 PASS/3 ignored、UI7 tests/build/format、Rust format、文書87/境界検査PASS。PR headのGUI-feature66 PASS/3 ignored、Clippy/native build、実S3 4caseと連続mock実UIの範囲は[Phase 2記録](../phase-2/RUN_RESULTS.md)を参照。

専用worktreeの絶対path・branch・clean・merge済みを確認し、通常のgit worktree remove/branch -dで削除。Git登録とdirectory消失を照合した。remote branchは保持。privateな旧LAN補完journalとbuild cacheはrootのignored作業領域へ保持し、アプリ設定/turn5の履歴/モック残95・92を保全。アプリは通常終了済み。適用済みmigration1〜6は両treeで同一bytes/LFと確認し、以後も編集しない。

## 現在の判定

テストリストを作成し、まず純粋な残量/元気・補充・期間更新をTDDで実装する。新しい実LLM試験の許可はまだ取得していない。Playable Alpha/Memory Alphaの完成、G1/G3全達成、Paid providerの実互換性を主張しない。

## 残量計算の最初のTDD

`budget::Balance`未実装のimportエラーE0432をRedとして確認後、固定容量BとG/C/H/D・債務吸収/返金を分けた不変値を追加した。補充、容量変更、期間更新、負残量、整数上限の5 testsがGreen。従来の元気関数も同じ計算に委譲し、domain/engine全24 tests・Clippy（警告拒否）・format・境界検査・文書89 filesがPASS。依存追加なし。cacheのhard-link不可警告はcopy fallbackであり、製品の警告/失敗ではない。

セキュリティ自己レビュー: この変更は純粋計算のみ。通信・秘密・IPC・migrationに変更なし。負残量を保持し、加算overflowはエラー、元気のみ0〜100へ丸める。期間更新は未解決holdだけを繰越し、未吸収債務の配賦・期間一意性・永続化は後続工程で検証する。この段階で実LLMゲートを開かない。

## 過去期間の債務計算

`CarriedDebt`未実装のE0432をRedとして確認後、旧予約の超過target・吸収allocation・未吸収を分離。仕様の2→一回控除、25→10/10/5/0、減額時の未吸収優先・最新allocation逆順refundを3 testsでGreen。根拠revisionの再適用はrefund0、同revision別値/古いrevision/期間巻戻りはConflict、負値を拒否、i64最大値も確認。domain/engine全27 tests・ClippyがPASS。

この値は閉じたoriginの横断調整専用であり、同一originへの適用を拒否する。請求実績はactual、残量調整はabsorption/refundで区別し、同一期間のCを再控除する用途には使わない。台帳との原子commit、複数債務のFIFO、period一意性はまだ未接続。依存/IPC/実送信の変更なし。

## 全scopeの送信計画

未実装importのE0432をRed確認後、本人とapp/world日月の5口座を必須とする純粋な計画を追加。金銭（USD 10^-9整数）/token/回数、全体各scope不足、重複・欠落・単位不整合、context、period/revision、無料0上限、元気0/負残量/未吸収債務/guard、見積りoverflowを6 testsでGreen。domain/engine全33 tests・ClippyがPASS。hard-link警告回避には小さい純粋crate用targetだけincrementalを無効化した。

token単価型の課金上界と固定回数料金の上界を区別し、後者はtoken上界がなくても金銭の有限予約を許す。厳格token方式はどちらでも上界が必要。価格欠落を無料へ変換せず、VerifiedNoChargeだけ料金情報なしの金銭0計画を許す。未保証token推定による無課金回数方式はcontext見積りの制限を残す。計画は口座period/revisionを固定するが、DBでの再検査・全口座atomic予約は次工程。従来mock経路の置換・ゲート解放はまだ行っていない。

## IANA calendar adapter

native module/RefillKind/Jiffの未実装import E0432/E0433をRed確認後、UTC半開区間とnative calendar変換を追加。NYの23/25時間日、東京の現地0時、うるう月/月替り/年替り、São Pauloの深夜gap、Apiaの欠落日、未知zone/固定offset/不正timestamp/manualの自動補充拒否を4 testsでGreen。workspace全82 PASS/3 ignored、全target通常featureのClippy・format・文書89/境界検査PASS。GUI-feature全体の再検証はP3統合後に行う。

直接依存は既存lockのJiff1.0.3のみ追加し、package集合/版の差分なし。必要性・MIT選択・MSRV・既定featureは[依存方針](../../development/DEPENDENCY_POLICY.md)へ記録。OSV照会はsandbox内DNS失敗後、公開名/版4件だけの許可済み外部照会で完了し、既知指摘0。LLM・LAN・実キーへの接続ではない。calendar変換は設定timezoneを読み、OS設定を変更せず、clockや補充承認を自動取得しない。period一意性とclock変更判定は次工程であり、この4 testsだけで完了扱いしない。

## Q06の期間内coverage

期間内のCと横断債務の二重控除になる未規定ケースを具体例付きでOPEN_ISSUESへ提示し、利用者が「期間内で賄えた分は再控除せず、不足分だけ繰り越す」を採用した。会計正本へ反映。未実装E0599/E0432のRed後、origin coverageを引いた旧債務target、期間内補充時のcoverage、既存H/Dを借りないFIFO funding、訂正時の旧Cと将来吸収refundの分離を新規7 testsでGreen。domain/engine全40 tests・Clippy・format・文書/境界検査PASS。

coverage計算はCに既に含まれる実績を再控除しない。元の負残量も保持する。coveredはUI入力から受けず、台帳を根拠に渡す必要がある。DBへの永続化・同時精算・全体口座の統合は未完了で、これらの純粋テストをゲート達成と混同しない。この採用は実APIの新たな利用許可ではない。

## origin periodのSQLite保存

未実装メソッドE0599をRed確認後、migration7へ期間・現在pointer・予約origin・数量差分journal・period receiptを追加した。既存accountはperiod1のままbackfill。予約の不足判定は旧H由来のDも含め、旧実績は旧Cへ精算する。復旧/未送信中断も予約originのHだけを解放し、現在Hから過去の保留を引かない。期間の補充/隣接境界の判断は純粋domainへ委譲する。

新規integration3 testsで旧Unknown跨ぎ/旧実績2の独立精算、receipt再適用/境界重複/古いrevision/時計巻戻り拒否、持越保留を含む不足/未送信だけの解放を確認。unit3 testsでperiod切替後の保存失敗の全rollback、初期/差分台帳からB/G/C/H再構成、実schema6 fixtureのupgrade/reopenと全migration source不変を確認。domainの新規3 testsで繰越/重複・後退・飛越境界/負残量停止を確認した。

途中のfixtureコンパイルで`&&str`がSQLxの静的SQL型に合わず、`iter().copied()`へ修正した。安全検査を迂回するAssertSqlSafeは導入していない。その後の実行中にsourceを更新したためdoc testで旧buildとの版不整合が起きた実行は不合格として扱い、変更を止めて再実行。最終はworkspace **98 PASS / 3 ignored**（doc testも成功）、全target通常feature Clippy（警告拒否）、format、文書90/境界検査PASS。incremental copy warningによる遅延を避け、共有targetを保持したままworkspace crateのincrementalだけ無効化して検証した。

適用済み1〜6はmainと同一bytes/LFを別途照合。7は一時DBで検証し、実アプリDBは未更新。既存連続mock/保存/部分精算/並行精算/実process crash・lockも回帰成功。現在の期間保存APIは承認済み境界の内部永続化だけで、時計異常承認・timezone変更・自動補充・全scope設定は未接続。負残量rolloverと旧期間の予約超過targetは暫定的に拒否し、次の債務台帳統合までholdを保持する。[セキュリティ自己レビュー](SECURITY_REVIEW.md)を追加。P3全完了・G1/G3達成・実API利用はまだ未実施。

## 債務台帳の統合

直前の暫定拒否を5件の失敗テスト（旧超過GateClosed/現在負残量BudgetInsufficient）でRed確認後、追加migration8でOpened/Evidence/Absorbed・期間effect・origin coverage journalを導入。元期間C/Hとcurrent D、訂正revision/usage差分、未吸収/吸収/返金を同じtransactionへ保存する。旧予約超過2の一度だけ吸収、25の10/10/5/0繰越、未吸収優先の減額、現在refundの冪等性、期間内支払済み分の再控除なし、現在不足の次期への引継ぎがGreen。純粋なrollover planは未払いoriginを明示し、保存前にCを捨てない。

補充も共通のgrant処理へ寄せ、Gだけを増やし、古い債務の吸収と現在Cのcoverageを更新する。複数債務はorigin/実行のdurable作成順（ID字句順ではない）で吸収し、refundで得た原資も未吸収へ配賦する。回数精算済み等の別口座には影響させない。未吸収がある口座では0額予約も拒否する。

追加確認: debt effect保存時の失敗で旧C/H・現在D・根拠・effect・usageを全rollback、独立接続の重複精算/競合revisionで二重吸収・refundなし、実processがcommit後にdestructorを通さず終了してもreopen/recoverで残量8・旧実績5・Paused/intentfalseを維持。invoice集計とbudget journal/effectを合算しない。migration6 fixtureから8へのupgrade/reopenも成功。migration7は変更せず、実アプリDBへはまだ適用していない。

最終回帰: workspace **110 PASS / 3 ignored**、doc test・全target通常feature Clippy（警告拒否）成功。format・文書90/境界検査も確認する。実キー/ネットワーク/G1 release WebView・時計異常承認・timezone設定変更・口座設定/全scope/発話予約への統合・最小UIは引き続き未完了。P3完了とは報告しない。

## 凍結した口座計画の原子予約と中断

R05/C28: 未実装メソッド/エラー型のE0599をRed確認後、純粋な5scope計画のperiod/revisionを同じ予約transactionで再確認する内部APIを追加。正当な変更はStaleBudgetSnapshot、同条件なのに不足する場合はInvariantViolationとし、全口座の途中更新をrollbackする。scope/IDの一意性・必須数等はdomainの共通検証に集約。4 testsで5scope同時予約・実行ID重複・最後のscope変更による全rollback・同条件不足・欠落/重複/guard拒否をGreen。

driverの新規2 testsは当初、Invariantで世界が止まらず、Staleがfailed扱いになることをRed確認。判断/発話の両段階でInvariantを世界Error、Staleをinterrupted/Paused・intentfalseへ変更し、次のrequest・再抽選・架空沈黙・発話公開がないことをGreen確認した。safeなエラーcodeだけを返し、provider本文や秘密を混ぜない。

最終回帰はworkspace **116 PASS / 3 ignored**、doc test・全target通常feature Clippyが成功。実LLM用の口座定義/単位binding、profile/price/estimate revision、当選者をこのAPIへ結ぶ製品経路はまだ残る。既存mock専用gatewayを実LLMへ暗黙転用していない。draft [PR #7](https://github.com/mikoto2000/Mederium/pull/7)を作成し、会計基盤head `862ca95`の文書job/通常製品test/JS/UI buildはCI成功、Tauri registry/build・isolated Windows probe jobは進行中で確認する。

## 口座設定と全体上限のリンク計算

R05/R11/C25: 未実装import E0432をRed確認後、Activityの金銭/token/回数・日/月/手動補充、全体4scopeの金銭専用/日月対応、0と負値の区別を純粋specへ集約した。新口座の初回付与と既存容量変更を分け、既存口座の編集で初回付与関数を呼ばない契約にする。

リンクしたapp/world日月の更新、独立worldを保つapp更新、明示unlink/relink、実効上限は合計ではなく各cadenceの小さい方、0/i64最大/矛盾したリンク値の拒否を新規5 testsでGreen。domain/engine全49 tests・Clippy成功。native設定保存・同時commit・画面表示への接続は次工程であり、UIの仕様合格はまだ主張しない。

## 実用口座の定義と所有者binding

未実装module/method E0432/E0599と所有者kindの未実装をRed確認後、追加migration9でscope/unit/refill/IANA timezoneとagent/接続テスト/app/worldの所有者を固定した。初回付与と設定は同一transactionで保存し、重複scope/owner・不正ID/所属/単位/zoneは付与前に拒否する。既存mock口座はbackfillして実用化せず、設定のない実用計画はGateClosed。保存した定義から5scopeを読み、予約時にscope/world/activeも再確認する。実用口座のlegacy/mock予約経路は閉じる。

新規native integration4 testsで0金銭上限の5scope、誤設定拒否/重複初回付与なし、mock残100を流用しない未設定gate、未登録agent用接続テストの専用活動口座と全体4上限を確認。unit2 testsで定義保存失敗時の付与/period/journal rollbackと履歴単位/所有者の不変性を確認。domain1 testで所有者kindとscopeの対応をGreen。既存CAS4 testsも実用定義を使い、最後の月次scopeの正当な期間切替で全rollbackする形に更新した。

最終回帰: workspace **128 PASS / 3 ignored**、doc test・全target通常feature Clippy成功。実schema6から9のupgrade/reopenも成功、1〜8は変更しない。UI用のi64金額/累積数量は精度を落とさない十進文字列で実装する予定で、既存mockの固定100回以外の資金入力をJS浮動小数点へ依存させない。管理queue/receipt・リンクした4scopeの一括設定・単位切替・clock/TZポリシー・profile/price/実接続目的とのbinding・最小UIは未完了。

PRの会計基盤head `862ca952802d5c5b3ad59d33817e3b0375cf9c93`は[Product Foundation](https://github.com/mikoto2000/Mederium/actions/runs/46142626267)と[Documentation/Windows probes](https://github.com/mikoto2000/Mederium/actions/runs/46142626258)が全成功。これはそのheadの証拠であり、後続のlocal変更のCI成功やPlayable Alpha完成を意味しない。

## 金額・数量の十進文字列境界

未実装import E0432をRed確認後、native境界でUSDをnano USDへ正確に変換し、token/回数は整数文字列のまま扱う関数を追加した。JS浮動小数点を経ず、入力精度超過を切り捨てて0へ変換しない。負値は入力では拒否し、利用可能残量の表示では保持する。

4 testsで1 nano USD/i64最大・JS安全整数を超えた数量の往復、JSON文字列、i64最小負残量、非数/指数/全角/桁区切り/小数精度超過/長大入力の拒否をGreen。全target通常feature Clippy・format・文書90/境界検査PASS。新しいDTOと画面のフォームがこの境界を使うことは次工程で統合検証する。この変更でまだUIや実接続を有効化していない。

## 全体4scopeの管理queue統合

R05/R11/C25: 容量変更メソッドのE0599、全体DTO/Change variantのE0432/E0599をRed確認。追加migration10とGlobalBudgetDtoでapp/worldの日/月を同時に設定し、既存queueのtarget revision・pending preview・command receiptへ接続した。入力金額をnativeの十進文字列境界で正規化し、linked中のworld値をdomainへ委譲して揃える。独立worldと過去Gの追加承認を保持する。

現在期間のGは明示指定がなければ変更しない。指定時も新B−旧Bの差分だけをGへ反映し、C/H/D・債務を消さない。Activityの容量変更でこの操作を使ってGを増やすことはspecが拒否する。負残量は隠さず停止条件として残し、負G・overflowを拒否する。新規domain3 testsがGreen。

native integration3 testsで4scope一回適用/receipt冪等、独立worldを保つapp更新/現在Gの未承認変更なし、pending FIFOと注入時計なしの初期期間作成拒否を確認。unit2 testsで4口座目の保存失敗による全限度・リンク状態・適用revisionのrollback、i64最大値のJSON文字列/保存数量の一致を確認した。actorはClock portからUTCを渡し、ストレージがOS時計を直接読まない。

最終回帰 **140 PASS / 3 ignored**、doc test・通常feature全target Clippy成功。format・文書/境界検査を確認する。これはRust管理経路の検証で、公開IPC・フォーム・停止中の単位切替・自動補充・clock/TZ変更・G1/G3/実LLMは未完了。実用定義head `64d6ca024a45edb291e9b0c499cf3140ead98ad7`の[製品CI](https://github.com/mikoto2000/Mederium/actions/runs/46144880107)・[文書/Windows probe CI](https://github.com/mikoto2000/Mederium/actions/runs/46144880082)も全成功。後続local変更のCIと区別する。

利用者は2026-11-29、無料枠枯渇に対応してworkflowの一時停止と、実装完了・レビュー・ローカルCI一式の合格を条件とする通常マージを明示許可した。hosted CI未実行を成功に置換せず、この利用者指定のマージ条件として扱う。workflow停止のnative Firefox操作は環境のURL制御未対応で停止され、無効化は未実施。未停止の状態で新たなpushは行わず、この単位はlocal commitに保存する。Phase 3のLive/公開HTTP・資格情報/実WebView・不明実績照合等の残件を完了するまでPRをマージしない。

### レビューで発見した有料の未対応課金項目

有料応答に未対応の課金項目があった場合、既存処理は金銭をUnknownへ残すが、本文Validだけで接続成功を返し得た。新integrationの失敗で再現後、同じtransactionで接続を保留し、Unknownな金銭Hを維持するよう修正した。モデル/料金revisionも不変のarchive・evidenceから停止判定し、別モデルの接続成功や接続保留解除で同じ未確認tariffが復活しないようにする。新しい根拠付きcontract revisionの保存は許すが、旧Unknownと接続保留は消さない。既に送信済みの精算はこの新規送信guardで妨げない。

正常本文でも保留が残る場合は共通gatewayから成功を返さない。確認済み無課金の0料金は従来どおり区別する。binding14・既存evidence6とnative全target Clippyが成功。追加再回帰もTauriを含むworkspaceと全target Clippyが成功した。UI25件・build・format、製品境界・文書90件・差分検査も成功。

利用者による両workflowの停止完了を確認済み。以後のpushは通常どおり行い、Phase 3全体の完了・レビュー・ローカルCIをマージ条件とする。hosted CIの枠不足は成功とは記録しない。

### 明示モードと実口座による活動判定

追加migration28でMock/Native選択とrevision/command receiptを保存する。既存DBの既定はMockで、選択だけでは開始しない。停止/一時停止中のCAS変更だけ許可し、旧receiptは後の選択や明示開始を復元・取り消さない。未実装module/method、Nativeに対するmock runner許可、receipt再実行による新permit失効をそれぞれRed確認し修正した。

Nativeの活動可否は本人の実活動口座と全体4scope、料金根拠、モデルrevision、保存した経路承認、接続保留から判定する。mockの100回は参照しない。元気100→予約90→実績70、実行3回の各全体上限9/10で次の固定料金3を予約できないことを確認した。送信直前の完全本文・全revision検査と予約は引き続き共通gatewayが行う。

観察用snapshotには実活動口座の正確な十進文字列を載せ、Native表示でmock残高・リクエスト単位へ誤変換しない。UI26件/build/formatとTauriを含むworkspace回帰・全target Clippyが成功。追加レビュー修正のreceipt再実行/実口座テストと通常Clippyも成功。localhost通信の初回sandbox拒否は権限を分けて再実行し、通信許可後は全成功した。外部LLM/実キー/有料利用は0。

公開モード選択とNative turn driverはまだ接続していない。製品の実推論gateは閉じたまま、Live経路・実WebView・不明実績照合・全体レビューを続ける。両workflowの内容をWindowsで再現しClippyも含む `scripts/local_ci.ps1` を用意した。cleanなcommitを要求し対象SHAと各stepのログ/JSON結果をignored領域へ記録する。構文/引数束縛は確認済みだが、この一式の実行はフェーズ最終検証で行う。

### 一時停止と送信済み処理の許可を分離

STATE_TRANSITIONSの「新規LLM禁止、送信中完了を反映」に合わせ、共通gatewayに新規送信のadmissionと送信開始後のflight permitを分けた経路を追加した。最初のtransport pollもadmissionを要求する。通常の一時停止後はflightが有効な送信済み処理だけ完了でき、電源/ネットワーク/明示中断はflightも失効させる。従来の単一permitと接続テスト復旧APIは同じpermitを両方に用い、挙動を維持する。

新APIの未実装E0599をRed確認後、localhostでリクエスト到着後にadmissionを失効させ、正常応答・活動1回・各全体3・請求合計3を保持するテストをGreen。共通gateway全7件と通常全target Clippyが成功。実LLM/有料API/実キー/OS設定変更は0。Native turnへの配線と実際の電源/ネットワークflight fenceは次工程。

### 全判断完了後の抽選予算再確認

R03/R05/R11: ある人格の判断後に他人格が共有予算を使うため、抽選候補の活動可否と元気を全判断完了後に再読する境界を純粋TurnMachineへ追加した。Decision本文・希望・理由は変えず、抽選前にだけ予算情報を更新する。抽選済みの候補変更や再抽選は禁止する。

未実装method E0599をRed確認後、先に判断したAが共有上限不足で外れ、最新元気60のBの重み3000だけが残ること、理由を保ち、当選後の予算不足で失敗しても再抽選しないことをGreen。engineのturn全7件が成功し、runtime/SQL/Tauri依存は追加していない。

### 自律ターンのNative経路

Mock/Nativeのbackendを明示し、同じTurnMachine・情報allowlist・抽選・公開commitを使う。Nativeは本人の保存済みprofileから最大出力を読み、完全な判断本文を事前検査し、共通gatewayで5scopeを予約・送信・精算する。判断後と全判断完了後に予算を再読し、当選後も発話直前に再検査・原子的予約を行う。mockのExecutionStore/財務処理をNative応答へ二重適用せず、失敗をmockへ置換しない。

Windowsでは明示開始ごとに所有するnetwork watchと不変のflight世代を作る。ネットワーク変更で待機中もPaused/intent=falseへ移り、送信中はflightが失効する。電源通知・終了もflightを同期失効し、再開で旧世代を復活させない。通常の一時停止は新規admissionだけを止め、送信済み完了と実績を反映する。公開commitはwriter取得後に電源epochとnetwork世代を再確認する。

`run_one_native`の未実装E0599をRed確認後、Windows localhostのscripted HTTPで以下の4ケースを実行した（ignored testを名前指定して明示実行、1 test / 4 cases PASS）。外部LLM、実キー、有料API、OS設定変更は0。

| ケース | HTTP/活動実績 | 全体4上限それぞれ | 公開/終端 |
|---|---|---|---|
| 通常の判断→発話 | 2回 | 6 nano USD | 1発話、Paused |
| 判断送信後に一時停止 | 1回 | 3 nano USD | 発話なし、Paused |
| 発話送信後に一時停止 | 2回 | 6 nano USD | 送信済みの1発話、Paused |
| 全員の本文が文脈上限を超える | 0回 | 0 | Interrupted、Paused、架空の沈黙なし |

実際の最大出力512がHTTP本文に入ること、mock消費0も確認した。ネットワーク失効は保持したwatchの境界にテストsignalを注入し、待機中の停止・古いcontrol receiptで再開しないことを検査した。電源通知はDriverへ合成イベントを渡し、明示再開後も旧flightが無効なままであることを確認した。実際のOSスリープはPhase 2の4ケースを参照し、今回それを再実行したとは扱わない。

本文事前検査で全員が実行不可の時に、continuous runがRunningのまま架空の沈黙を繰り返す問題を追加ケースでRed確認して修正した。Tauriを含むworkspace回帰・全target Clippy、追加のNative 4ケース・driver24件・engine turn7件、実コマンド登録試験とGUI Clippyが成功した。

製品側のG1/G3解放はまだ行わない。公開simulation_controlは保存済みNativeモードでもRust側の未解放gateで拒否し、rendererのnativeAllowed=trueでは変更できないことを実registryで検証した。公開モード選択、秘密のraw IPC/実WebView、明示Unknown照合、3人格の全体シナリオ、最終ローカルCI/レビューと通常マージは残る。実LLM許可は旧隔離campaignから再利用しない。

### 資格情報のraw IPCと入力欄

NFR03/G1: 秘密を含むIPCはTauriの引数ごとのserde変換を使わず、boundedなraw byte bodyをnative decoderへ渡す。secretを含み得るserdeエラーは全て固定InvalidInputへ置き換える。未知/重複/欠落/型違い/非UTF8/過大body、キーのCRLF/非ASCII/長さ超過を拒否し、owned secretはZeroizingへ分ける。操作metadataだけがSerialize可能で、秘密・秘密hashをcommand receiptへ加えない。

decoder未実装E0425、driver資格情報操作のE0599、adapterのraw body未対応、フォームのmodule未実装をRed確認後に実装した。資格情報操作は非simulationの排他leaseを使い、run intent/turn/接続確認との並行変更をOS操作前に拒否する。snapshotの保管状態/revision/cleanup pendingはSQLite metadataだけから読み、OSのキー本文を取り出さない。

UIにはOS保管状態・再登録必要・後片付け待ちと、password欄/削除確認を追加した。入力欄をnative await前とfinallyで空にし、adapterの送信byte bufferもfinallyで消去する。JS/Tauri内部の全copyがzeroizeされるとは主張しない。削除確認はcredential revisionに結び、登録し直したキーへ旧確認を流用しない。Nativeのcredential_storage_ready=falseは維持する。

実Tauri registryで、JSON形式はInvalidInput、正しいraw入力は未解放GateClosed、不正型へdummy secretを入れても固定エラー、remote originの拒否、秘密取得commandが存在しないことを確認した。追加レビューでUUID形の秘密をcommand/connection IDへ重複させるとmetadataになり得るケースをRed再現し、新規操作のdecoder/service両方で拒否した。既存Applied receiptでは引き続き秘密を読み比べず、OS操作を繰り返さない。

Tauriを含むworkspace回帰とGUI全target Clippyが成功（詳細はignored `.workflow-state/evidence/phase3-credential-workspace.log`）。最後のmetadata重複拒否もcredential系20 PASS/1 ignored・実registry1 PASS・GUI Clippyで再検証した。driverのOS操作前排他1件、UI29件/build/format、製品境界/文書90/差分検査も成功。実キー・外部LLM・有料呼出しは0。実WebViewのG1、browser password/autofill抑止確認、Native gate解放、Unknown照合、3人格シナリオ・最終CI/レビューは未完了。

### WebViewの新規password保存と一般autofill

G1: Windows所有UI threadのwith_webview callbackから、WebView2 Settings4のpassword新規保存と一般autofillを明示falseにし、両方の値がfalseと読めた時だけ内部のbrowser gateを開く。UI threadでcallbackを待つblocking処理は置かない。失敗・未対応・値がtrueのままの場合はgateをfalseに保つ。OS保管検証flagとのANDが、公開set/deleteとsnapshotの保管可否を決める。productionのOS保管/実推論検証flagは引き続きfalse。

未実装function E0425をRed確認後、初期trueの2設定を無効化できたケースと、4つのsetter/getter失敗・設定が無視されるケースを2 testsでGreen。実registryではOS保管検証bitだけtrueにしてもbrowser bit未確認ならGateClosedとなることを確認した。Windows COM adapterはdesktop-shellでcompile・実registry1件・GUI全target Clippy成功。新規直接依存の必要性、厳密版、MIT本文、OSV2件の既知指摘0は[依存方針](../../development/DEPENDENCY_POLICY.md)へ記録した。

[Microsoftの契約](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2settings4)ではpassword新規保存がfalseでも既存passwordの候補表示は残り得る。password autofill全体が無効になったとは扱わない。既存保存データの閲覧/消去は行っていない。実Wry/新しい隔離profileでのG1実測はまだ未完了で、モックruntimeの成功を代用しない。user DBも起動/移行していない。

### G1 release Wry・ダミーOS保管の製品境界試験

Windows x64で任意の新規絶対ディレクトリに専用DB/browser profileを作り、製品と同じCargo.lock・コマンド登録・CSP/navigation guard・raw decoder・OS credential serviceを実行する[明示検証binary](../../../verification/product-secret-boundary/README.md)を追加した。通常構成に追加IPC/report/evaluatorを登録せず、fixture実行をverification sourceのoptional binaryへ閉じ込める。3crate・製品のeval/shell bridge禁止を維持する。複数binary追加後も通常のcargo runがmederiumを選ぶdefault-runを指定した。

feature未実装の失敗を確認後、release binaryをbuildし、新規profileで2回実行した。[結果とbinary SHA256](g1-release-wry.json)は、実Wry・browser設定readback・raw型違い/未知項目/不正secret/JSON bodyの固定エラー、OS保管・snapshotに秘密なし・同commandの別dummy値で再書換えなし・getter拒否・削除/cleanup成功を記録する。初回は実ウィンドウのPASSをUIAとforeground screenshotでも観察した。再実行は判定後に正常終了した。

readonly SQLite検査は2回とも、dummy文字列なし、credential操作2件、Empty/revision2、推論0件だった。OS entryは試験が作ったUUIDだけで、cleanup完了を確認した。既存の利用DB/profile/実キーは開かず、実LLM・有料呼出しは0。出力は合否/metadataだけで、生error/秘密/hashを記録しない。終了時にWebView2のwindow class解放に関する非致命logが出た再実行も、exit0・cleanup/SQLite検査は成功した。

追加レビューでnavigation guardのhost一致だけでは非標準port/userinfoを許すことを確認し、E0425のRed後にexactなembedded originと明示dev originだけを許す純粋predicateへ統一した。WebView安全性3 tests、optional proofを含む全target GUI Clippy、実registry1件、UI29件/build/format・製品/文書/差分検査が成功した。

G1のこのWindows x64構成に基づき、productionのOS保管検証bitを同archだけで有効化した。公開set/deleteは引き続きbrowser readbackとのAND・停止状態・排他lease・revision CASを要求する。未対応/失敗runtimeでは保管gateが閉じたまま。native_inference_readyはfalseを維持し、公開モード選択・Unknown照合・3人格Nativeシナリオ・最終CI/レビュー/マージは続行する。

### 公開モード選択（R02/R03・G1/G3）

set_inference_modeを最小IPCへ追加し、停止/一時停止・run intentなし・排他lease・revision CASの既存native入口へ委譲する。モード保存は送信権限も開始操作も付与しない。画面は実送信の有無を明示し、native readiness未達時には実LLMの選択を無効にする。開始時のRust側gateは画面の値から変更できない。

adapter未実装・フォーム未export・実registryのcommand不在をRed確認後、UI31件、実registry1件、UI build、製品境界・差分検査が成功した。Native推論の全体解放とUnknown照合・3人格シナリオ・最終ローカルCI/レビューは引き続き未完了。

### 3人格のNativeターン（R02/R03/R05/R08）

既存4ケースのfixtureを人格数で拡張し、3人格それぞれのSOULに固有の架空markerを置いた。各HTTP本文は本人のmarkerだけを含み、参加者名は3名、判断は各1回、発話は全判断後1件だけとなる。各人に独立した活動口座を作り、共有4口座は実際の固定料金を各executionごとに計上し、モック実績は0のままとする。

不足するfixture引数のE0061を確認後に拡張し、明示的なwindows_native_試験3件（既存Native 4ケース・3人格1ケース・既存native OS試験）が成功した。ループバック応答とWindowsの読取専用経路/通知を使用し、実LLM・有料API・PCのsleep操作は行っていない。これは実モデルの会話品質や実接続試験の代用ではない。

### 不明実績の明示精算（R03/R07/R08・AC18/19/25）

利用者が提供元の利用記録・請求記録・実行も請求もない確認を選び、確認した累積回数/合計token/USDだけを入力する停止中の管理経路を追加した。入力はclosed enumとboundedな正確十進文字列のみで、提供元本文/ID/errorや自由文を保存しない。実行IDとrevision CASを固定し、5口座のorigin精算・1件の費用差分・根拠receiptを同一transactionへ追記する。未入力の単位は変更しない。元の本文採否/turn/記憶、送信claim、接続保留を復元/解除せず、同execution再送もしない。

回数0は全単位0の「実行・請求なし」確認に限定し、HTTP headerや既知送信/手動確認1回の確証があれば拒否する。請求実額が元の無課金/固定料金契約と異なる場合は接続を保留し、そのモデル契約revisionを再利用不可にする。後日根拠による費用訂正は差分だけで、請求総額に4制約口座を合算しない。

未実装のnative型/入口、adapter、画面moduleのRed確認後、基本の部分精算・receipt replay・stale CAS・0回への後退拒否、未入力金銭Unknown保持・書込み失敗rollback・増額/減額訂正・本文Missing保持の2 native testsが成功した。UI33件/build/format、製品/文書90/差分検査も成功。Tauriを含むworkspaceの48 test groupsが合格し、詳細はignored `.workflow-state/evidence/phase3-reconciliation-workspace.log`に保存した。新依存/既存migration変更なし。実LLM/有料呼出し0。追加の取消時rollbackと実行なし0精算、古い実行の参照導線、最終CI/レビューを続行する。

追加2件も成功し、明示精算は計4 native testsが合格した。実行なしの明示確認では元claim/本文Missingを保持したまま、この実行の5口座だけを0で確定した。commit直前のpermit失効では費用・根拠・料金契約保留を全rollbackした。GUIを含む全target Clippy（警告拒否）も成功。

### 古い不明実行の参照（R07/R08）

最近100件の管理リストでは保留のある実行を優先し、実行IDによる過去記録の読取を追加した。取得値もclosed numeric metadataだけで、設定/HTTP/精算を変更しない。古い記録にも同じrevision CASの精算フォームを使い、精算後は当該記録を再取得する。画面のscope/単位/状態は日本語で表示する。

lookup未実装E0599/adapter TypeErrorをRed確認後、精算系5 native tests、UI34 tests/build、実registryでlocalの未知ID=null・remote拒否・精算commandの存在と対象なしGateClosedが成功した。製品境界・差分検査も成功。実LLM/有料呼出し0。

### 実LLMの停止理由（R02/R03/R07/R08）

providerの生errorを使わず、closedなPauseReasonを現在processのsnapshotへ追加した。入力/モデル/予算の事前条件不足、全判断不採用、処理中予算変更、接続失敗、network/power変更、時計確認、記録失敗を区別して画面から対処先を案内する。新しい明示操作・実際のモード変更・新しい時計承認で対応する表示を解消し、古いreceipt replayでは状態を変えない。原因表示は会計正本ではなく、再起動時のPaused/Unknown復元は従来の永続記録に従う。

PauseReason未定義/表示未実装のRed後、Native 4ケースで入力過大とnetwork変更時のreasonを確認した。UI34/buildとdriver29 PASS/4 ignored、GUI全target Clippyが成功した。実LLM/有料呼出し0。

### 製品の架空実LLM campaign準備

任意のplayable-proof feature/binaryに製品actor経路の専用試験を追加した。固定された候補endpoint/model、認証なし・確認済み無課金、本人だけのSOUL/経験、接続確認1回+2ターン（通常最大9推論）を使う。活動口座合計10回・全体4金銭口座0、各max_tokens1024、30分、直列・retryなし。実行時は隔離blank WebViewの所有windowで製品power通知を登録し、追加IPC/evalを置かない。通常製品/CIからは起動しない。

feature不在の失敗を確認後、release buildとproof2種を含む全target GUI Clippyが成功。prepare-onlyの専用DBで、推論0・dispatch claim0・credential操作0、native定義の回数容量合計10・全体金銭4口座0・Mock初期状態をreadonly検査した。UI34/build・文書91/製品/差分検査も成功。新依存/既存migration変更なし。

2026-11-29の利用者返信で、この新規campaignに対する指定endpoint/model・認証なし/有料転送なし・HTTP架空本文・合計10回/各1024/30分/直列/自動retryなしの許可を取得した。ここまでは製品実LLM0。これから独立した新規directoryで1回だけ開始し、旧隔離campaignと会計/結果を混同しない。公開Native開始gateはまだ閉じたまま。

### 許可済み製品campaignの初回停止

新規campaignの接続確認1件は実LLMで成功し、架空本文への短い日本語応答を取得した。nativeのclaim/header各1、Responded/Valid/Complete、接続確認活動C1/H0、4金銭口座C0/H0、人格活動C0/H0をreadonly確認した。続く最初のターンは人格への送信0件のままdriver-failureで中断した。自動再試行は行っていない。

原因は製品のSystemRandomではなく、検証binaryが生乱数0を固定していた試験設定ミス。uniform_belowは偏りを避けるrejection samplingで0を棄却し、128回で故障扱いにする。追加したfixture testでErr(InvalidInput)をRed確認した。棄却範囲を避け、参加抽選結果0となる大きな100の倍数へ修正する。最初の実行/精算/中断記録を残し、元の期限と残9回以内の新ID/新予約による継続は別途明示確認する。Playable Alpha合格とは扱わない。

修正後、fixture通常testで100の参加抽選と全重み上限1〜300がGreenとなった。さらに明示ignoredのlocalhost試験で、同じ準備/actor/接続確認経路を使い、金銭4口座0・人格3/3/2+接続確認1の有限9回から、3人格の判断・発話を2ターン、合計9実行Valid/Completeで処理できた。実LLM呼出しは初回1件のまま。

継続用第3引数は元のUTC絶対期限を受け、許容期間を残時間に縮める。新しいDBでも活動枠は9回へ縮め、初回1+継続最大9=合計10を超えない。local CIへ通信しないfixture testを追加した。新ID/新予約の継続許可は確認中で、自動再送はしていない。

利用者が同条件・元の期限2026-11-29 09:58:25 JST・追加最大9/合計10以下の新ID/新予約継続を明示承認した。修正した任意binaryを固定し、初回DBをそのまま保持して新規directoryで継続する。

### 継続の2ターンと残枠

承認付き継続は7推論（接続確認1+各人格判断3×2）で正常終了した。全人格の判断JSONが採用可能で、各turnはwantsToSpeak=falseの正常な沈黙だった。沈黙を架空の発話へ置き換えない。初回を合わせ実LLM8回、再送なし、専用DBと元記録を保持する。

承認済み残枠2回には、架空テーマを投入した通常ターンを割り当てる。3人格は参加したまま活動枠を2/0/0、接続確認枠0として、予算のある本人だけ判断/発話できる状態を使う。宛先/モデル/無課金/各1024/元の09:58:25 JST期限は同じ。余分な要求が出るRedをlocalhostで確認後、2要求・1発話のテーマcaseと既存9要求caseの2 testsが成功した。追加の実LLM呼出しはまだ行っていない。

### 製品実LLM結果と記録の画面確認

[製品campaign結果](product-campaign.json): 初回1・継続7・通常テーマ2の合計10推論で終了した。全10件がResponded/Valid/Complete、口座Unknown/残hold0、費用0、実APIキー0。有効な判断JSONの2ターンの沈黙と、架空テーマ後の判断+日本語発話1件を取得した。継続は明示承認された新ID/新予約を使い、旧記録を削除せず、元の期限・各1024・直列・retryなしを維持した。10枠を消費したため、今回の許可でこれ以上送信しない。自然さ/楽しさの人間評価を機能合否へ置き換えない。

元DBのreadonly backupで[記録コピーのUI確認](recording-ui.json)を行った。通常のhandler/CSP/画面を使うが、確認用serviceは推論とキー保管をfalseに固定しbackground actorも起動しない。実Wry画面とUIAで、3人格・架空テーマ・日本語発話・元気0/予算待ち、発話実績の入力440/出力106/合計546、cache0・reasoning82が出力内の内訳として表示されることを確認した。確認後もclaim2・credential操作0で、元の利用者DB/profileは開いていない。終了時の既知window class解放logはexit0のまま。

Nativeの実行可否をWindows x64の検証bitとOS保管/browser readbackのANDへ接続した。未実装inference_enabledのE0599をRed確認し、実registryでbrowser未確認/OS bitなしを拒否、両方とnative bitが揃う場合だけ許可するBoolean条件を確認した。secret proof/記録viewerのNative gateはfalseのまま。モデルごとの価格・token上界・経路・5予算の判定は引き続き独立して要求する。

利用実績に本人名/用途と提供元の入出力token報告を追加した。回数方式でもtoken報告を閲覧でき、提供元の入力/出力の合計とcache/reasoningの内訳を二重加算しない。JS safe integerを超える値のnative型/画面Red確認後、精算系6 tests/UI34/buildが成功した。画面確認で見つけた表示過密を受け、実行モード設定を段階表示し、単位/内訳を日本語にし、精算tableの余白を整えた。最終全体CIと厳密token方式は未完了。

実registry1・proof2種類を含むGUI全target Clippyが再合格した。画面側はUI34/build/format・文書91/差分検査が成功。ここで対応済み方式の安全gateと記録表示を固定し、Q33の厳密token/従量token方式を残件として扱う。利用者からOpenAI接続情報の提供で足りるか質問があり、接続許可とは別に事前予約の実装が必要であることを説明した。完了範囲の縮小は採用していない。

OpenAI公式のResponses入力計数APIは、構造を含めた正確なinput_tokensを返し、無料で通常の推論quotaを消費しないことを確認した（下記一次資料）。同一本文を固定し計数結果とmax_output_tokensから予約する候補を調査する。追加の計数通信にも有限枠・宛先/キーbinding・power/network/単一claimが必要で、既存Chat Completionsへ未検証の保証として流用しない。OpenAIの実API/キー/有料利用は未許可・未実施のままで、実装/モック検証を先に進める。

- https://developers.openai.com/api/docs/guides/token-counting
- https://developers.openai.com/api/reference/resources/responses/subresources/input_tokens/methods/count
- https://help.openai.com/en/articles/4936856-understanding-and-counting-tokens

### ローカルCIの隔離workspace修正

442071fの基準点CIは製品workspace・UI34・fixture・Tauri registry/製品build/Clippy・文書/補足/純粋安全性/UI隔離/境界まで成功したが、isolated-nativeがテスト前にworkspace誤認で失敗した。nested worktreeのさらに親にmainのCargo.tomlがあるため、exclude済みpackageが親を探索していた。native/tauri-securityの隔離manifestに明示workspace（resolver2）を置き、製品3crateへ加えずに独立させた。再実行でNative4 testsと隔離Tauri buildが成功した。全工程を成功とはせず、修正後headで再検証する。

### 厳密token方式のprotocol部品（まだnative送信へ未接続）

入力計数応答はclosed schema・16KiB・正確な非負i64としてdecodeする。番号は構造上の根拠であり、それだけでは予約/送信を許可しない。body/profile/HTTP claimへ結ぶnative構成は未実装。未定義functionのRed後、JS safe integer超の保持、負数/浮動小数/指数/boolean/文字列/overflow/重複/未知項目/過大body拒否の2 testsが成功した。

Responsesのplain text/usage parserも未定義importのRed後に追加した。reasoning本文を返さず、ツール/拒否/空/切断と数値usageを独立に検証する。statusの型違いで既知usageを失うケースを追加Redで確認し、RawValueへ分けて修正した。未要求のserver tool/料金tier/未知課金要素は料金確定に使わない。Chatを含む10 contract testsと通常全target Clippyが成功した。既存の推定を保証へ変更せず、厳密token/従量tokenの送信gateはまだ閉じている。新依存/実API呼出しなし。

固定されたChat Completions/Responses/Responses input_tokensのnative enumをtransportへ追加した。既定経路はChatのまま。formatは送信時に固定し、countを発話parserへ渡してもUnsupported、別formatや非2xxのcountは計数根拠にできない。未定義enum/methodのRed後、固定base/pathの2単体test、localhostの認証/エコー/usage/切断等10 tests、全target Clippyが成功した。新しいcount fixtureのJSONエスケープ過剰1件は修正して再合格した。Responsesでもsecret echoを破棄しつつ数値usageを保持し、countのsecret echoは根拠として拒否する。新経路はまだ製品admission/IPCへ接続していない。追加依存・実API通信なし。

計数/生成のtext-only本文pairはモデルとsystem/user全メッセージを同じ型からserializeし、private bufferを不変で保持する。生成だけmax_output_tokens/store:false/stream:false/service_tier:defaultを持ち、双方truncation:disabled、countには未対応のmax_output_tokensを追加しない。未定義型のRed後、Unicode/改行/引用符の一致、空/不正model/0出力/escapeでの過大body拒否の2 testsが成功した。pairそのものは送信済み計数の証明ではなく、Serialize/Clone/Debugも付けない。

無料の計数HTTPでもアプリ内の有限回数枠を1つ消費するpure plannerを追加した。架空の生成token/contextを作らず、専用Requests活動と4つの全体Money口座を要求する。未定義importのRed後、5口座のguard/債務/負残高/0元気/欠落/単位違いを拒否する追加caseとdomain全59 testsが成功した。推論の既存7 plan testsも含め、共通の口座/残高検証へまとめた。提供元の無課金確認とnativeでの口座所有・単一claim・本文bindingは引き続き別の実装条件であり、これらのpure部品だけで送信gateを解放しない。

### 計数基盤の全体CIと専用契約

cd2d79d2471006cd372b09a36e2617c134bed92bのclean HEADでローカルCI全20工程が合格した。製品workspace、UI34/format/build、Tauri registry124（明示実機項目11はignoredのまま）/製品build、GUIを含むClippy、文書/境界、安全性補足、隔離UI/Native/Tauriを含む。前回のPhase 0 workspace誤認は再現せず解消した。これは計数基盤の基準点で、製品token統合後の最終head検証を代替しない。

続く専用モデル契約はOpenAIResponses/max_output_tokens/OpenAIExactInputTokensの組合せだけを認め、byte比率/上乗せ値を0に固定する。正規化済み公式HTTPS baseだけをprotocol対応先とし、proxy/HTTP/別port/別path/類似hostnameを拒否する。計数からの条件付き予約額計算は上限/context/overflowを検証し、旧UTF8経路やUIのbooleanを保証へ変換しない。未定義methodのRed後、契約6件・保存3件・binding15件と全target Clippyが成功した。追加binding検査でintegration testからprivate poolを読めないE0616を修正し、公開会計メタデータで未作成を確認した。契約を登録しただけでは従来prepare/claimで全口座・実行が作られない。本文/実HTTP claim/成功receiptと結ぶnative統合が完了するまでは送信gateを閉じたままとする。新たな実API通信・依存追加なし。

### 2026-11-29 再開・最新mainと最新UI資料

main f4346b6の設計改訂・app-shell自動選択・debugのworktree保存先分離・Vite探索制限を通常mergeで取り込んだ。5競合を双方の機能を保持して解消し、内部cfgをapp-shellへ統一、desktop-shellは互換aliasとして残す。workspace回帰、app-shell/custom-protocol cargo check、起動3検査、製品境界/文書検査が成功した。利用者の既存DBを開かず、別model-catalog worktreeの未マージ差分も変更しない。

依頼者の最新mederium-ui-reference.zipを[原本149ファイル](../../ui/references/LATEST_REFERENCE.md)として保存した。過去仕様との不一致は今回の提供物を優先する指示を記録し、D01の非モーダル/暗転なしから中央モーダル/暗幕への変更をQ54へ反映した。47画面の製品実装完了という意味ではない。提案/サンプル値を製品既定にせず、埋込みCODEX_REQUESTは資料の由来として扱い、実APIや他フェーズの実装許可へ転用しない。文書158件のリンク/契約検査成功。

### 入力計数のnative binding・原子的な根拠保存

R03/R08/R09、AC16/17/18/19/25/26の計数経路を追加。未定義の型/methodのRed後、専用Requests活動+4金銭scopeの計数予約と、元本人/turn/本文/モデル/価格/経路/key revisionをnativeで固定する。count/generationの本文はprivateに保持し、受信後に本文を作り直さない。migration29に計数意図・成功した正確整数・上界違反の数値根拠を追記し、既存1〜28のSQLは変更しない。本文/推論内面/キー/hashを新しい根拠へ保存しない。

計数も既存の単一claim・pin・TLS・header/final receipt・permit処理を共用する。正常な計数は0金銭/1リクエストを精算し、モデルの生成token消費として扱わない。計数成功では接続復旧holdを解除しない。成功根拠と0費用の精算を一つのtransactionで保存し、失敗時は既存headerの事実だけを残す。別本文/生成IDへの転用・120秒失効・変更済み設定・context超過は予約を拒否する。同じ生成IDの計数を取消後に作り直すケースを追加Redで確認し、immutable intentと一意制約で拒否した。別候補の計数精算後も同じ本文・同じ計数のまま最新5scope revisionで再計画できる。

上界違反のusageを受けても既知実績/費用は先に精算し、接続とその契約revisionを隔離する。隔離されないRedを確認して数値failure根拠を追加した。本文を公開せず、次の送信を止める。計数binding6 tests、既存binding15/gateway7、workspace全回帰、通常全target Clippyが成功。共有送信処理の整理時にunused_mut警告を修正した。最初の複合テスト呼出しはfilterがintegrationにも掛かり0件だったため、filterなしで15+7件を実行し直した。

これはnativeの基盤とcoordinator APIであり、継続driver・候補全員計数/抽選・接続確認quote/承認・画面の同意/結果への統合はまだ未完了。製品の厳密token/従量token gateをこの段階だけでは開かない。新しい実API許可は未取得、追加の実LLM・実キー・有料利用は0。今回の変更では依存を追加していない。最終headの全ローカルCI/レビュー/マージは今後の工程。

計数前の必要条件フィルターを純粋domainへ追加した。未定義importのRed後、最大出力だけでも賄えないtoken/金銭予算、guard/不足を除外する8 plan testsが成功した。成功から予約planやtoken保証を返さず、実予約は正確な計数を要求する。native側は承認済みrouteとモデル契約を再読出しし、公開のpreflightはHTTPなし、gatewayのprepare_with_countだけが実際の計数を実行する。未定義methodのRed後、閉じたadmissionではDNS観測もHTTPも生成executionも発生せず、未送信計数予約を正確な0として解放する追加testが成功した。計数binding7/既存binding15/gateway7とworkspace全target Clippyが合格。まだdriver/quote/UIへ接続していない。

Driverのnative予算表示/準備判定も、計数方式ではHTTPなしの必要条件と専用計数枠を確認する形へ分けた。既存のbyte estimate経路がGateClosedになるRedを確認し、fixtureのsave_agent_dto呼出しを修正した後、予算/元気の2回帰とClippyが成功した（実機localhost2ケースは通常実行ではignored）。このreadyは事前の可能性で、予約/HTTP許可ではない。実行側の全候補計数・不変本文cacheと抽選への接続は引き続き残件。

抽選前に全員の判断が揃った段階だけ、重みが正の発話候補の本人入力を取得するengine境界を追加した。未定義methodのRed後、本人SOUL/経験/判断のみ・判断後元気・抽選後再取得拒否・乱数/状態を消費しないことを含むengine8 tests/乱数1/Clippyが成功した。

最新口座revisionへの再計画が日次期間の変更まで受け入れるRedを追加し、計数前の論理生成5scopeの口座ID/期間をsnapshotへ固定した。通常のrevision変化は同じ本文のまま再計画できるが、期間/口座の変更は計数から生成/再計画/dispatchまでStaleとして拒否する。計数binding8 testsと全target Clippyが再合格した。migration29は変更せず、既存snapshotへdefault付きの追加metadataのみを使う。これらは引き続きdriverの全候補計数への準備で、製品経路全体の完了とは扱わない。

Nativeターンの「不変本文の準備」と「予約して送信」を分け、準備時のNativeFlightを生成まで所有する内部型へ整理した。公開API/IPCは増やさず、現時点では旧gateway.prepare経路のまま。通常の予算2回帰/Clippyと、明示Windows localhostターン4ケース（正常、判断/発話中pause、context超過）が再合格した。電源/ネットワーク/再開で古い世代を新しいpermitへ付け替えずに済む境界とし、抽選前候補cacheへ接続する準備である。

計数準備/応答の利用不能を、計数後に分かった生成予算不足と区別するnative failureへ整理した。未定義variantのRed後、専用計数枠が残り1では接続確認用の計数+生成2要求を始めず、DNS/HTTPも発生しないことを確認した。fixtureでは旧汎用reserveからnative口座を消費しようとしてGateClosedになったため、正規の計数claim/精算で枠を消費する形へ修正した。計数binding9 testsと全target Clippyが合格。正常な手動pause後の計数中断で、不要な失敗理由を上書きしない条件も維持する。

抽選前候補cacheをdriverへ接続した。全判断の後、actor mutexを保持せず各候補の不変本文を準備し、同じNativeFlightと元気を保持する。全候補の準備後に最新予算を再計画して一度だけ抽選し、当選者のcacheだけを消費する。計数済みの候補には追加の計数枠を要求せず、失効/世代変更/期間変更で再計数や再抽選をしない。準備失敗/失効でもturnを未完了のまま残さず中断commitへ進める。既にある電源/時計/ネットワーク/手動pauseの理由を準備失敗で上書きしない。

app-shell/custom-protocol checkと明示Windows localhost3 tests（通常ターン4ケース、3人格/情報境界、接続確認一度だけ/metadata replay）が成功した。Clippyのネスト警告を解消した。公開の計数経路は同意UIと全経路検証が揃うまでdriver側で明示的に拒否しており、この段階で実APIを起動しない。次に計数のTLS全経路・接続確認quote/承認/復旧・画面へつなぐ。

### 計数と生成のローカルTLS統合

R03/R08/ACのnative計数境界を、外部LLMを使わず検証した。公式hostnameを127.0.0.1:443へ固定した注入resolverと、test専用rootを使う2要求のPython TLS fixtureで、同じmodel/input/truncationを計数・生成へ送り、計数37と生成usage37/3を別精算する。有限回数枠は2、生成料金だけ3 nanoUSD、残Held/Unknownは0。試験追加時の未定義root注入/helperのRed後、明示ignored試験1件、従来TLS検証1件、全target Clippyと通常app-shell/custom-protocol checkが合格した。OS trust/製品root設定/実API呼出し/新依存は追加していない。これはプロトコルfixtureの結果で、提供元実機試験・全Phase 3完了とは区別する。

### 計数後の接続確認・復旧見積り

固定架空sampleだけを新IDで計数し、numeric receiptの期限内に生成を別承認する経路を追加した。計数成功は接続holdを解除しない。生成のreserve/intent/claimは従来の承認記録を要求し、成功後も旧Unknownは保存する。未定義methodのRed後、既存復旧・計数を含む17件が合格した。新testのfixtureを、Unknownがtransport文字列ではなく予約状態である点、無料計数の金銭4口座は0精算になる点、Responses messageのcompleted必須条件に合わせて修正した。見積りには計数済み入力を正確な十進文字列で示し、期限は計数完了から120秒以内に制限する。まだ製品UIの計数同意経路は接続していない。

### 明示計数同意とnative見積り操作

接続確認の既存IPCに任意の計数command IDだけを追加した。UIは固定架空本文と、計数無課金/有限1回消費/生成別承認を先に表示し、同意なしでは計数を要求しない。モデル契約フォームは公式Responses入力計数方式とmax_output_tokensを扱い、旧未検証byte方式を保証へ変更しない。通常開始にも候補計数を含む送信を明示する。

native計数操作はexclusive leaseを保持し、HTTP中はactor lockを解放する。見積りから承認・生成まで同じnetwork watchを保持し、変更済みの経路を新watchで復活させない。重複command IDで再計数しない。別操作中の拒否テストのRed→Green、driver3件、計数/復旧17件、会計6件、UI35件とGUI featureを含む全target Clippyが合格した。誤ったintegration target指定1件は未実行とし、正しいlib reconciliationの6件で検証した。会計一覧のInputTokenCountと計数済み入力はmodel usageとは分離した。追加依存/実API呼出しなし。製品ターンの計数gateは最終統合確認まで閉鎖中。


### 最新UIの適用と限定試験の準備

R14/R16/AC39・IMP-003/013/014を最新原本に合わせて[実画面で確認](LATEST_UI_CHECK.md)した。GUI再開後に封筒と操作部が隠れる配置を修正し、Tab/逆Tab/Escape/focus復帰と受付だけが増えることを確認した。UI36 tests/build、通常DTOからの元気非投影を確認。公開版にDEV getter/解除flagを追加していない。privateな計数/生成のowned bufferはZeroizingへ保持し直した。全copy消去の保証ではない。

TLS fixtureを3活動単位・token単価へ拡張し、計数37/出力3の合計40token、料金2nano、回数1の精算を各ケースで確認した。計数枠の最後の1回を使っても取得済み根拠の生成が成功する。6 HTTPはlocalhostのみ、実APIなし。初回fixtureのbase変更だけではgrantが10のままになる点を修正し、capacity/grant両方を1にした。

実APIは[限定計画](COUNTED_PROVIDER_TRIAL.md)で承認済みだが未実行。専用binaryは承認/期限/固定上限のRed後、純粋検査と料金上界0.001344 USD・5口座の準備検査が合格した。通常CIでは実APIを呼ばず、通常製品のcounted gateもfalseのまま。新しい依存なし。

レビューで、見積り承認から新しい接続operation開始の間に電源epochを取り直せる問題を発見した。Red後、network watchに加えて非復活のLifecycleStampを保持し、承認済みでも旧epochを拒否して予約を解放することを確認した。watch receiverだけを保持してDriver/DBの循環参照も作らない。計数の永続化失敗がdriverをErrorへ閉じることもRed/Greenで補強する。最終の全工程CIとレビュー判定は別に記録する。
