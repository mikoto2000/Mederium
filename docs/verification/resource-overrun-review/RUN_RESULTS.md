# C4b-6: Native超過確認・承認の製品導線

base main `58770a05f03cf30c3ffc81387378ce5cefe9681c`。前PR56の通常merge/main回帰/cleanupの結果を最初に記録した。R29〜32/AC77〜94・IMP-043/026/031に従い、既存のoverrun ledger契約をNative Driver・application service・platform adapter・通常復旧UIへ接続する。実LLM/有料APIは未許可・未実行。

確認/承認は過去の既知・全口座精算済み超過のbookkeepingだけで、新しい入力計数・予約・HTTP・推論を開始しない。実際の現在の同一固定modelと改訂token契約・安全な静的上限をNative側で確認し、停止/operation lease/Power/時計/session/revisionを照合する。Unknownや片側未精算、現在の通信隔離を迂回しない。隔離解除の明示probeは別手続きとして保持する。Pendingの持続力評価に由来する超過も、住人をAssessedに偽装せず扱う。

この時点では追加製品実装・個別試験・全標準CI・新PRの統合は未完了。C5のDEV診断/500正常turn/性能/有限Alpha計画も後続で継続する。
