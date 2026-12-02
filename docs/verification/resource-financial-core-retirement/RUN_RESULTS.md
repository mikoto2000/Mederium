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
