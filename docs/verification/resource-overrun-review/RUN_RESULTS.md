# C4b-6: Native超過確認・承認の製品導線

最新状態: 製品/test/構造検査head `bb7230b6369f12ebdf40318c65a87046362e82d2` の標準48項目が全て成功。最終文書head a513138を通常merge cfbe627。main回帰と専用worktree/branchの通常cleanupも完了。C5全体は後続で継続する。以下の途中時点の未接続/未検証記述はTDDの履歴。[CI manifest](CI_RESULTS.json)。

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

## 通常投影の超過対応flag

Native側で未承認のWorld超過を判定するflagだけを既存の会計行へ追加した。既知最大usage/入力/出力の履歴と承認済みviolation revisionを使い、ConnectionTestの超過をWorld承認へ混入させない。未承認超過を上限100件の一覧で優先し、古い停止原因が直近の履歴に押し出されることを避ける。通常projectionのfield欠落Red→Green1件と既存player情報境界3件が成功。承認前後のflag変化と、利用量41/保留0の保持、identity/hash/credential revision/持続力理由を会計行へ含めないことを確認した。

## 通常IPCと明示承認画面

PRは[PR57](https://github.com/mikoto2000/Mederium/pull/57)。通常service/platform adapter/Native registryへreview_overrunとapprove_overrunを接続した。rendererから送る値は既存execution ID、Nativeが発行したreview ID、同値処理用command IDだけ。入力上限やRequestIdentityは受け取らない。実registryのRedはhandlerだけでなくbuild-time IPC manifestの不足も検出し、通常版だけに2 commandとローカルcapabilityを追加した。実registry1件が成功した（ipc-overrun-capability-green.log）。remote origin・旧金融command・Inspector commandは閉鎖したまま。

画面は外部送信のない確認作成と明示承認を分け、同一モデル設定の見直し、最大実usage/訂正上限、原実績/保留の保持、別途接続確認の必要性、5分期限を表示する。承認失敗時は古い確認を消して再確認を要する。承認してもprobeや推論を開始せず会話を再開しない。UIのRed2件からGreen43件、巨大整数の正確な表示・名称escape・余分な秘密fieldの非投影を加え44件成功した。buildも成功。

実ResourceApp/adapterをChromeで操作する標準幅/狭幅の12ケースが成功。超過画面は自動確認/承認なし、確認と承認それぞれ一回のsingle-flight、Native値の表示、編集inputなし、画面内収容、承認後の既知usage41保持を確認した。架空Nativeは画面検証専用で、実際のbookkeeping/情報境界はNative7件・Driver4件・既存台帳45件で別に検証する。C5正常turnへは数えない。

未確定のpeer usageが超過承認を妨げる場合、先にUnknown/精算未完了を表示する必要がある。先頭が超過になっていた失敗を確認し、Native queryの優先順をUnknown、Known未精算、未承認超過、通常履歴に修正した。新回帰を含むNative7件が成功。上限100件の固定ページングや既知usage/Unknown保留の計算は変更しない。

## 安全性の自己レビューと未検証事項

新しい依存は0。保存済みNative factsの厳格decoderは内部専用であり、IPC authorityを増やさない。Source/quote/ack/receiptを一transactionに収め、DB待機を含むPower/停止epoch/clockの失効時にrollbackする。古い承認receiptの読取は送信permit・handle・実行意図を復元しない。確認上限を通常のgeneration admissionへ転用せず、HTTP/OSキー読取/LLM/RNGの追加は0。通信隔離とUnknown/Memory保全は維持する。独立した第三者レビューは実施していない。

全標準CI/通常merge/main回帰/cleanupはこの記録時点では未完了。C5のDEV診断・500正常turn・性能・有限Alpha計画へ続ける。実LLM品質・実利用者操作・全OSは未検証で、実APIの追加許可は取得していない。


全CI一回目はhead0915e6eでRust workspace/UI/実Native registry/通常Debug build/Inspector確認まで通過後、許可コマンド完全一致の構造検査に追加2操作が未反映と判明した。独立実行のcheck_product.pyでAssertionErrorを確認し、所有CIプロセスだけを中断した。第一回を合格とは扱わない。検査の完全一致条件を緩めずreview-overrun/approve-overrunを追加し、製品構造検査を再実行する。最新固定HEADで標準全項目を再実行する。


全CI二回目headc8b52a8は通常/InspectorのDebug/Release build・registry・資格情報分離・profile回帰まで通過し、Native/proof Clippyで新しいprojection試験の不要なborrow一箇所を検出して失敗した。テストのserde_json::to_valueへの二重参照を除去する。製品動作・会計SQL・通信保護の変更はない。失敗ログを保持し、先に全Native/proof targets Clippyを通してから、最新コミットで全CIを再実行する。


## 全統合検証

最新固定head `bb7230b6369f12ebdf40318c65a87046362e82d2` で標準48項目が全て成功した（full-ci-03）。流用0、Rust workspace440/ignored21、実Native registry207/ignored21、UI44、標準/狭幅Chrome12、固定localhost TLS12。通常版・独立Memory InspectorのDebug/Release build/registry/資格情報分離、normal Releaseを含むprofile回帰、Native/proofとInspectorのClippy、構造/文書232/退役境界33/台帳12/ambient4、隔離境界を含む。子プロセスのfiltered1件をworkspace件数へ重複加算しない。

48生ログと24のDOM/stderr証跡を専用worktreeの外 `F:/project/mederium/.workflow-state/resource-overrun-review` に保全し、bytes/SHA256を[manifest](CI_RESULTS.json)へ保存した。SQL抽出時の元9文の保持と、現行Native保護10ファイルの基点main一致も別proofでhash保存した。過去のCI01中断とCI02のClippy失敗は保存するが合格へ数えない。最新製品コードに対するこの後の追補は文書のみとし、crates/UI/scripts/verification/build設定の同一性を確認する。

HostedのDocumentation/Product Foundationはdisabled_manually。READMEに記録された継続的なローカルCI/自己レビュー代替運用に従う。現時点の外部review/未解決thread/comment/workflow runは0で、独立レビューを実施したとは報告しない。通常merge直前に最新headを照合する。実API/LLM0、新規依存0、schema変更0。C4統合の完了後も、C5のDEV診断/500正常turn/性能/有限Alpha計画を進める。


## main回帰と通常cleanup

最終PR head `a51313867b846de872321de37bcda4f0b66c61eb` を通常merge `cfbe627ed0e58dc8f672f5bed82c05f5be180030`。GitHubのmerged状態とhead条件を確認した。clean mainをfast-forwardし、最終PRとの完全tree一致、全48 CI head bb7230bとの製品/検証コード一致を確認した。

mainでRust workspace440/ignored21、UI44、構造/文書232/退役境界33/台帳12/ambient4が全て成功した。全48CIログ・24ブラウザー証跡とmain3ログのbytes/hashを再検証してworktree外へ保全し、cleanな専用worktree `resource-overrun-review` とlocal branch `codex/resource-overrun-review` だけを通常削除した。Git登録と実ディレクトリの両方で削除を確認、並行model-catalog/f4346b6は保持した。

C4の通常UI/usage/CSV/旧経路整理/Native超過確認の統合は完了。依頼全体の残作業はC5のDEV限定診断・500正常turn・診断不変性・性能比較・有限Alpha計画。実モデル品質と実API利用は引き続き未検証・別許可であり、今回の実API/LLMは0。
