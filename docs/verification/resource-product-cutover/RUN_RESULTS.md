# Phase C3b-1 明示有限Memory復旧・単一Driver統合

base main1f1ffeb（C3a実装PR41・記録PR42/main回帰/専用worktree cleanup完了後）。専用codex/resource-product-cutover。R29〜31/AC78〜89・94/ADR0020/IMP-031・043。実API・有料LLMなし。[計画](../../development/ENERGY_WORLD_TOKENS_PLAN.md)。

## 現在の境界

PR43を通常merge2a74927。Memoryのtoken-only承認/再評価・一回起動・有限Native計数・承認jobの新ID/新予約/実HTTP・両口座精算から段階採用/最終headまで、単一Driverの停止中leaseに統合した。最新head56ac30bの標準52項目を新規実行し全て成功（Rust688/ignored25、UI80、固定resource TLS10件/125 HTTP）。[CI manifest](CI_RESULTS.json)。製品IPC・登録時一回評価、公開DTO/必要UI、App/Power/読み取り専用Inspectorの原子的G2切替はC3b-2へ残す。C4/C5も残す。承認を実行/製品全体の完了へ読み替えない。

## 短いTDD

Memory復旧API未定義のcompile Redを確認し、保存済みresource-summary-v1 jobと現在のNativeモデル/経路/資格metadata・Source、全期間World/元気/Unknown snapshotへ結合する有限承認を追加した。最大生成数1〜128と最大計数1024+生成数、累積R上限=context limit×最大生成数を固定し、sourceはNativeで再検証する。5分の単調期限とactor session/store owner/Signalへ拘束する。

承認は元sources/確定head/既存会計を保持し、次の有限job generationとreceiptだけを作る。既知で全required account精算済みの受信candidateだけを後処理候補として保ち、Unknown candidateを既知として採用しない。同commandは同receiptで新grantなし、別commandで同reviewを再生しても世代/上限を再付与しない。新予約・metadata HTTP・生成・通常活動開始は行わない。旧会計テーブルや料金を参照しない。既存のgeneration receiptの未使用金銭列はNULLのままで、C4の旧撤去対象として区別する。

条件付き保存試験4件: 停止前のreview拒否、承認後もC/H/実行数不変・metadata0・元source hash保持、再起動session/5分期限/予算変更でactivation拒否、stale reviewではjob generation/承認receipt未作成を確認した。別のC1条件付きUnknown Summary+既知別probe fixtureではWorld H549と本人H549を維持し、承認後も通常guardはAccountingReviewRequired、head0、metadata0のまま。これは通信試験ではなく、実full-wire確認は後続の固定TLSで行う。

## 安全・未検証

新しいIPC/HTTP/OSキー利用はまだ追加していない。review DTOは有限量/IDs/接続・model名だけで、SOUL/Memory本文・理由・元気raw/capacityを返さない。grantはNative所有でClone/Debug/Deserialize不可。一般World guardは変更していない。新依存なし。Native計数/新R/一回dispatch・未知保留下の実Memory workflow・最終headの実HTTP検証は後続であり、現時点で復旧機能完成とはしない。

最新のMemory承認4件・Stamina再試行2件（固定TLS1件は通常ignored）・Native全targets Clippy・製品境界/資料218件/空白検査が成功。これは承認断面のみの局所確認で、最新全52 CIや製品切替の完了ではない。

## C3b断面2: 現在モデルでの再評価

R29〜R32 / ADR0020の有限復旧を継続。モデル改訂後のContinue拒否とReevaluate未対応のRed（InvalidInput）を確認し、停止中の明示承認で、旧jobをSupersededにして現在のNativeモデル・確定head・元の正常経験から新job/gen1を同一transactionで作る経路を追加した。元sources/確定headは保全する。再評価の既定上限は8生成、計数1032回、累積R=context limit×8。承認時点の通信/新予約は0のまま。

通常snapshot作成のguardは入口に残し、freeなsnapshot保存処理だけをtransaction内関数へ抽出した。一般World guardの例外や有料送信権は追加していない。承認grantのactivation対象は新jobへ結合し、同command再送はreceiptだけを返す。snapshot保存失敗の注入で旧jobの終了・新job・approvalが全てrollbackし、元sources/headを保持したまま同commandを承認し直せることを確認した（生成IDの再送ではない）。

記憶回帰19 passed / 0 failed / 2 ignored、Native全targets Clippy、製品境界/資料218件/空白検査が成功。障害試験の初回はfixture既存2実行を0と比較するテスト誤りで失敗し、既存件数との差分で検証するよう修正後に再確認した。新依存・実API・OSキー利用なし。有限実HTTP/Unknown限定workflow/製品切替は引き続き未完了。

## C3b断面3: 一度だけの起動と有限Native計数

R29〜R32 / ADR0020。未定義APIのRedから、承認のdurableな一回起動と終了記録を追加した。再起動/期限切れ/Signal失効では流用せず、終了しても起動枠を戻さない。通常活動のPaused/run intent0は維持する。Nativeでしか作れないjob/generation別bindingを計数draftへ付け、現在の設定・head・モデル/経路/資格metadata・承認session/5分期限・初期全期間World/本人H snapshotを照合する。通常Gatewayのcountはこのdraftを拒否し、専用countだけが承認別の有限metadata linkを消費する。

metadata linkはappend-only、同count/generationは一度だけ、他のrequestのreceipt/他job/終了済みscopeは拒否する。上限1024+承認生成数の判定を保存時に行う。最大数の端点までの実通信はまだ試験していない。計数専用draftは生成dispatchを拒否する。固定本文の完了済み計数だけを同じpayload/modelで再利用でき、新しい計数送信や生成権にはしない。

記憶回帰22 passed / 0 failed / 2 ignored、Native全targets Clippy、製品境界/資料218件/空白検査が成功。foreign receiptの初回は重複判定が先に働きAlreadySentとなったため、receiptの所有照合を先に行ってGateClosedで拒否するよう修正し再確認した。固定localhost TLSの専用試験1件/HTTP1回が成功し、旧UnknownのWorld H549/本人H549保持、通常guard閉鎖、同wire完了計数の再利用HTTP0を確認した。初回TLSビルドのArc所有権誤りはfixtureを解放してからcloseするよう修正した。

新依存なし。外部LLM/有料API/実キー/OS信頼設定変更なし。旧Unknown作成と既知probe精算は明記したC1条件付きfixtureで、実通信証拠は新Native計数HTTP1回。生成・復旧workflow/head確定はまだ未実装。現時点のlive判定は初期budget snapshot一致であり、後続の新予約/自身の既知精算を許す専用検証が必要。通常World guardに例外は追加していない。

## C3b断面4: 自身の既知消費と新ID Summary予約

R29〜R32 / ADR0020。自身の新holdまたは既知精算だけを承認snapshotへ逆算できる純判定を追加した。World/本人のhold/accounted/revisionをsingleton予約ごとに照合し、全期間の旧Unknown/元hold、本人capacity、他の消費、設定revision/期間を一致させる。新Unknownまたは未精算の既知usageでは停止する。通常World guardは変更せず、承認run/job/generation/5分期限と新実行別の正式linkだけに限定する。

承認jobのstart attempt、Nativeで再構成したSummary full-wire計数、metadata receipt照合、生成数/累積R上限、World+本人の同pool原子新予約、一回dispatchを追加した。累積Rは予約総量を使い、精算/送信前取消を追加枠へ戻さない。受信した候補は新Unknownでも保全するが、段階採用/head更新は未追加のまま。元head/raw sourcesと旧Hは保持する。Native Source/clock/経路/資格metadataと接続quarantineを従来同様に確認し、Tx/アプリmutexをHTTP待機へ持ち越さない。

自己レビューで時計再確認後の古い承認epochを試験し、OkとなるRedを確認。承認へclock epochを保存し、approval/activation/live/dispatchで時計再確認後の利用を拒否するよう修正した。共通metadataのepoch取得は同じSQLを共通化しただけで権限を拡張しない。

条件付き試験では旧World/本人H549を維持して新IDへR549を積み、既知40tokenの両口座精算後はlive検証成功、新UnknownではH計1098を保持し継続拒否、候補1/head0を確認。固定localhost TLSの追加1件はKnown/Unknownの2シナリオ・HTTP4回で同じ新予約/送信/精算/候補保全を確認した（旧Unknown/別probeのみC1条件付きfixture）。実LLM/有料API/OSキー/信頼設定変更なし。新依存なし。計数枠/生成枠の端点と全workflow/Driver結合は後続。

最新desktop全lib回帰229 passed / 0 failed / 23 ignored、Native全targets Clippy、製品境界/資料218件/空白検査が成功。全libの初回はlocalhost制限下で既存通信テスト9件が失敗（220 passed/23 ignored）。同sourceをlocalhost許可条件で再実行し成功した。初回の失敗ログを成功証拠へ含めない。最新全52 CI/製品G2切替/全C3b完了ではない。

## C3b断面5: 同じ有限プランナーで段階採用・head確定

R29〜R32 / ADR0020。専用runnerの未定義API Redから、既存の有限プランナーを一つの承認jobに対して直列実行するNative復旧runnerを追加した。通常cohortをprefixで資金付与する経路ではなく、停止中の別の有限操作である。MemoryBackendのworkflow portは既定で従来のguardを使い、復旧backendだけがNative所有のactive/G2/clockのborrow permitを渡す。Nativeのclockを更新し、job/generation/現在source/期限/epoch/全期間budgetを同一Tx内で再照合してattempt開始・既知候補の段階採用・最終head CASを行う。通常の空経験head確定にもresource guardを維持した。

段階採用とhead更新はlatest usageがKnownで全required account精算済みの場合だけ進む。通常活動のWorld guardは閉鎖したまま、未関連job/headを変更しない。通信待機中のTx/mutexを追加していない。直列network futureが戻った後は、独立した精算の不足分を再試行し、未claimの予約だけ取消し、Unknown Hと候補を保全してrunをFinishedにする。quotaを返還しない。

Fakeの全workflowでhead1/through1・別住人head0・旧World/本人H549・Paused/intent0を確認。中断4シナリオ（新Unknown、期限切れ、取消し、Energy receipt書込み障害）で候補1/staging0/head0・既知cost/旧H保持を確認した。片口座障害ではWorldを先に精算し、障害除去後のEnergy精算で費用を二重計上しない。新承認では既知候補だけを追加生成0回で後処理でき、Unknown候補は別ID/別予約/新生成を必要とすることも確認。

固定localhost TLSで計数5/生成1（HTTP6）から段階採用・head確定まで通過。旧保留549と通常guard閉鎖を確認した。最新の全resource固定TLS回帰9件/HTTP119が成功（C3a 6件/108 + C3b追加3件/11）。desktop lib232 passed / 0 failed / 24 ignored、Native全targets Clippy、製品境界/資料218件/台帳12件/空白検査が成功。新依存・実LLM/有料API/実キー/OS信頼設定変更なし。実モデル記憶品質ではなく固定TLSと条件付きFakeの証拠である。

単一Driverの停止中操作leaseへの接続、製品IPC/登録/公開DTO/必要UI/App/Power/Inspector切替は次の断面。最新全52 CIやC3b/IMP-043完了へ読み替えない。

## C3b-1断面6: 停止中の単一Driverへ接続

R29〜R32 / ADR0020。未実装APIのRedを確認し、review/approve/executeを同じ停止中leaseへ接続した。確認と承認では通信/新予約を行わず、Nativeのprepared/grantをactor内に保持する。同commandは同receiptで、再起動後はreceiptだけを返しgrantを再構築しない。別操作は同じleaseで競合し、power/credential変更/別reviewでは保管handleを破棄・失効させる。実行中は時計とnetwork sessionをjoinまで保持し、結果の精算後にcare/管理境界を適用する。

Driverの時計を二度読みした場合の秒境界を試験し、StaleBudgetSnapshotとなるRedを確認。確認/承認/起動では直前にactorが観測した一つのreadingを使い、Native送信では引き続き各gateway境界で更新するよう修正した。確認/承認それぞれ時計一回・通信0を確認。

Nativeの計数用記録1024とSummary用記録1を実際に作り、計1025の端点、追加計測拒否/重複link拒否/終了後失効、metadata claim0/新生成予約0を確認した。これは条件付き保存試験で、1025回の実通信ではない。別の大きい元経験fixtureでは上限1生成で停止し、累積Rが提示上限以下、staging1/head0・旧H549を保つことを確認した。

追加固定localhost TLS1件/HTTP6で、復旧中に共通leaseと時計を保持し、別reviewを拒否、careを2名分受理しても処理中は適用せず、既知消費とhead確定後だけ適用することを確認。World/本人の旧H549は維持し、再適用で二重回復しない。OS watcherと実OSキーを含む全体経路ではなく、固定network fixtureと同じNative runnerの証拠である。

現在の局所結果は上記と各断面の記録まで。最新headの全52 CI/自己レビュー/通常merge/main回帰/cleanupは未完了。依頼3節による細分化を[計画](../../development/ENERGY_WORLD_TOKENS_PLAN.md)へ反映し、PR43をC3b-1として区切る。製品入口の登録・公開DTO/UI・App/Power/Inspector切替はC3b-2で継続し、C4/C5も残す。C3全体/IMP-031・043を完了とはしない。新依存・外部LLM/有料API/実キー利用なし。

## C3b-1統合とmain回帰

[PR43](https://github.com/mikoto2000/Mederium/pull/43)を検証済みhead56ac30bad28b79adb4398a0de750ed1d2343c188指定で通常merge2a74927c5d739bdca8c4823908b48daecf50c516した。標準52項目を最新headで新規実行し全成功、流用0。Rust688 passed / 0 failed / 25 ignored、UI80、固定resource TLS10件/125 HTTP。normal/DEVのDebug・Release、registry/資格namespace/profile/read-only Inspector/ブラウザー境界/Clippy/資料・台帳を含む。全52ログのSHA256とmain回帰2ログのSHA256は[manifest](CI_RESULTS.json)。

検証headとmerge後mainのtreeはともに0fe8156b3d88e11c47fb2f516098cddf4a21afb8。mainでRust688/0/25 ignored、UI80/0、製品境界/資料/台帳12/ambient4が成功した。上の各断面は当時の局所証拠として保持し、この節を現在の統合状況とする。

自己レビューは同一担当によるもので第三者レビューではない。GitHubのreview/thread/commentは0件、hosted Documentation/Product Foundation workflowはdisabled_manuallyでheadの実行なし。READMEのローカルCI・自己レビュー代替方針に従った。時計二重観測はRed→Greenで修正済み。新依存・実LLM/有料APIなし。G2の実OS vaultとBearerの全経路・実モデル品質・実tokenizer精度は未検証で、実API許可へ読み替えない。

登録時一回評価・公開DTO/必要UI・App/Power/読み取り専用Inspectorの原子的切替はC3b-2、表示/usage/CSV/alert/旧撤去はC4、診断/500正常Fakeターン/性能比較/有限実Alpha計画はC5。C3全体/IMP-031・043は採用/実装中を維持する。記録追補を通常mergeしmain資料回帰・専用worktree/ローカルbranchの安全なcleanup後、次の専用worktreeで続ける。
