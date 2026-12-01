# Phase C1 世界トークン予算

base main76c0344、専用codex/world-token-budget。[PR37](https://github.com/mikoto2000/Mederium/pull/37)をhead141499e、通常merge0b76876で統合済み。A/B/C0は通常merge/main回帰/cleanup済み。R29/AC77〜82のC1範囲/ADR0020。C1は隔離実装であり、Energy口座はC2、製品runtimeのG2切替はC3、旧経路撤去はC4。

## 短いTDD

- resources::usage未定義Red→6件Green。部分報告totalと既知成分/補完成分の矛盾を追加Red→7件Green。原報告の内数/totalを監査用に保持するgetterを追加Red→8件Green。価格型と独立、根拠/完全coverage/Unknown/内数/checked上界を定義。
- resources::world未定義Red→7件Green。明示policy/ManualとUncapped、一括cohort/負残量/途中cap変更、Unknown hold保持/超過全量/冪等target、全低元気witness、Dormantと明示intent/guardを検証。
- domain all-targets Clippy成功、新依存なし。既存の料金/旧予算型は中間実装の間だけ残し、追加完成/恒久互換層は作らない。

- ResourceLedgerの未定義Red→初期設定/冪等command/再open/外国DB拒否の4件Green。worldとperiodの所有者FK不足を追加Red→複合FK/照会owner条件で5件Green。新世代の初期schemaを別moduleで保持し、旧Storeへのmigrationやruntime選択は変更しない。
- native対象Clippy、製品境界検査、差分空白検査に成功。上限なしにもcycleを保持し、cap/cycle/timezone変更で現在period/消費/holdをresetしない（新cycle適用は次period、手動は明示更新）。native/UI数量は十進文字列で受渡す契約を補足。

- 時計API未定義Red→隣接期間の一回更新/時計逆行・stale session/期間飛越確認/Manual自動更新禁止をGreen。初回設定時刻がhigh-waterに残らない追加Red→初期水位を同transactionで記録。再openの同期間無補充reanchor/境界越え確認、clock最終書込失敗のperiodとactor rollback、IANA DSTを加えnative13件Green、対象Clippy成功。

- sticky reviewの定期読取で承認epochが進む追加Red→不変reviewはepoch維持。手動更新API未定義Red→明示更新/冪等receipt/次cycle適用/clock guardをGreen。旧periodの使用量/hold保持と繰越なし、receipt失敗でperiod/closure rollbackも確認しnative18件Green。手動操作の前に独立して保存した時計観測は、予算付与失敗でも消さない。

- clock review API未定義Red→server-ownedの有限preview/approvalを実装。候補UTCの現在一期間だけを計画し、古い隣接windowのままでConflictになる途中失敗を修正。5分の単調時計期限、actor session UUID、clock epoch/全設定・期間・保留snapshot、同command receiptで再確認/再起動/重複を保護。旧C/H保持、承認receipt失敗でclock/period/quote claimを全rollbackしてnative23件Green、対象Clippy成功。

- execution API未定義Red→一括予約/重複ID/送信intent/一回claimを実装。別SQLite poolの競合、途中hold保存失敗のcohort全rollback、設定/route facts変更拒否、clockの新規実観測必須、SQLからのrequest改変・hold履歴削除拒否も加え実行台帳9件Green。期間・時計23件も回帰、対象Clippy/境界/空白検査成功。
- native Rustの準備metadata/トークン会計claim単独はHTTP/資格情報/routeの送信許可ではない。C3のnative compositionが実際のcatalog/資格/route factsを読んで再検証し、既存のnetwork permitと合わせる。rendererのDTO/Deserializeや直接IPCのconstructorは追加していない。cohort reserveをIMP-041のmetadata-only BudgetReserve spanへ接続。

- facts/精算API未定義Red→通信・結果・usageを独立したimmutable表に耐久保存し、その後にWorld口座のtarget/delta receiptを原子的に確定。本文不正でも全使用量を計上し、超過を切り捨てず次送信をguardする。Unknown/不正usageはholdを保持。精算待ちは新規cohortを止めるが、正常usageの保存順で既に予約済みの他の判断を不利にしない。原報告input/output getterのRed→domain8件もGreen。
- 再起動復旧API未定義Red→native actorが旧処理を停止・joinした後だけ使う復旧portを追加。claimなしは未送信receiptで解放しID再利用を禁止、claim済み・最終事実なしはInterrupted/Unknownを追記、保存済みusageはHTTPなしで精算。HTTP header受信も本文待機前に独立保存できる。pool open時には復旧せず、他poolの実行中処理を勝手に中断しない。
- 実行台帳17件/時計・期間23件Green、対象Clippy成功。精算receipt書込失敗で消費/hold/receipt全rollback、元usageの改変・削除拒否、復旧後のUnknown guardを検証。BudgetSettleは既存metadata-only計測へ接続。新依存なし。自己セキュリティレビューではprovider本文/エラー/URL/認証情報を保存する入力fieldやrenderer呼出しを追加していないことを確認。

別DBの時計sessionで予約できる不足を実際の追加Redで検出。永続store UUIDと時計sessionを束縛し、同一DBの複数poolで共有する時計証拠は維持した。実行台帳18件/期間23件、対象Clippyが通過。送信claim/予約handleはさらに開いたLedgerインスタンスに束縛し、別handleへの持出しを拒否する。

数量証拠review API未定義Red→5分/session付き確認を実装。Unknown/推定を上書きせずusage revisionを追記し、各口座は対象revisionの冪等target/deltaだけを追加する。推定70→報告45→修正報告80の差分-25/+35、元Unknown保持、古い同時quote拒否、根拠の格下げ拒否、承認receipt失敗の全rollback、追記fact/精算履歴の改変拒否を検証し実行台帳23件Green。review表示はinput/output/totalを十進文字列とし、数量の根拠/出典も区別する。超過guardは過去revisionの違反も保持し、後続数量変更では自動解除しない。

超過review API未定義Red→全実績の必要口座精算・他Unknownなし・修正contract revision/安全上界・5分/session付き承認を実装。受信済みinput/outputの成分上界も確認し、合計が予約内でも成分上界違反ならguardする追加Red→Green。承認は当該違反revisionだけを記録し、原使用量/負残量を保持。古いcontract revisionは予約/送信時に拒否し、後続違反を包括承認しない。実行台帳27件/期間23件、対象Clippy/境界成功。承認receipt失敗ではguard解除をrollbackし、他Unknownを消さないことを検証。

モデルtoken契約の未定義Red→純domainのModelTokenContract/差替えInputEstimatorを追加。確認済み能力・reasoningを含む総出力上限・context/output別制約を要求し、全wire payloadをEstimatorへ渡す。根拠不明を0へ置換せず、料金型や無料判定を使わない。4件Green、domain全試験/Clippy・製品境界成功。条件付き算術portであり、凍結payloadの計数receipt/実際のnativeモデル・経路・資格情報の権限を単独で保証しない。既存のinput countと安全permitのG2接続はC3。

接続確認token port未定義Red→world未確定でも専用有限承認だけで一件を予約し、ConnectionTest口座でusage/Unknownを保持する。別承認の追加試行も旧holdを表示し、同ID再送・command replayでのhandle再発行を禁止。未送信取消/中断復旧の実失敗Redと、probe上界違反後の旧契約送信を許す実失敗Redを修正。通常の判断prompt/住人記憶をprobeへ流用できる実失敗Redも追加し、connection-test-v2/非住人snapshotを要求した。承認・精算の保存失敗rollback、別Ledger handle拒否、scope独立、Unknown保持、必要な新contract revisionを検証し実行台帳33件/期間23件・対象Clippyが通過。resource port単独では固定架空本文やHTTPを承認せず、C3で既存FICTIONAL_SAMPLE/計数receipt/network permitを再検証する。

world復旧API未定義Red→旧Unknown/全period C/H/設定を凍結した5分/session付き一件承認を追加。新ID/新turnが必要で、旧hold/数量事実へ書かない。承認と新予約/command receiptを同transactionで確定し、通常のworld guardは解除しない。dispatch時も承認後snapshotと期限を再確認。次periodの旧holdを重ねて消費せず、旧periodへ残す。残量不足、設定変更、期限/別session、承認保存失敗rollback、期限切れ新予約だけの取消を検証し38件Green。これは会計portであり、C3の通常turn全対象cohort・正常commitや元記憶CASを迂回する部分再送は許可しない。

head71776beの標準local CI48項目がすべて成功（Rust557件/失敗0/ignore15、UI80件、normal/DEV Debug/Release・registry/profile・ローカルTLS等）。その後の自己レビューで、移行履歴が空の識別表だけを持つ外国DBに追加schemaを作れる不足を実際のRedで確認。既存markerの空履歴を拒否し、外国payload不変、SQL source不一致/未知の将来版を上書きしないこと、upgrade途中の全DDL/metadata rollbackと再開を検証し、初期化・期間27件/実行台帳38件・対象ClippyがGreen。最新headの標準CIはこれから再実行する。過去headのCIを最新head合格へ読み替えない。

## 最終検証と自己レビュー

最新head141499eの標準local CI48/48成功。Rust561件/失敗0/ignore15、UI80件/失敗0。全stepをこのheadで実行し、過去headの結果保持による代用は0件。[CI集計と各logのSHA-256](CI_RESULTS.json)。通常/DEV Debug/Release、registry/profile、Clippy、ローカルTLS/Native、ブラウザー境界、安全・文書・台帳を含む。前head71776beの48件合格も局所記録として保持し、最新結果と区別した。

通常merge0b76876と検証head141499eのtreeはともに3d4725d83321c6d208309324fc60b97b155f9346。元のclean mainをfast-forwardし、Rust561件/失敗0/ignore15、UI80件、製品境界、文書、台帳12件を再確認した。実行logはローカルの.workflow-state/world-token-budget/ci-141499eとmain-0b76876へ保管し、GitHub Actions artifactが生成されたとはしない。

GitHubのDocumentation/Product Foundationはdisabled_manuallyでcheck未生成。READMEの常設local CI+レビュー代替方針に従う。review/thread/commentはマージ直前0件であり、第三者承認と自己レビューを区別する。自己レビューでは空markerの拒否不足を実際のRedで修正し、最新headの全CIを再実行した。新依存なし、秘密/URL/本文/Memoryを持つ新log/renderer DTO/IPC/HTTP経路なし。ストア/nonce/期限/設定・数量revision/一回claim/履歴保全を確認した。

## C1の受入範囲と後続検証

| AC | C1で確認した範囲 | 後続に残す範囲 |
|---|---|---|
| AC77 | policy/期間/C/H保持、未確定拒否、revision再確認 | 実profile変更のnative導線はC3 |
| AC78 | 正規化/内数/根拠/Unknown/総出力/Estimator | 実provider/parser・計数receiptの結合はC3 |
| AC79 | World cohort/競合/rollback/intent/claim | Energy同時予約はC2、実network/G1〜G6はC3 |
| AC80 | 独立facts、World/Probe精算、追記/差分、Unknown/超過/review/新ID | Energy精算はC2、元記憶CAS・turn復旧はC3 |
| AC81 | IANA/半開期間/DST/Manual/繰越なし/時計/再起動/初期化 | 実runtime lifecycle結合はC3 |
| AC82 | 純domainのDormant/intent/guard/最小witness | 実Scheduler・theme/care/行動保全はC2/C3 |

finite recoveryの会計claimを、通常turnの全対象cohortや正常commit/元記憶CASを迂回する部分再送へ使用しない。C2は同一poolでEnergy口座と復旧snapshot/guardを拡張し、C3はauthoritative native factsと固定probe本文/計数receipt/既存通信permitを結合する。

## 現在位置

C1の隔離実装・最新標準CI・通常merge・main回帰は完了。[記録PR38](https://github.com/mikoto2000/Mederium/pull/38)に文書統合と専用worktree/ローカルbranchの後片付けの実施結果を保存する。IMP-043全体は実装中、IMP-026は一部実装済みを維持する。C1締め時点ではC2〜C5は未着手。実LLM/有料API・実モデル品質・他OS/実GUI操作は未検証。既存の未検証gateを解放していない。
