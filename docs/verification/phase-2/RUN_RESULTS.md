# Phase 2 実行記録（作業中）

base: `4abea33`、専用branch `codex/phase-2-turn-driver`。実LLM/実キー/有料APIは使用しない。

## 現在の結果

Windows x64の固定mock連続観察・S3 4case・通常終了/再起動の経路を確認。実LLM/実キーは閉鎖のままで、Alphaは未完成。ローカル回帰は通常64 PASS/3 ignored、GUI-feature66 PASS/3 ignored、UI7 tests、Clippy/build/format/文書/境界検査PASS。実S3の4 PASSはignored試験を個別に明示実行した結果として分けて扱う。

[PR #6](https://github.com/mikoto2000/Mederium/pull/6)のmanifest修正head `7564422fd02e8911e0707861fdf5691a4c1a3968`では、[Windows製品CI](https://github.com/mikoto2000/Mederium/actions/runs/46134250298)と[文書CI](https://github.com/mikoto2000/Mederium/actions/runs/46134250296)がともに成功。最終の連続mock接続と実画面記録を含むheadのCI・merge・merge後確認は別途追跡する。以下は実装順の履歴で、過去の「未実施」を現在の結果へ読み替えない。

## 最初のRed→Green

`cargo test -p mederium-domain --test turn_control --offline`は未実装の`turn` module不在で失敗。純粋なScheduler/参加抽選/発話者選定を実装して8 PASS。

- 180秒、600秒推論中の重複拒否、完了後一回だけ開始、短いturnの残り待機。
- 沈黙継続、pause後の編集で自動再開しない、active中のpause/stop優先。
- BudgetWaitingの意図/guard条件、全退出、sleep/復旧の明示開始。
- 時計巻戻り・加算overflowで新規送信禁止。
- 判断後energyで重みを計算。100で割って切り捨てず正の小重量を保持し、agent ID順で応答到着順に依存しない。候補重複/値域拒否、ゼロ重みは沈黙。

この段階は純粋ルールのみ。native actor/DB/実OS sleep/UIは未検証・未実装であり、G2達成や自動連続実行解放を意味しない。

`cargo test -p mederium-engine --test turn_machine --offline`: `turn` module不在のRedを確認後、凍結snapshot・本人投影・判断結果確定・一回の抽選/一回の生成を実装して6 PASS。応答到着順反転、他者SOUL/経験sentinel、判断/生成失敗と沈黙の区別、budget0、interrupt後の生成禁止を確認。技術失敗から本人の理由を生成しない。

Phase 1の終了確認: [PR #5](https://github.com/mikoto2000/Mederium/pull/5)は通常merge `4abea33`。同commitのWindows製品CI・P0回帰・文書CIと、local mainのRust/React/format/build/文書/境界検査がPASS。専用worktreeとlocal branchは削除済み。G1/G2残条件は維持する。

SQLiteターン保存: 未実装methodのRedを確認。テーマ/入退出の公開待ち、実turn開始、公開経験/本人経験、確定結果を実装。最初は「LLM executionなしの途中turn」を初回扱いでStoppedへ復元する1件が失敗し、turn履歴も検査するよう修正後、統合3 PASS。terminal commitの同結果冪等/異結果拒否、重複ID/重複active turn拒否、在席budget0の公開経験、不在者へ経験を渡さないことを確認。

追加のDB trigger障害試験1 PASS: 私的判断eventを挿入した後の公開event保存で失敗させ、本人経験・公開・turn終端のすべてがrollbackされる。先に確定した公開待ち移送は保全される。P2/P3の直近本人経験は最大100経験turnへ有限に限定する暫定経路で、P4のactive memory/圧縮範囲にはまだ対応しない。

設定の永続FIFO: 未実装Change/queueのRedを確認し、5種類の設定変更についてaccepted/applied revision・preview・command結果を保存。最初はpendingだけがあるDBを初回起動扱いする1件が失敗し、pending履歴も復旧条件へ追加後、queue統合4 PASS/既存configuration4 PASS。active turn中の受理と適用禁止、再open後Pausedでの適用、同ID同内容の冪等/別内容拒否、対象別競合、失敗chainと無関係targetの続行、明示rebaseでrevision1→4を確認。SQLは閉じた列挙から選ぶ静的文字列とbindだけとし、任意SQLを受け付けない。キー登録はdurable payloadに含めない。

間隔編集は`set_interval`不在のRed→Green後、Scheduler9 PASS。active中の編集を拒否し、適用後の待機はmax(前開始+新間隔,前完了)、Pausedは再開しない。Clippy全target（desktop-shellなし）はPASS。native command/UIはまだPhase 1のままで、これらの内部経路は未接続。

参加/退出/テーマ/モック補充はChange variant不在のRed→Green。管理境界だけで適用し、公開は実turnまで待つ。初回の明示参加はmock専用口座へ100回を付与し、退出/再参加では増やさない。補充は正の有限deltaで、基本容量/保留を変更しない。誤ったagent IDが境界全体をStorageエラーにするRedを追加し、当該操作だけRejectedにする修正後、management6/turn_storage3 PASS。

乱数portは失敗を返せる型へ変更。範囲抽選の未実装/型不一致Redを確認後、rejection samplingを追加して1 PASS。範囲0・OS失敗・偏りを生む値の棄却・故障源の有限128回打切り・bound1を検証。固定値やUUIDへ自動fallbackしない。

native driver: Driver/Control不在のRed→Greenで、明示モック1turn、公開直後のテーマを含む本人context、100→98の回数精算、同Step IDの再生抑止、推論待機中のpause受理と次送信禁止の2 PASS。追加の準備失敗/全判断不正は2 FAILEDを確認し、実行例外でError/intent=false・未完turn終端化、全判断不正はPaused、結果本文とValid/Invalidの原子的保存へ修正して4 PASS。予約とturn/execution参照も同transactionで記録し、失敗時はそのturnに属する未送信だけ解放、送信意図ありはUnknownを保つ。

このdriverは現時点でheadless試験のみ。実Tauri shell/Windows power callback/連続実行/UIは未接続。テストのcontinuous gate注入はRust cfg(test)内だけで、製品IPCは追加していない。実キー・実LLMは0回のまま。

driver追加後の`cargo test --workspace --offline --locked`: 53 PASS/OS dummy1 ignored、Clippy workspace全target `-D warnings`: PASS。P1の会計/プロセス終了/排他/設定/Fake Gatewayも回帰成功。実Windows power通知の登録はまだなく、headlessの成功をG2達成としない。

観察パネル単体: module不在のRed→Green。モック/固定応答の明示、有限残数・元気、backendから渡された操作可否、沈黙、テーマ公開待ち、発話HTMLのescapeをSSRで確認。npm4 tests/format/build PASS。timelineは閲覧位置が末尾の場合だけ追従する。まだAppへimportしておらず、実画面の動作確認とは区別する。

合成power通知2件は最初2 FAILED（sleep後の未公開発話の採用、明示再開へ旧deadlineが再適用）を確認。ターン開始時epochと公開transaction直前を照合して未公開提案をInterruptedへ変更し、明示開始は旧runの待機履歴を切るよう修正後、driver6/Scheduler10 PASS、Clippy PASS。判明済みの利用実績と結果artifactは保持し、取消後のUnknownを保持したまま、新しい明示Stepだけが新IDで動く。これらは注入試験であり、実OS sleep/commit通知の証明ではない。公開transactionを先に開始した場合のatomic完了と、その後の自動再開禁止も実機確認を残す。

UI platform adapter: 注入invokeを使わない旧実装のRedを確認後、業務commandだけを呼ぶDI・accepted/applied両revision・操作ごとの新command ID・リトライなしを実装。古いsnapshotの遅延完了が新しいrevision cacheを巻き戻さない試験も追加し、npm6 tests PASS。注入は通常のコンストラクター引数で、製品へテストIPC commandを追加していない。Rust側の新command/DTO接続はこの時点では未完了。

操作可否DTO/lock寿命はAPI不在のRed→Green。実commandと同じplan関数からallowedControlsを作り、production用constructorはdatastore lockを要求し最後のDriver参照まで保持する。追加の新規設定拒否はediting側だけ4人格になるRedを確認し、未作成targetの有効previewをNoneにして解消。停止commandの保存失敗でdispatch許可が残るRedも確認し、保存障害時はError/新規送信禁止とする。最新native library16 PASS/OS dummy1 ignored、management6 PASS、Clippy PASS。

Appに観察パネル・参加/退出/補充・theme・pollingと最新snapshot優先を接続。未接続AppのRed、および不明hold表示不在のRedを確認後、UI7 tests/format/build PASS。残数・付与・消費・保留・不明はnative値だけを表示し、Reactで予算/抽選を再計算しない。Tauri側handler/Windows adapterの接続と実画面試験はまだ残る。

`powercfg /a`の読取だけを実施し、現在のWindowsはS3利用可、S0/休止は不可と確認。電源設定は変更せず、スリープ操作は未実施。


Windows adapter接続前の追加確認: SystemClockは起動後単調時刻と会計UTCを分離し、UTC変換失敗はError。SystemRandomはBCryptGenRandomだけを使い、失敗時の疑似乱数fallbackなし。Windows実clock/RNGの明示ignored smokeを実行してPASS（乱数値は保存しない）。power messageの分類はRed→Green 1 PASSで、focus/show/電池変更をsleepと取り違えない。これは実HWND登録や実sleepの試験ではない。

固定Mock adapterとclose中断: headless driver12 PASS。mock口座の送信意図と予約を照合し、5秒の固定待機中もpause/stop/power/closeを受理する。closeは新dispatchを禁止し、未判明usageは保持する。OS実sleepは未実施、連続実行gateは閉鎖のまま。

実command registry: simulation_controlの未登録でFAILEDを確認後、全13業務commandと静的permissionを接続。最初のコンパイルで読み取りeligibilityが非Syncな乱数源を含むState全体をawait越しに借用していたためSendエラーとなり、必要なSqliteStore参照だけへ限定して修正。MockRuntime 1 PASSでsample/参加/theme/有限補充/Step/Stopを呼び、連続StartのGateClosed、実キーGateClosed、getter/report/shell/remote origin拒否と操作後snapshotへのdummy非混入を確認。これは実WebView/release検証とは区別する。

この時点のUI7 tests/format/build、docs85 files、製品境界13 permission、git diff whitespaceはPASS。新しいWindows power subscriptionとnative workerは実画面での確認を残す。SQLite migration4〜6は初回Phase2実画面openまで未適用であり、適用後は既存migration SQLを編集しない。

ネイティブ接続後の全workspace回帰（desktop-shell/custom-protocol/tauri-test featuresあり、locked/offline）は64 PASS・明示OS試験2 ignored。送信後の実process終了、別process排他、原子予約/口座別精算、設定復旧、管理FIFO、公開rollback、Scheduler/TurnMachine/情報境界まで回帰成功。明示OS clock/RNG smokeの個別PASSと、通常回帰でignoredであることは分けて数える。

Windows実画面の初回起動に成功。Phase1のサンプル世界/場/3人格と保存済み接続先を保持してschema4〜6を適用した。以後、適用済みmigration SQLは変更しない。起動時Paused/turn0、連続Start/Resumeと未参加Stepのdisabledを確認。実画面でアリス・ルナを明示参加させ、各100回付与/消費0/保留0。テーマ入力だけでは履歴を公開せずturn0を維持し、明示Stepでturn1の参加2件とテーマ1件を公開すること、判断/発話の活動表示と有限残数/保留表示を確認。実OS sleepとrelease実WebView検証とは区別する。

実画面のturn1はテーマ・参加2件とルナの発話1件、終了後Paused。アリス残99/消費1、ルナ残98/消費2、hold0。明示Stepのturn2でpauseをクリック後、Paused/turn2・アリス残98/消費2・ルナ残96/消費4・hold0を確認。UI操作の遅延があるため、停止クリックと各送信開始の厳密な順序は注入試験と混同しない。通常closeでwindow消失を確認し、再起動後もPaused/turn2/同履歴・同予算で自動進行なし。

公開境界のpower競合: checked method不在のRedをClippyで確認した後、BEGIN IMMEDIATEを取得してからepochを検査するよう変更。DB connection取得待ちの間にepochを変える試験は1 PASS。未公開候補はInterruptedとなり、発話/沈黙を追加せず、公開済み参加と本人の判断を保持する。既終端のreceiptは変更しない。最初のClippyではdemoの剰余判定も指摘され、is_multiple_ofへ修正した。最新Clippyの再検査を残す。

手動Windows power試験のignored harnessを追加。実HWND/実power adapterと一時ファイルSQLiteだけを使い、idle/preparing/inference/commitの1caseを選び、READY後の人間のS3操作を待つ。人工のpower message/スリープAPI/製品test IPC/外部送信は追加しない。native libraryは21 PASS/3 ignored（harness含む）まで確認。実S3各caseはまだ0回で、G2は閉鎖を維持する。

checked commit/hardware harnessを含む最新treeのworkspace全target Clippy（desktop-shell/custom-protocol/tauri-test、locked/offline、-D warnings）はPASS。文書87 files/製品13 permission/format/whitespaceもPASS。全workspace回帰を再実行中。


実Windows S3の1/4 idleをcommit `1ffd62840c9ddf7d18d4b8fa8ef921f1c4bc13f9`で実施。依頼者が手動スリープ・復帰・ロック解除し、実native callbackのSuspend/Resume双方を確認して1 PASS（83.47秒）。復帰Paused/intent=false、追加tick3回で新turn/新送信なし。人工power message・OSスリープAPI・LLM通信は0。preparing/inference/commitはまだ未判定。

最新全workspace回帰の再実行は、実画面確認で起動したmederium.exeを閉じ忘れ、Windowsが実行ファイル上書きを拒否してビルド失敗。製品コードのテストFAILとは区別するが、成功扱いにしない。通常closeとwindow消失を確認し、全体回帰を改めて実行する。

PR #6のhead `1ffd628`の初回Windows CIは通常（desktop-shellなし）テストの起動時にSTATUS_ENTRYPOINT_NOT_FOUNDで失敗。新しいpower adapterのCommon Controls参照に対し、GUI feature以外のtest exeへmanifestをまだ付けていなかった。GUI feature回帰だけでは検出できず、normal feature経路の検証漏れを修正する。G2の手動試験はmanifest付きGUI-feature test exeで別に記録し、CI成功とは混同しない。


実S3残り3caseも同じhead `1ffd628`で各1 PASS。preparing 48.41秒、inference 46.32秒、commit 84.47秒。各READYを実window titleで確認し、依頼者が手動スリープ・復帰・ロック解除、返信で完了確認。人工通知・OS設定変更・自動sleep・実LLMなし。

- preparing: 準備中のDB取得待ちで通知後、新turn/LLM呼出し0。
- inference: 永続送信意図後のmock待機からInterrupted、未確定1枠をUnknownとして保持・消費確定0、同ID再送0。
- commit: 実SQLiteの公開write境界取得待ちで通知後、未公開候補をInterruptedへ変更、発話非公開・新dispatch0。ディスクcommit命令の最中を人手で狙った試験ではなく、atomic rollback試験と組み合わせて評価する。

対象OS表示はMicrosoft Windows 10.0.26300、x64/S3。全case復帰Paused/intent=false、新tick3回で追加送信なし。一意の一時fixtureだけを後片付けした。実ユーザーappdataの履歴は保持。G2の実OS部分4caseは確認済みだが、CI修正・再回帰・native連続mock経路を確認してから製品の連続実行flagを解放する。

CIのheadless entrypoint failureを受け、Common Controls v6 manifestのlink指定をdesktop-shell条件からWindows条件へ移動。既存のGUI manifest/権限を弱めず、通常テストexeにも同じmanifestを適用する。

manifest修正後の通常feature `cargo test --workspace --locked --offline` は64 PASS/3 ignored。headless test exeが正常起動し、会計/実process終了/排他/管理queue/公開/Scheduler/情報境界まで成功した。GUI featureの全体回帰とCIは次のheadで確認する。

連続mockの起動接続: enable method不在のRedを確認後、Windows x64のnative setupでpower登録成功後・worker起動前だけcapabilityを有効にする経路を追加。通常のDriver/MockRuntimeはclosedのまま。追加試験は有効化自体でrun_intent/turn番号/dispatchが変わらないことを確認し、native library22 PASS/3 ignored。最新GUI-feature全workspaceは66 PASS/3 ignored、全target ClippyもPASS。実LLM/資格情報のflagはfalseのまま。native連続観察UIの検証を残す。


連続mockの実画面: test bridgeを含まないdesktop-shell/custom-protocolビルドPASS後に起動。初期Paused/turn2/再開enabledのままで自動実行なし。世界名・Markdown・記憶100/20%を保ったまま間隔を180→1秒へ一時変更してnative save成功。明示Resumeだけでturn3、続いて自動のturn4へ進むこと、最大1発話/turn、native値による残数/活動/保留を確認。Pause要求時にPausingを表示し、turn5/Pausedで停止した。turn5に発話/沈黙を捏造せず、アリス残95/消費5、ルナ残92/消費8、保留/不明0を確認。1秒設定を180秒へ復元保存し、通常close→再起動Paused/turn5/同履歴/同残数、世界設定180秒/記憶100/20%の永続化を実画面で再確認。再度通常closeしwindow消失を確認した。実LLM/有料API/実キーは使用していない。

この結果に基づき、G2のWindows x64/S3・固定mock連続実行の範囲を確認済みとする。電源通知登録成功後だけnative capabilityを開き、起動/復旧だけではrun_intentを立てない。G1（release秘密/IPC全行列）、G3（実HTTP/全scope・全会計）、G4（記憶圧縮）、G5/G6は引き続き別条件。Phase 3/4・Playable/Memory Alphaの完成は主張しない。最新PR headのCI、merge、merge後確認を終えるまでPhase 2のGit運用は未完了。
