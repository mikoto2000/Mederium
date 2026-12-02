# C4b-5 旧財務層・固定予算の整理

base main b506bd31e3dcf407800bc35a06c587be5fcc694c。R29〜32/AC77〜94・IMP-043/031/026の後継契約に従い、旧DB互換/移行を追加せず、現在のG2安全性を先に確認する。実LLM/有料APIは未許可・未実行。依頼全体のC4残部・超過承認・C5を継続する。

## G2の強制終了後の保全

旧crash/debt試験の撤去前に、現在のG2で本当の子プロセス終了を行う試験を追加した。所有UUID付きの新規temp directoryだけを使い、reserved/intent/claimed/partial/overrunの5段階で、DB・pool・lockのdestructorやcloseを通さずexit(71)する。HTTP/OS key/ユーザーDBには接続しない。

親プロセスはGeneration2Store::openによる通常の起動時復旧を2回行い、claim前の未送信予約だけの解放、claim済みUnknownの世界/E保留40、Worldのみ確定済み7/41の独立Energy精算、超過guard維持、Paused/intent=false、未完turnのinterrupted化/非公開、同ID再利用不可、新claimなしを確認する。5子プロセスを含む2 testsが成功。過去保存・直接ledger fixtureであり、C5の500正常turnへは数えない。

製品の復旧ロジックは変更しない。後継の対応は[旧契約との対応](FINANCIAL_MAPPING.md)へ記録し、参照がなくなった旧入口から小さく撤去する。全統合CI/merge/main回帰/cleanupは未実施。

## 未使用の旧固定口座Gatewayを単独撤去

engineの旧executeだけを一時deprecatedにして通常Native製品を-D deprecatedでコンパイルし、未使用を確認した。元sourceを復元した後、desktop storageの旧ExecutionStore実装、engine gateway module、専用旧gateway2試験を対応表に従って撤去した。Request/Purposeは既存の共有inference moduleに保持し、現在のResourceGateway/ResourceDriver/HTTP/ledgerには変更しない。

退役境界を先にRed（22件中1 failure）確認してGreen22件とした。G2復旧5件（新しい強制終了2件を含む）と実行台帳45件が成功。旧固定Requests/account_targets/FakeLlmの振る舞いは残さず、原子的cohort/一回claim/Unknown/独立口座精算/再起動の現在の保護を維持した。旧storage全体の置換・schema変更はまだ行わない。

## 旧金銭Overviewを単独撤去

旧budget_overviewだけを一時deprecatedにしたNative製品の-D deprecated検査が成功し、元sourceを復元した後にmoduleと専用2試験を撤去した。旧試験3ファイルに残っていた当該投影のassertだけを除き、期間・capacity/grant・旧Unknown等の他の検証はこの断面で保持する。通常G2の利用量/alert/CSVと整数文字列・情報境界は現在の別投影を使い、変更しない。

境界はRed→Green23件。残る旧timezone5/connection-test2/global-management3と現行player3件が成功した。旧金額・四重口座・固定元気の表示は退役対象とし、現在のWorld/E/Unknown/元期間のusageを[対応表](FINANCIAL_MAPPING.md)の現在の証拠で確認する。schemaと現在のHTTP/ledgerは変更しない。

## 旧分類保存の後継不足を先に修正（IMP-034）

inference_evidence/fee_factsの未使用検査は成功したが、旧専用試験にある10種の固定失敗分類が現行G2ではInvalid/Missingへ集約されている不足を発見した。旧9試験の撤去を止め、現在の固定localhost normal-invalid実行に永続分類assertを加えてRed（resource_result_failuresが存在しない）確認した。

現行G2に固定コードだけのtableと所有claim/失敗factを確認するNative内部writerを追加した。既存のprimary outcome/usageを先に保存し、分類保存が失敗してもWorld/E/有限probeの精算と隔離を先に試みる。固定コード以外・本文・provider field・任意error/URL/秘密を受け取らず、通常UI/IPCへ情報を追加しない。旧Alphaのschema/移行/料金を復活させず、現在G2のschema28だけを追加する。診断writerが別HTTPや推論を開始することはない。

再起動/全10分類/同値再実行/異なる分類拒否/UPDATE・DELETE拒否、異なるclaim/成功結果への分類拒否、分類DB保存障害後もKnown7を保持・一回精算できる3試験が成功。最初のunit fixtureは受信header記録不足で閉鎖されたためfixtureを修正した。精算receipt replayは元deltaを返す既存契約に合わせ、元receipt一致/実口座7・保留0/receipt1件で二重精算なしを確認する形に直した。成功結果へのraw INSERTが通るRedを確認し、失敗fact必須のDB triggerを加えてGreenにした。

実Native localhostの分類assertがGreen、全固定TLS12件、Native/proof全targets Clippy成功。HTTP本体・lease/parser・現在の数量証拠/Unknown/精算coreは変更しない。IMP-034の既存機能をG2で保持した後に、旧料金fact/usage保存だけを撤去する。実LLM/有料APIは0、状態は採用/検証中を維持する。

## 旧料金fact/usage保存の単独撤去

G2の固定10分類を先に保全し、Nativeの旧record_inference_evidence/fee_summaryが未使用であるコンパイル検査とprivate fee writerの参照範囲を確認して、旧2 moduleと専用9試験を撤去した。旧source・保存試験への履歴リンクは削除前の完全SHAへ固定した。[退役13ケースの個別記録](RETIRED_TESTS.json)に、Gateway2/Overview2/旧usage9の元sourceと現在の保護を記録する。

境界Red→Green24件。現在の失敗分類3件、G2実行台帳45/応答2/世界・時計・schema27件が成功。最初のcargo filterがintegrationを0件に絞った実行は統合成功に数えず、filterなしで45/2/27を確認し直した。旧料金/四重金銭口座・旧billing互換を再現せず、現在のKnown/Unknown・元fact/差分精算・全量超過・情報境界は維持する。残るbudget/料金契約/旧adapter/schemaは次の断面で続ける。
