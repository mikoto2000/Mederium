# C4a 通常UI・利用量・通知

専用codex/resource-operations-ui、base main1baae96（C3b-2のPR45/46・main回帰・worktree cleanup完了後）。R29〜R32、IMP-043。C4/C5全体は継続中。実LLM/有料APIなし。

## 断面1: 世界の活気を通常設定へ接続

R31/R32・AC84/90の部分証拠。既存の回復規則を変更せず、世界設定へ「のんびり／ほどほど／にぎやか」を接続した。既定はほどほど。回復率・元気容量・行動kindは通常DTO/設定に出さない。Nativeの単一leaseで処理中の変更を拒否し、idle境界で保存する。設定は元気や世界トークンを直接増減せず、開始意図を作らない。

設定の値・revision・command receiptを同じSQLite transactionで保存する。同commandは元receipt、別の値での再利用/古いrevisionはConflict。同じ値の保存はrevisionを増やさない。公開snapshotは世界ID・3段階の値・revisionだけを返し、Reactは回復計算を行わない。service/adapter・通常registry・build permissions・画面を一緒に接続し、通常コマンドは31種になった。

未実装method/fieldのRedから資源設定試験3件成功。UIの未定義component/adapterで失敗2件を確認後、全UI103 passed/0 failed。実Tauri registry3件、Native全targets Clippy、フロントbuild、Prettier、製品構造check・差分検査が成功した。新worktreeの最初のregistry compileはdist未作成で失敗し、必要な画面build後に同じ試験を再実行して成功した。実submit/狭幅の操作確認と最新全標準CIはC4後続で行う。

新依存・追加LLMリクエスト・実API利用なし。通常の内面/Memory非公開、キーのOS保管、元気と世界予算の独立、未知使用量の保留を変更しない。残量通知/任意期間利用量/CSV/旧内部経路撤去とC5は未完了。

## 断面2: 世界予算の永続残量アラート

R29/R32・AC90/91の部分証拠。有限の世界予算だけを対象に、NativeでC/H控除後の残量比を整数計算し、閾値以下になった通知を(world,period,alertRevision)で一回だけ記録する。上限・閾値・有効設定の実際の変更だけがalertRevisionを増やし、同値保存・周期/時刻帯の編集は現在期間の通知を再armしない。新期間は新key、上限なし/無効では通知しない。確認済みも含む履歴を保全する。G2 schema26を追加し、旧Alpha DBの読込/互換/移行は追加していない。

通知の記録はNative待機ループの副次処理で行い、時計/LLMを追加利用しない。書込みに失敗しても実行意図・会計を変更せず、未保存の無料通知記録だけを後で試みる。snapshotは引き続きread-only。通常UIは世界の閾値・通知時の残量/上限を正確な十進文字列で表示し、予算設定への導線と確認操作を設けた。通知で会話を停止せず、大きなモーダルも追加しない。確認は通知receiptだけを変更し、Native処理中も開始/停止/保留へ触れない。通常registry/permissions/service/画面の32コマンドを一致させた。

未実装APIと、Native待機ループへ未接続で通知が発生しないRedから、重複防止・実変更/同値/周期編集・無効/上限なし・期間更新・再起動・履歴保護を確認した。通知書込み障害を注入してもrun intent/lastErrorと会計を保ち、障害解消後に一回だけ記録する。

大きな保留が複数期間へ残る場合、従来のSQL SUM(held)がStorageで失敗するRedを追加した。保存済み会計を変えず、公開projectionの保留合計と負の残量をi128で計算して文字列化するよう修正した。2×i64::MAXの保留合計とi64範囲を超える負の残量を、切捨て/丸め/0への置換なく表示できる。

Native全lib272 passed/0 failed/28 ignored、通知6件・scheduler4件（全libに含む）、実registry3件、readonly Inspector2件、全UI106件とfrontend build、Native/検証binary全targets Clippy、製品構造/資料・差分検査が成功した。実submit/狭幅・最新全標準CIはC4全体の後続。新依存・実LLM/有料APIなし。元気の内側の数値・Memory・キーを通知へ投影しない。

## 断面3: 観察・お手入れ・正常沈黙と修正案内

R03/R08/R17/R31/R32・AC90、IMP-042/046/047の回帰範囲。正常Silentとしてcommit済みのSilenceRecordedを公開projectionへ戻した。本文は固定の公開文だけ、話者/話者IDは空とし、余分なpayloadや失敗ターンを正常沈黙として公開しない。1件しか返らないRedと、余分な話者が見えるRedを確認して修正した。既存の表示用集約helperを新旧画面で共有できる型へ整理し、連続する正常沈黙だけを範囲表示する。欠番やテーマ/発話は集約を分け、保存イベントを書き換えない。

観察画面に現在予算期間の控えめな世界残量・設定導線を追加し、Dormantは「世界は休眠中」と明示した。必要な次の予約を確保できない場合や利用確認の案内を行う。観察/管理の両方に一操作の「お手入れ」を置き、不要な確認dialogを除いた。Nativeの既存care queueを使い、追加の回復規則・LLM感謝・自動開始を作らない。元気の内側の値は表示しない。

モデル確認/日付入り固定ID/能力上限の変更/根拠/API形式に対する固定の修正案内を追加した。外部本文や任意errorを表示しない既存境界とprototype名の拒否を維持し、価格や旧活動方式の必須入力を復活させない。

実ResourceAppと実TauriResourceAdapterへテスト用native呼出しportだけを注入する、隔離ブラウザーfixtureを追加した。標準幅1182×832と狭幅500×650の観察/休眠・通知/管理の計6ケースが成功。お手入れ・テーマ・世界/活気の二重submitは各一回、通知確認で停止commandなし、WORLDのDOM改変でも確定本文を送信しないこと、表示だけでモデル一覧/評価/キー操作を起動しないことを確認した。会話の内部scroll、操作ボタンが画面内にあること、横overflowなし、正常沈黙の集約と元気のDOM境界も確認。撮影した狭幅画面を目視し、ボタン・公開行動・定性ゲージが読めることを確認した。fixture URLの初期誤りは直して再実行した。

公開projection3件、全UI108件、frontend build、全Native/検証binary targets Clippy、製品構造/差分検査が成功。このブラウザー試験をnpm run test:resources-uiと標準ローカルCI/hosted workflow定義へ追加し、ローカル標準は現時点で53項目。hosted workflowは停止中のまま。ブラウザーfixtureは無通信service試験であり、実Wry/OS資格情報やNativeの正常ターン数の代替証拠ではない。追加依存・実LLM/有料APIなし。任意期間usage/CSV/旧内部撤去とC5は継続する。

画面確認の保存証拠: [狭幅500pxの観察fixture](observer-500.png)、[標準幅1182pxの観察fixture](observer-1182.png)。実Native/LLMの実行画面ではなく、固定の架空データと注入portで操作した通常UIである。

## 断面4: 通知の閾値判定を純粋domainへ集約

R29・AC91の境界整理。保存/重複防止はNative adapterに残し、有効/無効・有限cap・C/H控除後の閾値判定を純粋なTokenBudgetへ集約した。Tauri/SQLite/時計に依存せず、通知は予約・付与・実行意図を変えない。未実装methodのRed後、domain世界予算8件、Native通知6件とdomain全targets Clippyが成功。整数境界/Unknown保留/上限なし/未確認/範囲外閾値とi64を超える負の残量を確認した。表示・保存結果を変えず、新依存や実APIは追加していない。

## 断面5: 生成前の入力計数に利用量の帰属を固定

R29・AC92の部分証拠。入力計数だけが実行され生成予約へ進まない場合にも、世界・予算期間・World/ConnectionTestの区分を計数準備と同じtransactionで固定する。通常生成・接続probe・持続力再評価・Memory復旧のNative経路を同じ入口へ接続した。帰属の保存に失敗すると計数自体をrollbackし、HTTP claimを残さない。公開画面へidentity全体や秘密を追加しない。G2 schema27であり、旧DBの移行・互換処理ではない。

未実装methodのRed後、帰属固定と書込み障害rollbackの2件が成功。固定localhost TLSの12件も成功し、通常生成/復旧/probeの既存通信境界を確認した。Native全targets Clippy成功。実LLM・有料API・新依存なし。利用量検索/CSV本体と全標準CIは後続であり、この断面をAC92完了とは扱わない。

## 断面6: 任意期間の利用量と通常CSV

R29・AC92の実装。管理導線に、選択世界のUTC半開期間・接続先ID・モデルIDで検索する画面を追加した。要求受理時刻で絞り、要求時のID/名称を表示する。現在の予算期間の上限・残量は従来の別枠を使い、検索期間へ按分しない。Nativeの同じread transactionからページ最大100件と全期間の接続/モデル別小計を返す。全件をfetch_allせずstreamし、合計はchecked u128で計算する。名称snapshotの異なる履歴を現在の名前で上書きしない。

dispatch claimがあり未送信証明のない生成だけを回数に含め、送信の未確定件数と使用量の未確定件数を分離する。HTTP応答があってusageがない場合は送信済み/使用量未確定。予約だけ・未送信証明は生成0回。入力計数とモデル一覧は別の通信種別、接続確認は別scope。入力計数の37tokens等を生成inputへ足さない。実測/推定/一部確定/未確定と各quantityの出所、報告があるcache/reasoning内数を提示し、欠けた値を0の事実へ変えない。小計は判明分であると明示する。

CSVは同じNative allowlist/期間/filterで全ページを生成する。UTF-8 BOM・CRLF・全field引用・引用符escape、空白/制御文字後の数式prefixへのapostropheを検証。Unknownは空値+status。identity全体、鍵、URL、prompt、Memory、reason、内部kind、住人/用途別内訳、金額は返さない。CSV32MiB/集約4096群を超える場合はエラーとし、切捨てず期間を分ける案内を出す。

通常IPCはquery_usage/export_usageの34種となった。任意pathを受け付けず、NativeのOS保存dialogをmain windowへ関連付ける。検索完了後に保存先を選び、取消は書込みなし。二重exportをNative leaseでも拒否する。ファイルI/O失敗はStorageを返し、DB/会計へ影響しない（ディスク障害時の保存先の部分ファイルは自動削除しない）。既存windows-sysのdialog featureだけを追加し、固定版のAPIとMIT OR Apache-2.0を確認した。

未定義query/CSV APIとUI2件のRed後、Native利用量4件・保存port2件、UI110件・frontend build、Native/検証binary全targets Clippyが成功。Nativeの検索試験ではtotal_changes不変、半開境界/全件小計とページ分離、2×i64::MAX、固定名称、metadata/接続確認、private余剰field非混入、CSV数式/日本語/引用符を確認した。Clippyで試験内のconstへの可変参照を指摘され、ローカル変数に修正。registryの初回filterは0件だったため、正しいapplication::testsで再実行する。通常画面のブラウザー試験は2幅×4画面の8件成功し、実service/adapterの検索/CSV取消・二重submit・ページ移動・UTC/filter・大整数/未確定表示・狭幅・秘密非混入・開始/停止なしを確認した。これはUI fixtureであり、実OS保存dialogの人間による操作完了を意味しない。

実LLM・有料API・追加生成要求なし。既知usageの精算復旧/旧内部撤去、全標準CI、C5と最終統合は継続中。

registry再実行結果: application::testsの3件が成功し、実query_usageの空検索、query/exportのremote origin拒否と余剰path fieldのInvalidInputを確認した。初回0件は成功証拠へ数えない。

## 断面7: 保存済みusageだけを使う精算復旧

R29/R32・AC90/92の安全な運用入口。停止/一時停止かつrun intentなし・処理lease取得済み・現在の電源/close epochを満たすNative操作として、保存済み実績の精算を追加した。execution IDと期待usage revisionだけを受け、数量は受け付けない。現在revisionのKnown事実・送信claim・未送信でないことを確認し、既存の口座別冪等精算を再利用する。UnknownはAccountingReviewRequired、古いrevisionはConflictで維持し、usage事実の追加/上書きや同execution IDのHTTP再送を行わない。成功後の既存超過隔離の無料処理も維持する。通常コマンドは35種。

既存の精算障害試験へ未実装methodのRedを追加し、精算済み世界口座の保持/残る元気口座の完了、二重操作、usage履歴1件の保持、Unknownと保留40の保持を確認した。全会計integration45件、Native排他/停止/電源/正経路と新送信claimなしの1件、UI112件が成功。追加の使用量入力を置かず、ボタンは保存済みrevisionだけをserviceへ渡す。新依存・時計/RNGの追加読出し・実LLM/有料APIなし。

標準全CI・自己レビュー・統合をC4aとして行い、旧共有catalog/Memory/transportからの内部旧方式撤去はC4bの別worktreeで継続する。[計画](../../development/ENERGY_WORLD_TOKENS_PLAN.md)。C4/C5・IMP-043の全体完了ではない。

## 統合結果（PR47）

検証head `8cc2dc6976635f7e64b22ebf0685391af34f6ada`、tree `1382b1c198337c827e95c1c9cb10bfe5237a98da`。全標準ローカルCI **53/53成功**（full-ci-03・失敗0）。Rust workspace **735 passed / 0 failed / 28 ignored**、UI **112 passed**、実Tauri Debug **281 passed / 28 ignored**。通常版/Memory InspectorのDebug・Release build/registry/資格情報/readonly境界、各Clippy、固定localhost TLSとNative turn、画面回帰、文書/台帳、隔離probe境界も成功した。ignoredの有限localhost試験は標準CIの専用stepで別途実行している。実プロバイダー呼出しは0。

初回は文書末尾の余分な空行を見つけて中断し、8cc2dc6で正規化した。次の試行は生成PDB形式のLNK1207で失敗した。リンカーが指定した作業target内のPDB一個だけを確認・再生成し、同headの全53項目を最初から再実行して成功した。途中の部分成功・0件filterを最終全項目成功の代わりに数えていない。

GitHubのDocumentation/Product Foundationはdisabled_manually、最新headのhosted runsなし。READMEのローカル代替方針に従い、自己レビューで通常DTO/CSVと元気内部値・Memory・認証情報の分離、整数/Unknown/通信分類、通知receipt、Known精算の停止・排他、OS保存先/数式/remote originの境界を確認した。未解決指摘なし。独立レビューは実施しておらず、GitHub reviews/threads/commentsもなし。

[PR47](https://github.com/mikoto2000/Mederium/pull/47)を通常merge **`860db2ef82cca945f84268992458e973479ef39c`**。mainをfast-forwardし、検証済みtreeと同一であることを確認した。mainのRust **735/0/28 ignored**、UI **112/0**、製品構造・文書・台帳12件・ambient提案4件の回帰が成功した。検証head・8コミット・53ログのSHA-256/サイズ・main回帰3ログのSHA-256は[manifest](CI_RESULTS.json)へ保存した。

実OS保存dialogの人間の操作、全OS、実スリープ、実モデル品質/有料Alphaは未検証。Known精算は超過guardの解除を含まない。C4bで旧方式撤去と残る復旧導線の安全性を確認し、C5のDEV診断/500正常Fakeターン/性能再測定/有限Alpha計画へ続ける。実装断面の統合をIMP-043/C4全体の完了へ読み替えない。
