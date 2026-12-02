# C0〜C5 詳細実装計画

[依頼](PERFORMANCE_ENERGY_TASK.md)、[確定契約](../design/ENERGY_WORLD_TOKENS.md)、[影響分類](ENERGY_WORLD_TOKENS_IMPACT.md)。A/Bは完了。C0は仕様・文書のみ。各フェーズは最新mainの専用worktree/branch、細粒度TDD commit、独立PR、local CI/自己レビュー、expected head通常merge、main回帰、cleanupを終えてから次へ。第三者レビュー・未達OS/実APIを自己レビュー/Fakeで合格扱いにしない。

| Phase | 主な実装/成果物 | 受入境界 |
|---|---|---|
| C0 | R29〜32/AC77〜94/ADR0020、全影響分類、資源/period/Unknown/回復/行動/DEV/保存先契約 | 文書/参照/台帳/設計レビュー。製品変更なし、重大未決なしでC1へ |
| C1 | 純domain token usage/provenance/上界/period/cohort・account別精算、SQLite G2 resource ledger、モデル能力/接続試験の新token契約 | AC77〜82、予約/claim/crash/Unknown/超過/clock。不確定値を0化しない。G2隔離fixtureへ追加し旧実行入口は未切替 |
| C2 | stamina-v1、固定capacity/energy、activityKind/keep/fatigue、回復plan/care receipt、G2永続化 | AC83〜87、5容量/3活気/不在/0/二重/失敗/モデル変更。正常生成品質は未評価。追加毎turn callなし |
| C3a | 内部の全員判断/厳密重み、native frozen cohort・有限Memory wave・atomic commit/recovery、G2 store/gateway/排他Driver/管理境界 | AC78〜89/94の内部境界。Fake/固定localhostのみ、製品入口は切り替えず混在させない |
| C3b-1 | Native Memory明示有限復旧、同一Driver停止中leaseへの接続、有限計数/生成/累積R、旧Unknown保持、新ID、段階採用/head確定 | 再評価/再承認/clock/途中中断/口座別障害/保全/有限上限を確認。製品入口は引き続き既存Alphaで隔離 |
| C3b-2 | 登録時一回評価、公開DTO/必要最小UI、App/Power/Inspectorの原子的なG2実行切替 | C3全体の統合。旧経路をrendererから到達不能にし、正常/失敗/休眠/設定/再起動とG1〜G6を確認 |
| C4 | world設定/観察gauge/care/dormancy/alert/usage/CSV、能力確認案内、旧料金/口座/Requests/legacy schema/DTO/試験撤去 | AC90〜92、DOM/CSV境界、書式/狭幅。G2新規schemaだけを製品へ残し旧ファイル非破壊を検証 |
| C5 | diagnostic-dev独立build/JSONL、既存Inspector回帰、profile操作更新・A比較、決定的長時間Fake、有限Alpha評価計画 | AC93〜94と全統合。normal/Inspector/diagnosticのDebug/Release、漏洩/rotation/障害、未実測の改善を言わない |

## 小さなRed→Greenの順序

C1は正規化内数/Unknown→world設定/period→同時予約/重複ID→facts/口座別精算→過予約/時計/休眠・意図の順。C2はレベルparser→固定容量→消費/整数回復→kind継続→care→再起動。C3は全員判断→精算後抽選→cohort不足→正常commitの冪等回復→部分失敗/中断→全員元気不足/再開→native経路のG2切替。C4はnative公開DTO/CSVを先に境界試験しUIへ接続、不要旧経路を最後に削除する。C5はtyped記録→bounded writer→観測不変性→3構成の隔離→長時間/比較。

既存試験が旧仕様を要求する場合は、対象の廃止を記録し同等の必要な安全振る舞いを新試験で置換してから削除する。通らない試験を無条件で捨てたり、Unknown/元記憶保護を弱めたりしない。通常試験はFake/ローカルのみ。

## 中間フェーズの制約

C1/C2のG2作成/操作は隔離テスト・新service内部のみ。製品起動はC3b-2まで旧の確認済み安全経路を維持し、新予算で旧gatewayを呼ぶ混在を禁止する。C3の切替後、旧API/表/fixtureはC4撤去までの一時的な実装資産であり、利用者向け互換機能ではない。C4完了時にsource/IPC/DTO/UI/schema/testsの残存検索を行い、旧会計を理由とする入力や停止を残さない。

新世代namespaceでもG1〜G6を構成ごとに再確認する。real inference gateの再利用は旧金額保護の撤去と別であり、未検証の経路をtrueへ変えない。通常のschema初期化/起動/一般設定保存で勝手にstaminaや活動LLMを呼ばず、登録時の明示した評価と専用再試行だけを許可する。

## 性能と後続Alpha

Aの1在席者/FixedClock+Random/SQLite memory/DemoGateway即時、5組×10turn、Debug/Release・計測OFF/ONを可能な限り維持する。新仕様のstaminaは事前にFakeで確定し、測定区間への作成評価を混ぜない。比較しない差分（新usage token消費/回復等）も明記する。複数在席者は別条件で、参加人数/生成call/summary/会計・commit/回復/新token判定/logの時間を記録する。span合計を重なる実経過/HTTP call数と混同しない。

C5の長時間Fakeは最低500正常ターン（失敗/休眠管理stepは別count）、3住人・5レベルの別境界試験、全3活気、休息/maintenance/care、不在、全員元気不足、世界cap/更新/Unknown/復旧、記憶圧縮、モデル変更、再起動を含める。exact expected countersとledger/頭/行動/公開timelineの整合を検証する。

実モデル評価はC5で有限計画を作成するだけ。対象接続/モデル/人数/ターン/出力/金額とtokenの二つの予算/実行期限/中止条件を提示し、別許可があるまで実行しない。活気/持続力/休息とお手入れの自然さ、疲労反復/沈黙話題固定/観察の気楽さを人間評価し、機械試験と分ける。

## C2統合実績

[PR39](https://github.com/mikoto2000/Mederium/pull/39)を通常merge5063764。隔離portの標準48項目とmain Rust598/UI80回帰が成功。[検証記録](../verification/energy-system/RUN_RESULTS.md)・[CI manifest](../verification/energy-system/CI_RESULTS.json)に受入境界を記録する。C3の実turn/G2/native安全結合、C4のUI/旧撤去、C5は未完了であり、実LLMを実行していない。

## C3の細分化（2026-12-02）

依頼3節が認める細分化を適用する。内部統合の差分が大きいため、[PR41](https://github.com/mikoto2000/Mederium/pull/41)をC3a内部基盤として検証し、製品入口の原子的な切替をC3bの別worktree/PRへ分ける。要件・採用仕様・C3全体の完了条件は減らさない。互換layerや利用者向け切替flagは追加しない。C3aのmainでは新G2実行は製品IPCへ露出せず、C1/C2と同じ隔離境界を維持する。C3b-2で新予算と旧gateway/UIを混在させず、必要最小の新公開DTO/UIを同時に切り替え、C4で表示の完成と不要旧実装の撤去を行う。実APIは別許可のまま。

## C3a統合実績

[PR41](https://github.com/mikoto2000/Mederium/pull/41)を通常merge81e6606。head a5c4b46の標準52項目がすべて成功（Rust667/ignored21、UI80、固定resource TLS6件/108 HTTP）。同一treeのmainでもRust667/UI80/境界/資料/台帳回帰が成功。[検証記録](../verification/resource-turn-integration/RUN_RESULTS.md)・[CI manifest](../verification/resource-turn-integration/CI_RESULTS.json)。製品入口は既存Alphaのままで、C3bのNative Memory復旧・登録確認/公開DTO/必要UI・App/Power/Inspector切替、C4/C5は未完了。実APIは未使用。記録追補/cleanup後にC3bの別worktreeを開始する。

## C3b進行状況

[PR43](https://github.com/mikoto2000/Mederium/pull/43)をC3b-1として通常merge2a74927。有限Memory復旧と単一Driver停止中leaseを統合し、head56ac30bの標準52項目が全て成功（Rust688/ignored25、UI80、固定resource TLS10件/125 HTTP）。[記録](../verification/resource-product-cutover/RUN_RESULTS.md)・[CI manifest](../verification/resource-product-cutover/CI_RESULTS.json)。登録時一回評価と公開DTO/必要UI、App/Power/Inspector切替はC3b-2。C4/C5と実API別許可も維持する。

## C3bの細分化（2026-12-02）

依頼3節の細分化を適用し、[PR43](https://github.com/mikoto2000/Mederium/pull/43)をC3b-1の有限Memory復旧/単一Driver統合で区切る。復旧だけでも会計・通信・候補・段階/headと中断を横断する差分となったため、独立した検証/自己レビュー/通常merge/main回帰/cleanupを行う。登録時評価と公開DTO/必要UI・App/Power/読み取り専用Inspectorの原子的G2切替はC3b-2の別worktree/PRへ続ける。要件、C3全体の完了条件、C4/C5、実APIの別許可は変更しない。旧DB互換/移行/利用者向け切替flagは追加しない。

C3b-1は最新headの標準52項目・自己レビュー・通常merge・同tree main回帰（Rust688/UI80・境界/資料/台帳）を確認した。計数記録の1024+1端点と生成上限1での途中段階保全を確認。Driverの確認/承認は通信0、再起動ではreceiptだけを返しhandleを復元しない。固定TLSでは共通lease/時計保持と精算後careも確認した。[検証記録](../verification/resource-product-cutover/RUN_RESULTS.md)。


## C3b-2進捗（2026-12-02）

[PR45](https://github.com/mikoto2000/Mederium/pull/45) draftで、許可リスト公開DTO、登録確認から一回だけのNative評価、停止中世界/モデル設定・時計/usage確認を実装中。旧Unknown隔離解除後の新usage超過をRed→Greenで修正し、違反revision別の隔離と記録障害時のNative送信閉鎖を確認した。Native lib250/ignored26、対象integration6、固定resource TLS11件/131 HTTP、Clippyが成功。Dormantで既存intentだけを保つ予算編集・入力変更の再評価と、旧Unknownを保つ明示手動更新も接続した。経路確認と操作開始epochも接続し、事前確認中の電源/Pauseで送信を開き直すRedを修正した。[局所記録](../verification/resource-app-cutover/RUN_RESULTS.md)。モデル一覧も別の有限metadata GETへ接続し、追加localhost2件/4 HTTPとClippyを確認。製品IPC/必要UI・App/Power/読み取り専用Inspectorの原子的切替と全CIは未完了。C4/C5・採用/実装中・実API別許可は維持する。

C3b-2登録の整合: Q52の作成後参加は未決のまま、現行Alphaの別招待操作を保つためG2登録/サンプルも招待待ちにした。初期参加を必要とするfixtureへ前提を明示し、全Rust708/ignored26・固定resource TLS11件/131 HTTP・Clippyが成功。旧DB互換処理は追加しない。

## C3b-2統合済みの範囲

PR45を通常merge c999e96（検証head ad01b56・同tree e6e95ee）。通常App/Power/readonly Inspector/権限/ResourceAppはG2へ切替済み。全52標準CI・実Wry Debug/Releaseの所有ダミー鍵削除・固定TLSのG2 Bearerと会計・所有HWND合成通知、main Rust717/UI101と資料回帰が成功した。[記録](../verification/resource-app-cutover/RUN_RESULTS.md)・[manifest](../verification/resource-app-cutover/CI_RESULTS.json)。各C3断面の当時の未接続記録は履歴として保持する。

次はC4の専用worktreeで活気/alert/usage/CSV/旧内部経路整理を行い、C5の独立診断・500正常Fakeターン・性能比較・有限Alpha計画へ続ける。実API/有料利用や実モデル品質・実スリープの検証完了ではない。旧DBの互換/移行は実装しない。

## C4の細分化（2026-12-02）

依頼3節に従い、C4a（PR47）は活気/残量通知/観察・お手入れ/利用量検索・CSV/保存済みusageの精算復旧で区切り、標準CI・自己レビュー・通常merge・main回帰・cleanupを行う。C4bは別worktreeで旧料金・住人固定予算・Requests・legacy schema/DTO/UI/試験を撤去する。旧catalog/Memory/transportの共有部分と安全試験を新経路の証拠へ対応させる必要があり、表示追加と別の差分として検証する。

C4bもさらに分割する。C4b-1（PR49）は旧UI/Actor/Gatewayの撤去、画像/サンプル/scroll/通知設定のG2機能保全と世界token表示の修正。共有storage全体の一括置換を行わず、C4b-2以降で旧financial graph/Memory/schemaを責務ごとに整理する。Native超過review/承認とC5は残作業として維持する。分割ごとに全CI・通常merge・main回帰・cleanupを行う。

C4b-1はPR49を通常merge ed91f2e。head dbb2820の標準48項目が成功（Rust678/UI41、Native230、現行固定TLS12、通常/Inspector Debug/Release）。同treeのmain回帰もRust678/UI41・構造/文書/境界/台帳が成功し、source worktree/branchを通常cleanupした。[結果・hash manifest](../verification/resource-retirement/RUN_RESULTS.md)。記録追補後、次のworktreeでResourceChangeの受付/CAS/不変定義と共有型を旧management/金融から切離し、段階的に旧会計とMemoryを整理する。C4全体/C5の完了条件は維持する。

C4b-2の[局所記録](../verification/resource-financial-retirement/RUN_RESULTS.md)。最初の断面でG2の7種の設定変更受付とPendingViewを旧金融の語彙から分離し、重要回帰をG2へ移して検証した。旧会計/共有Memory/schemaの残りとNative超過承認・C5は継続中。

C4b-2（PR51）は受付/CAS・共有停止確認・公開DTO/receipt・Memory入力/要求型の分離までで統合する。C4b-3以降に、G2のMemory保全試験を確認して旧金融/adapter/schemaを撤去する。Native超過review/承認・C5の残作業と、各分割の全CI/通常merge/main回帰/cleanupの条件を維持する。

C4b-2はPR51を通常merge82f7d72。head59a092eの標準48項目（Rust684/UI41、Native231、通常/Inspector Debug/Release・固定TLS12）が成功。同tree mainのRust684/UI41・構造/文書224/依存境界10/台帳/ambientが成功し、source worktree/branchを通常cleanupした。[検証・hash manifest](../verification/resource-financial-retirement/RUN_RESULTS.md)。記録追補・cleanup後、C4b-3でMemoryの保全試験から続ける。

C4b-3の[記録](../verification/resource-memory-retirement/RUN_RESULTS.md)。まず永続G2 DBのhead確定失敗/reopen/追加生成なしの保全を検証した。旧試験の原文/coverage/CAS/Unknown等を現行の証拠へ対応させてから、旧金融/adapter/schemaを整理する。未完了のNative超過承認・C5と全CI/merge/main回帰/cleanupは維持する。

要件/AC・C4全体の完了条件・C5は変更しない。C4a統合だけでC4/IMP-043完了とは扱わず、旧内部撤去を残作業として追跡する。旧DB互換/移行・有料APIの包括許可・追加利用者向け切替flagは追加しない。

C4aは[PR47](https://github.com/mikoto2000/Mederium/pull/47)を通常merge860db2e。head8cc2dc6の53標準CI成功（Rust735/UI112、Native/Inspector Debug・Release/固定localhost/文書・台帳）。同treeのmain回帰もRust735/UI112・構造/文書/台帳12/ambient4成功。[検証とmanifest](../verification/resource-operations-ui/RUN_RESULTS.md)。Known精算だけで超過guardを解除せず、C4bで旧方式撤去・残るNative復旧導線の安全確認を継続する。C5と実API別許可は維持する。


C4b-3 PR53は、G2保全の3試験と旧UI金額投影の撤去に加え、依頼者の追加承認範囲の旧Native binding/receipt/会計修復/Memory nativeを撤去する。共通通信保護を保持し、全CI・通常merge・main回帰・cleanupを検証する。旧金融/共有Memoryの残部とNative超過承認/C5を完了扱いしない。


C4b-3 PR53はhead632ca63/treeeeafd463の標準48項目を成功し、通常merge2c2dbfb。同tree mainのRust628/UI41・文書226/退役境界13/台帳/ambientを確認した。G2保全3件・旧Native会計経路と旧UI金額投影を撤去し、旧専用59試験を現行の契約へ対応した。sourceの証跡を保全して通常cleanupし、[全48ログ/main3ログのhash manifest](../verification/resource-memory-retirement/CI_RESULTS.json)を追補する。旧財務/共有Memory/旧schema残部、Native超過承認、C5は未完了として維持する。


C4b-4は[現行G2のMemory保全6件と旧26試験の対応](../verification/resource-core-retirement/MEMORY_MAPPING.md)から開始する。巨大な古い作業の明示再評価では本文を採用せずmetadataで確認し、通常Continueの読込上限を維持する。generic plannerを維持して旧Mock/金額分岐・旧復旧を撤去し、その後残る旧financial/adapter/schemaを責務ごとに整理する。C4/C5全体・実API別許可と各統合のCI/通常merge/main回帰/cleanup条件を変更しない。

C4b-4 PR55の統合範囲を共有Memoryと経路承認/資格情報の旧入口撤去で区切る。MemoryはNative/current token契約へ一本化し、旧金額復旧/Mock planner/旧SQL fallback/旧schema向けfrontier再構成を撤去した。巨大source再評価と欠損frontierの保全をG2で追加確認した。経路承認と資格情報は先に既存安全試験を現行G2へ移し、Nativeコンパイルで旧入口の未使用を確認してから単独撤去した。残る旧financial graph/adapter/schemaは後続C4bで続け、Native超過review/承認・C5を含む依頼全体の完了条件は維持する。

C4b-4 PR55は全48 CIの製品コード6c2bf61と文書追補73a663aを確認して通常merge b506bd3。mainのRust611/UI41・文書229/境界21/台帳12/ambient4と通常cleanupが成功した。[CI/main生ログのhash manifest](../verification/resource-core-retirement/CI_RESULTS.json)。C4b-5ではG2のプロセス強制終了後の保全を確認し、残る旧財務/domain/schemaを責務ごとに整理する。超過承認導線とC5は引き続き未完了。


C4b-6 [PR57](https://github.com/mikoto2000/Mederium/pull/57)は既存ledgerの超過確認/承認を、現在のNative source・Driver・通常IPC/UIへ接続する。Unknown/独立精算/通信隔離を維持し、追加通信なしの確認と承認を分ける。Native7/Driver4/台帳45/UI44・標準/狭幅12画面ケースまで成功。[検証記録](../verification/resource-overrun-review/RUN_RESULTS.md)。全CI/通常merge/main回帰/cleanupとC5は継続し、IMP-043/031の採用/実装中、IMP-026の採用/一部実装済みを維持する。


C4b-6 PR57の製品headbb7230bは標準48項目全て成功（流用0、Rust440/UI44/Native207/固定TLS12/画面12、通常/Inspector Debug・Release、Clippy）。[全生ログと画面証跡のmanifest](../verification/resource-overrun-review/CI_RESULTS.json)。通常merge/main回帰/cleanupの最終確認中で、C5の診断/長時間/性能/有限Alpha計画へ継続する。実API/LLMは0。


C4b-6 PR57を通常merge cfbe627。全48CI製品bb7230b・最終文書a513138の同一コードとmain Rust440/UI44/文書232/退役境界33/台帳12/ambient4を確認し、証跡保全と通常cleanupを完了。C4統合を完了し、専用C5 worktreeで[診断/長時間/性能/有限Alpha計画](../verification/resource-diagnostics/RUN_RESULTS.md)へ進む。実APIの追加許可は得ていない。


## C5実装/局所検証と最終受け入れ

[PR58](https://github.com/mikoto2000/Mederium/pull/58)で現在のApplication/Driverを使うdiagnostic-dev、有限typed JSONL、後処理分析を追加する。実Native/生Fake I/O/実SQLiteの500正常turnと途中close/reopen、5評価/3活気/3在席2不在/care/休息/他者効果/全員不足/Memoryを照合した。別の現在Native経路でモデル変更/World休眠と期間更新/明示停止・失敗/Unknown・秘密echoを検証し、各36正常turnのOFF/ON/実writer故障でも公開履歴/口座/Memory/Clock/RNGが一致した。管理/失敗/休眠stepを正常500へ加算しない。

[性能正本](../verification/resource-diagnostics/PERFORMANCE.md)はコード118369bで5fresh×10正常turnの4ログ条件をDebug/Releaseで実測。旧DemoGatewayと現在Nativeの検証・metadata経路差を明示し、実測なしの改善/消費削減を断定しない。計測点不足をRuntime Redで補正して全400ケースを取り直した。実LLM品質は[別の有限計画](../verification/resource-diagnostics/ALPHA_PLAN.md)のまま未実行。

現行標準48に診断Debug/Releaseのbuild/registry/namespace/profile/writer/実binary除外/障害不変性/固定TLSと実500成果物gate等を追加し、最終65項目をclean固定HEADで実行する。全CI・自己レビュー・通常merge・main回帰・証跡保全・専用worktree cleanupの実結果を確認して統合を閉じる。全DEVや実LLM品質の完了とは分ける。実API許可の再取得待ちでこの実装作業を止める計画ではない。

## 全体の統合完了

PR58を通常merge60af83e。固定head a8bbd28の全65CI成功後、文書のみe532563を統合し、同コードmainのRust444/ignored21・UI44・文書238・退役33・台帳12・ambient4が成功。93生ログ/画面/campaign成果物のhashを保全し、専用worktree/branchを通常削除した。A/B/C0〜C5の許可された実装・機械検証・全PR統合/main回帰/cleanupは完了。[全体報告](../verification/PERFORMANCE_ENERGY_REPORT.md)と[C5 manifest](../verification/resource-diagnostics/CI_RESULTS.json)。IMP-026は採用した9安全条件、031は判断参加方式変更の機械条件を完了。006/007は全DEVへ拡大せず一部実装済み、043は製品完成と未実施Alpha品質を分け検証中を維持する。実API/LLM0、有限Alpha計画は別許可/予算を要する。
