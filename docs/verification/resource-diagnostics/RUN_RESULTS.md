# C5: DEV診断・長時間・性能・有限Alpha計画

base main `cfbe627ed0e58dc8f672f5bed82c05f5be180030`。R29〜32/AC77〜94・IMP-043/006/007/026/031・ADR0020。C4のPR57は全48CIとmain回帰/通常cleanupまで完了し、本worktreeの最初の文書追補で正本へ記録する。

## 実装と受け入れの範囲

- diagnostic-dev限定で現在のApplication/ResourceDriver/通常画面を使う。独立identifier dev.mederium.simulation、DB/cache/lock/OSキーを通常版・read-only Memory InspectorからDebug/Releaseとも分離する。
- 型付きDEV JSONLへ検証済み持続力理由、元気/回復/行動種別/本人疲労、判断省略/意思/欲求/実抽選値、用途別usage/世界予約精算/Unknown/休眠再開safe codeを記録する。通常buildに型・writer・診断入口を含めず、profileは従来のmetadata-only。
- 有限queue256/record16KiB/file8MiB×4、nonblocking/drop/sequence/開始終了/静的警告。ログ故障でcommitや送信可否を変更しない。追加LLM・GameClock・GameRNG消費なし、prompt/生応答/Memory/資格情報/URL/生errorなし。
- 現在のNative cycleと実count/parser/ledger/turn/Memoryを通す決定的Fakeで最低500正常commitを検証。SQL seed/管理/失敗/休眠step/旧Alpha/stub Completedは正常ターンへ数えない。5持続力・3活気・活動/休息/他者効果/care/不在/全員元気不足/世界cap/Unknown復旧/Memory/モデル変更/reopenを扱う。
- trace/profile有無・欠損故障で意味結果/会計/LLM/RNG不変を確認する。Phase Aと可能な限り同条件のDebug/Release比較を、他CIやbuildと並行せず実測し、比較条件の差と実LLM未検証を明記する。
- 実APIを送信しない有限Alpha評価計画を作る。固定モデル/能力/料金/計数料金/期限/人数/回数/出力/tokenと見積金額/Unknown停止/自動再送なしを明示し、実行は別途明示許可を要する。product token capを料金保証にしない。

## C5開始時の状態（履歴）

この文書追補時点ではC5製品コード・500正常turn・性能計測・全CI/PR統合は未着手。新規依存0、実API/LLM0。IMP-043/031は採用/実装中、IMP-026は採用/一部実装済みを維持する。IMP-006/007の既存残作業全体を今回の限定診断だけで完了扱いしない。


## 診断ビルドの保存先分離

[PR58](https://github.com/mikoto2000/Mederium/pull/58)。feature/configがないRed2件を確認し、diagnostic-dev（app-shellを使用）とmederium-diagnostic-dev入口を追加した。入口は既存Application::runを呼び、通常と同じfrontend/commands/CSPを使う。固定identifier dev.mederium.simulation、DEVと分かるタイトルで、実行時の任意ビルド選択はない。既存Memory Inspectorとの同時buildは既存app-shell/Inspector compile_errorで拒否する。

Debugはdev.mederium.simulation/worktrees/<build ID>、Releaseは固定identifierのapp領域を使う。OSキーはMederium.Simulation.Generation2（DebugはWorktree ID付き）で、通常/Inspector/旧世代の値を読まない。既存ファイルやキーの移行/コピー/削除は行わない。

構造2件と実Tauri contextのDB/config/local/cache/log分離1件、実registry4件、OSキーストアnamespace定数1件が成功した。既存の通常identifier固定テストは診断feature時だけ別の固定値を検証し、通常版の期待値は維持する。通常に戻したregistry3件・起動契約3件も成功し、全診断targetのNative Clippyは警告0。npm公式registryでのci/buildも成功した。通常registry/保存先を診断版へ流用する不足を実検証で見逃していない。

これは分離基盤までの実装で、writer/診断観測/500正常turn/Release全検証/性能/全CIと統合は継続中。現時点で診断ログ完成や依頼全体完了とは扱わない。新規依存0、実API/LLM0。


## 有限writerと通常profileの分離

診断module不足のRedから初期writer3件をGreenにした。process-global sinkを使わず、各G2 ledgerに起動時固定の弱参照を接続する。異なるstoreはprivate観測を組み立てず、logger終了後もstoreを開いたまま終了できる。run IDは既存Driverのoperation_sessionを再利用し、追加GameClock/RNGを呼ばない。DEV起動は診断を既定有効、MEDERIUM_DIAGNOSTIC_TRACE=0で当該起動だけ無効にできる。通常版にはこの変数・型・writerをコンパイルしない。

型はUUID・固定lifecycle enum等の閉じた観測だけで、generic JSON/message APIを設けない。現時点では開始/終了/DB保存済みlifecycleを接続しただけで、持続力・元気・用途別usage・抽選・Memory等の観測は後続。既存profileのrotation/file write/flushだけをsealed record型の共有処理へ抽出し、profileのOperation/metadata Record/emit本文の一致と、診断/通常それぞれ既存profile7件成功を確認した。normal profileへDEV payloadを追加していない。

並行producerが番号取得後に中断されるとfileが1,3,2になるRedを決定的に確認し、単一workerが実際の書込順でsequenceを割り当てる方式へ修正した。観測を組み立てられない場合の欠損0/complete=trueもRedを確認し、欠損をカウントしてfalseへ修正した。時計参照を得られない場合は0を合成せず診断を無効化する。失敗を業務エラーへ戻さない。

診断関連12件（実context1件を含む）と全診断target Clippyが成功。queue1を決定的に満杯にしてproducerが2秒以内に待機せず終了し、3欠損が正確に終了記録へ出ること、固定2slot/各512bytesのrotationでJSON行を壊さずprefix欠損を検出できること、record上限の失敗で偽のrunEndを出さないこと、起動時の既存ファイル保全、二重writer拒否、store間分離/終了後の非組立を確認した。record上限試験の静的MederiumDiagnosticWriteFailedは意図した故障出力。実API/LLM0、新規依存0、schema変更0。

runEnd.completeはworkerのdrain/既知欠損の状態で、全期間の保持保証ではない。固定ringの古いprefixは置換されるため、分析時には開始記録・sequence・欠損counter・末尾JSON/終了を合わせて完全性を判定する。長時間Nativeの診断不変性・500正常turn・性能・Release全検証・標準全CI/統合は未完了。


## 実行経路を通すFakeの生I/O差替え

RawWireがないRedを先に確認し、PinnedTransport/ResourceGatewayへcfg(test)だけのraw wire callbackを追加した。経路の再観測・承認照合と資格情報authorizationを通過してからI/Oだけを差し替え、同じheader observer・status/redirect/body上限・応答parser・credential echo除外・usage/台帳/持続力確定を使う。製品にFake選択enum/環境変数/実行入口を追加しない。共通の最終応答/秘密echo/usage保持本文は移動前と完全一致を確認した。

入力count37と持続力応答3を生JSONで返し、Native count/予約549/実測usage40/World精算40/Assessed容量100000、generation claim1/metadata claim1を確認した。実HTTPは0。SQLで成功結果を作らず、ResourceResult/Completedを返すstubでもない。ただしこれは持続力評価1件で、C5の正常500turnへ数えない。

差替え後の実固定localhost TLS12件全てと、全Native/proof/diagnostic targets Clippyが成功。実際のpeer/redirect/timeout/取消/credential echo/Unknown/Memory/承認新IDの保護を保持する。未知の実API/有料LLM呼出しは行わず、以後この試験境界で現在のDriver/cycle/Memory/turnを通して長時間ケースと診断不変性を検証する。


## 現在のNative cycleと新しい持続力観測

test-only backendは実際のResourceDriverの排他/停止作業、run_cycle_with_gateway、Memory準備、個別判断、精算、正常commitを呼ぶ。生wireだけを差し替えて、実際の正常沈黙1件と初期持続力評価1件、生成2/metadata2、追加RNG0を確認した後、stamina診断欠落のRedを確認した。正常結果を返すstubやSQLでの正常turn生成は使っていない。

共通のcredential echo除外と持続力構造検証を通った新しい応答だけから、永続化されたlevel/capacityに一致する理由を型付きで記録するよう接続した。同じexecute_staminaを使う明示新ID再試行にも適用される。URL/認証/不透明tokenらしい理由や制御文字は全体を省略して固定状態を記録し、理由の省略で持続力確定・費用・通信可否を変えない。過去理由をDBから読み直して新しい理由として出さず、履歴はreason=null/historicalとする。正規表現だけで秘密を保証せず、既存Native echo検査を前提とする。

持続力関連9件/明示TLS2件ignoredと全Native/proof/diagnostic Clippyが成功した。新規依存0、実API/LLM0。この1正常turnは実行経路の局所確認で、500正常turnの長時間検証が終わったとは扱わない。元気/抽選/usage/回復/Memory/care/休眠理由の観測、長時間・不変性・性能・最終CIは引き続き実装する。


## Nativeターンの元気・抽選・精算・回復観測

実Native cycleでresidentStart欠落のRedを確認後、予約確定後の元気/容量/定性的疲労/判断選択、検証済み判断の意思/欲求/行動種別、既存の抽選重み/実draw/仮当選者を接続した。total=0ではdraw=nullでRNGを呼ばない。reason・行動本文・SOUL・MEMORYはこの経路で出力しない。抽選者を公開発話として数えるにはturnEndのspoken確定を必要とする。

usageは用途・scope・UUID・予約上限・根拠・通信/結果/usage・版・数字とその根拠・World/Energyのhold/accounted/精算版/超過だけを、各コミットの後に任意の読み取りで観測する。Unknown/nullを0へ置換しない。確認後訂正はProviderStatement/VerifiedAdapterRecountという元の出所を保持する。読み取り失敗は診断欠損へ落とし業務結果へ戻さない。通常ビルドでは観測queryをコンパイルしない。

turnEndは実際のterminal commit後に出し、回復はimmutable receiptのbefore/after/own/other requested/appliedを読み取る。ユーザーcareも確定receipt/適格・除外対象から取得し、不在も除外しない。休眠はstateから予算不足と推測せず、Driverの実際の原因分岐を固定codeで区別する。

正常沈黙1件の実テストで開始100000/held0、判断実usage40、回復前99960/後100000/適用40、抽選total0/draw=nullを確認した。追加生成/RNGは従前の2/0のまま。全Native/proof/diagnostic target Clippyは成功。500正常turn・fault不変性・性能・全CIは後続で、未実施を完了扱いしない。


## 実Native 500正常ターン（初回局所検証）

[集計](LONG_RUN.json)。現行Driver/cycle、同じcount/generation/parse/予約/独立精算/Memory/正常commitを通し、生I/Oだけを決定的Fakeにした。正常turnやusage/回復/MemoryをSQLでseedしていない。永続SQLite、5住人を5段階の実評価経路で確定（3在席/2不在）、input20000/output3/context32768、活気3段階、20turnのMemory閾値。250正常turn後に実storeをclose/reopenし、新しいDriverが停止状態であることと持続力再評価なしを確認して明示開始した。プロセス強制終了の試験と呼ばない（現行の5段階kill保全はC4b-5に別証拠）。

984.91秒で正常500（spoken52/silent448）、全員E不足の正常無推論256、判断443/省略1057、summary323、初期持続力5、生成823、metadata3274、実RNG word52、定性的疲労入力289。全scopeの生成usageは823×20003=16462469、World held0。metadataを生成tokenに算入せず、無料APIと仮定もしない。実HTTP/有料APIは0。

欠損0・開始/連続sequence/正常runEndを含む2runから、正常500/回復receipt1500/care receipt50を照合した。本人・他者maintenance、REST/NORMAL、cap clamp、care同じcommandのreplay、2不在住人の適格も確認。最初の全員不足後に実判断が再開したことをturn番号で照合し、現在値から補完していない。診断分析は11件成功（途中切れ/rotation prefix/欠番/重複/Unknown/最新版/仮当選と公開確定/UTF8不正/秘密原文非出力）。

高いFake入力を使う故障・回復シナリオであり、実LLMの自然さ・価格・実速度の結論に使わない。実行中のraw診断と全ログは共有workflow領域に保持する。初回Fixtureの存在しないmethod参照はコンパイルで検出して既存revision契約へ修正した。sandbox TempのPython書込制限は製品失敗と分け、同じ11件を通常権限環境で確認した。最終CI、不変性、失敗ターン終端Eの追加検証、性能、merge/main/cleanupは引き続き未完了。


## 診断障害の不変性・失敗終端・モデル/期間の統合

実Nativeの既知費用付き不正判断とUnknownを実行し、正常な経験行を持たない失敗ターンのresidentEnd欠落をRedで確認した。終了元気の読取り元を正常経験行から当該ActiveTurnの凍結参加者へ直し、保存済み費用/heldと現在の行動種別を観測する。既知失敗はraw99960/hold0、Unknownはraw100000/hold549で、いずれも回復receipt0・追加RNG0。Unknownの再開始も送信前に拒否する。観測列のdecode不正もtry_getで欠損へ落とし業務panicへしない。

診断OFF/ON/実workerのrecord上限書込失敗について各36正常turn、5評価/3在席/2不在、Memory/疲労/careを含め、公開履歴・各turn outcome・E/usage/World・Memory head/本文・現在行動・実RNG全word・GameClock読取り回数が完全一致した。書込失敗は静的警告と不完全ログだけになり、シミュレーションを失敗させない。故障注入境界はcfg(test)で製品の選択肢にならない。

別の実NativeシナリオではEを消費した状態で固定モデルrevisionを変更し、古い能力契約を拒否して再確認後もE/容量/評価/World periodと利用実績を維持すること、Stamina生成が1件のままであることを確認。World残1で追加生成なしのDormant、無変更の再pollでmetadataも増えないこと、Manual期間更新後に既存intentで正常発話、明示停止後の更新では再開しないことを確認した。管理試験の期待revision誤指定は製品のConflictで検出して修正し、その後、再開理由の欠落を意図したRedで確認。実際のDormant→Running再検討分岐へ固定readinessReconsideredを追加し、通常完了はnormalCycleCompletedと区別した。

上記current Native4件と全Native/proof/diagnostic Clippyが成功。診断関連8件/isolated helper1件ignoredも成功し、起動時既定ON・0で無効・既存file保全・stderr pipeの読み手を閉じても起動成功を実subprocessで確認した。失敗/Unknown/休眠/管理stepを500正常turnへ加算していない。実API/LLM0。最終CI/性能/merge/main/cleanupは継続中。


## 実Native資格情報echoと診断理由の除外

Windowsの今回専用UUID接続/新規profile/所有ダミーOSキーを使い、通常の理由ポリシーなら許可される短い理由を意図的に応答へ含めた。実際のSource/credential authorization後のraw Fake応答を共通transportへ通すと、credential echo検査が本文を除去し、持続力はPending/E未生成、診断reason=null/notAssessedとなる。既知usage40/World精算40/hold0を保持し、追加生成は1件だけ。理由の一般検査だけへ秘密除外を依存しないことを、同じ候補の非送信projectionと実送信経路の違いで確認した。

test-onlyの所有キーはDriverの保存/削除を通し、削除後に読めないことを確認。途中assert失敗にも専用IDだけを除去するRAIIを用意し、キー値をログやfixtureファイルへ書かない。既存profileの接続所属を変えようとしたFixtureは製品のConflictで拒否されたため、既存Native TLS試験と同じ新規profile登録へ直した。製品の所属保護は緩和していない。実HTTP/有料API0、Native試験と全target Clippy成功。


## 現行Nativeの性能計測境界と精算receipt

実Nativeの回復span欠落と、精算delta/released欠落を別のRuntime Redで確認。既存profileの固定operationへenergySettle/energyRecoveryを追加し、現行turnCommitも相関turn ID付きで計測する。回復計算・SQL本文は9a1d825時点と完全一致（hash証拠はworkflow領域）で、既存の確定行動updateを借用入力として渡す。抽出時の入力渡し漏れはコンパイルで検出して修正した。処理順・予約/精算・回復ルールを変更しない。

World/Energy/ConnectionTestの版付き精算receiptからdelta/released、元気のdiscarded credit、probeの独立hold/accounted/精算版/超過を任意の読取りへ追加。通常profileは処理名・ID・時間だけを維持し、これらの内部量はDEV診断だけ。既知費用40の実ターンで両口座delta40/released549/破棄credit0を確認した。Unknown/nullを0で補わず、snapshotを別課金として重複加算しない。

現行Native6件（500ケースを除く）とignored有限benchmark1件の定義を確認し、公開履歴/会計/Memory/clock/RNGを含む36turn×3条件の不変性を再度確認した。正常元気精算2回/回復/turnCommitのmetadata spanとID相関、秘密値がprofileへ入らないことも成功。全target Clippy・profile分析1/診断分析11・製品境界成功。性能値は未測定で、次に5fresh round×10turnのDebug/Release、profile×trace各ON/OFFを他build/CIなしで実測する。


## 性能内訳で見つかったNative予約spanの補正

8c5a8beの初回Debug/Release測定は400正常turn/条件間の意味不変を確認したが、内訳集計でbudgetReserveが存在しないことを検出した。既存のpublic reserve_cohort計測を通常Nativeも通ると推定せず、実ターンの2予約を期待するテストで0対2のRuntime Redを確認。Native/Memoryが実際に使うreserve_turn_inを既存operationで包み、元のowner/clock/guard/World/E予約本文の一致を確認してGreenにした。呼出側transactionのbegin/commitや全準備まで含む計測とは説明しない。

118369bで実Nativeの回復/精算/commit/予約2件のmetadata検証と全target Clippy成功。比較用スクリプトの抽出位置誤りを直して本文一致の証拠も保存した。初回性能値はworkflow領域performance-01へ履歴として保持し、最終報告の正本はこの補正後の固定コードで再測定する。改善や0負荷を未実測で断定しない。


## 最終有限性能と65項目CIの準備

118369bで補正後の[400正常turn実測](PERFORMANCE.md)と[raw値/hash/内訳](PERFORMANCE.json)を記録。Debug/Release各5fresh round×10正常turn×4ログ条件、通常生成800/metadata800と別枠の初期評価40/metadata40、圧縮0/実HTTP・API0。意味結果/会計/Clock/RNGは各条件で一致し、profile20runはprefix/欠損/未対応spanなし。実Native予約100件/50turnも測れている。

最終OFF平均Debug186972µs/Release113257µs。profileのみ/診断のみ/両方の平均差は正本表へ記載し、初回値との変動や旧DemoGatewayとの経路差を理由なく元気ルールの効果へ帰属しない。回復・World/E精算・原子commit・実予約を個別に分析し、親子合計をtick実経過と混同しない。

CIは現行48項目を維持して65へ拡張。実500成果物の2run完全性/回復1500/care50/usage/5評価/3活気/全員不足後再開を別gateで照合し、filtered0件の成功では代替できない。実binaryの通常除外/診断選択（UTF-8/UTF-16）、Debug/Releaseのregistry/namespace/profile/writer/不変性、固定TLS/全target Clippyを追加する。現時点はPowerShell構文・既存500成果物gate・台帳12/文書237が成功した準備段階で、65実行済みとは扱わない。

## 最終固定HEADの統合CI（上記準備段階から更新）

`a8bbd281584e622553c7a4a5cdd5b1e1bcd52bca` のclean固定HEADで `scripts/local_ci.ps1` の65項目が全て成功した。途中/終了時にHEADとclean状態を確認し、過去のCIを流用していない。[全65生ログ・24ブラウザ成果物・500シナリオのhash manifest](CI_RESULTS.json)。生ログは共有workflow領域へ保存済み。

- workspace Rust444 passed/21 ignored、通常Native211/21、frontend44、通常/狭幅12画面ケース。
- 診断Debug229 passed/23 ignored（suite本体958.86秒）。[今回の500正常turn](LONG_RUN.json)は発話52/沈黙448、無推論256、判断443/省略1057、記憶整理323、生成823/metadata3274、World消費16462469/hold0。2run完全・欠損0、回復1500/care50、5段階/3活気/実reopenを別gateで照合した。[初回局所結果](LONG_RUN_INITIAL.json)は履歴として保存し、最終CIの結果へ混ぜない。最終JSONのelapsedはコンパイルと並列試験を含むCIステップ全体であり、500turn単独性能ではない。
- 診断Releaseのregistry3、namespace1、profile10/ignored2、writer15/ignored1、不変性1が成功。isolated helperの別subprocess結果と主suiteを重複して総数へ加えない。
- 通常/診断の固定TLSは各12成功。診断と通常のDebug/Release実行ファイルの選択/除外、通常/Inspectorのbuild/registry/namespace/profile、全target Clippy、起動契約3も成功。
- 文書238、旧経路退役33、台帳12、ambient4、隔離安全性/境界/Native/Tauri/UIの全回帰も成功。

性能の正本コード118369bからCI対象a8bbd28まで製品Rustは同じで、最終の文書追補はコード/設定/スクリプト/テストを変更しない。CI対象SHAと最終PR文書SHA、通常merge/main回帰/cleanupは追補記録で区別する。GitHub ActionsはDocumentation/Product Foundationともdisabled_manually、対象headのrun0。READMEの継続的なローカルCI/レビュー代替方針に従う。レビューは自己レビューで、独立第三者レビューは未実施。

主なコミットは142089c（前段の統合記録/計画）、5f56bc8（分離build）、38fd760（有限writer）、11bb6a6（test-only I/O境界）、da086d2/9a1d825（実Native観測）、7877d22（500/分析/Alpha計画）、45408f9/037062a（終了E・不変性・秘密echo）、8c5a8be/118369b（実Native性能境界）、a8bbd28（最終性能/CI65/台帳）である。全差分は[PR58のコミット履歴](https://github.com/mikoto2000/Mederium/pull/58/commits)を参照。

## 通常merge・main回帰・専用worktree cleanupの完了

PR58最終head e53256306628e7dc2d65085ec5847b4599dfa48dを、head SHA条件付き通常mergeで60af83e32bed73f155a8516225a901e279fe4577へ統合。レビュー0・未解決thread0・comment0、Hosted run0、2workflowのdisabled_manuallyを再確認した。保護迂回/強制mergeなし。自己レビューであり独立第三者レビュー未実施。

mainはcleanからfast-forwardし、PR最終treeと完全一致、CI対象a8bbd28とのコード/設定/スクリプト/試験の同一性を確認した。main Rust444 passed/21 ignored、UI44、文書238、製品境界、退役33、台帳12、ambient4が全成功。65CI/24ブラウザ/4campaignの計93成果物hashとmain7ログを共有workflow領域で保全した。[最終manifest](CI_RESULTS.json)。

所有するresource-diagnostics worktreeの絶対path/branch/e532563/clean/mergedを照合し、外側から通常git worktree removeとgit branch -dで削除。登録・directoryの不在を確認し、他作業model-catalog f4346b65d3069297e91bf0e3464e4e3820c587f1を保持した。全依頼の製品実装/機械検証は完了し、[全体報告](../PERFORMANCE_ENERGY_REPORT.md)へ集約する。実LLM/有料API・自然な生活リズム/人格品質・全OS/配布GUIは未検証で、有限Alphaは計画のみ。
