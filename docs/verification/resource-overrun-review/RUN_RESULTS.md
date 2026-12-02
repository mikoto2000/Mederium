# C4b-6: Native超過確認・承認の製品導線

base main `58770a05f03cf30c3ffc81387378ce5cefe9681c`。前PR56の通常merge/main回帰/cleanupの結果を最初に記録した。R29〜32/AC77〜94・IMP-043/026/031に従い、既存のoverrun ledger契約をNative Driver・application service・platform adapter・通常復旧UIへ接続する。実LLM/有料APIは未許可・未実行。

確認/承認は過去の既知・全口座精算済み超過のbookkeepingだけで、新しい入力計数・予約・HTTP・推論を開始しない。実際の現在の同一固定modelと改訂token契約・安全な静的上限をNative側で確認し、停止/operation lease/Power/時計/session/revisionを照合する。Unknownや片側未精算、現在の通信隔離を迂回しない。隔離解除の明示probeは別手続きとして保持する。Pendingの持続力評価に由来する超過も、住人をAssessedに偽装せず扱う。

この時点では追加製品実装・個別試験・全標準CI・新PRの統合は未完了。C5のDEV診断/500正常turn/性能/有限Alpha計画も後続で継続する。

## 管理専用の訂正source

現在のNative fixtureとWorld台帳で、Known41/予約40のPending持続力評価を用意した。訂正sourceが存在しないコンパイルRedを先に確認し、現在の同一固定model・新token契約revision・停止中のroute/key/mode/guard snapshotだけを読むNative専用sourceを追加した。既存probeの読み取り専用snapshotを狭いmetadata型へ投影するだけで、通常sourceの通信guard・評価状態・送信permitを変更しない。安全な静的context/output envelopeを過去のbookkeepingだけへ使い、remote countを作らない。

新契約なし/別modelを拒否し、契約改訂後のledger review/承認、住人Pendingの保全、通信隔離の保持、追加dispatch/metadata claimなしを確認する2件が成功。RequestIdentity自体はIPC復号不可のまま、保存済みNative factsだけを厳格に再検証して読む内部decoderを設けた。この段階ではDriver/UIへ未接続であり、Native Clippy/全CI成功とは扱わない。次に停止/lease/Power/時計/source改訂を原子的なreview/承認へ接続する。実HTTP/実LLMは0、C5正常turnへは数えない。

## Native source照合と台帳承認の原子性

Native APIがないRedを確認し、現在sourceの読取・改訂fingerprint照合・ledger quote/ack/receiptを同じBEGIN IMMEDIATEへ収めた。既存のpublic ledger APIと全既存SQLを保持して内部transaction helperへ抽出し、Unknown/全口座精算済み/同一固定modelと改訂契約/最大実使用/session/期限/receipt同値再実行の検査を共有する。Native経路では更に、所有clockの最新観測と停止状態、操作の最終fenceを確認する。

設定改訂後の古い確認の拒否、receipt故障時のackとcommandの全rollback、同値再実行一回、最終fence失効と新clock sessionでの承認拒否を追加し、Native4件が成功した。操作失効でquote/ackだけが残らない。UIの接続確認の案内には既存のread-only guard状態を使い、承認自体で隔離を解除しない。Driver/UI接続前のreceipt getterはまだ未使用で、この段階を全Native Clippy成功とはしない。

抽出後の既存G2実行台帳はフィルタなし45件すべて成功（atomic-ledger-regression.log）。元の9 SQL文がすべて残ることも照合した。既存public ledgerのKnown/Unknown/独立精算/超過/復旧の契約は変更していない。

## Driverの所有・停止・Power・時計境界

Driver API/handleがないRedを確認し、既存の排他leaseと停止観測、操作epoch/Power/closing・最新clockを使って確認/承認を接続した。停止handleの共通破棄に超過確認も加え、通信admissionを有効化せず閉じたままbookkeepingする。承認済みreceiptは履歴の読取りだけで、再起動後もhandle/送信/run intentを再構築しない。

Driver4件が成功。ほかの操作との排他、外部送信設定OFF、Power変更、DB待機中のPower変更、期限切れ、閉鎖/実行中、同値replay/再起動を確認した。確認・承認は既存のclock観測各一回だけで、追加RNGを呼ばず、確定利用量41/保留0も変更しない。Native側にもUnknown peerの保留40/既知41を保全してquoteを拒否する1件を追加し、Native5件成功。すべて所有offline fixtureで実HTTP0、C5の正常turnには数えない。通常IPC/画面への接続と全標準CIは未完了。
