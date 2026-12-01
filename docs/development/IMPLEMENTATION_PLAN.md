# フェーズ別実装計画

> 2026-12-01 C0後継契約: [元気・世界トークン予算](../design/ENERGY_WORLD_TOKENS.md)。ADR0020/R29〜32/AC77〜94。A/B終了後C0→C1世界token→C2元気→C3安全なG2実行切替→C4 UI/usage/旧撤去→C5 DEV/統合比較。各独立worktree/PR/通常merge/main回帰/cleanup。 C0時点の製品は未切替であり、旧仕様の対象部分は履歴として区別する。

状態: 2026-11-28のPhase 1〜4依頼により製品実装を開始する。[総合報告](../verification/phase-0/SUMMARY.md)のCONDITIONAL GOとG1〜G6は維持する。実API利用の包括許可はない。関連全R/AC、対応は [REQUIREMENTS_TRACEABILITY](../quality/REQUIREMENTS_TRACEABILITY.md)。

## 2026-11-30棚卸しによる現在地

以下の初版計画とv0.6時点の進捗は履歴。最終main `b66f593`（当初c368e5c後のアイコン具体化/P1変更・表修正も取込）とPR #5/#6/#7/#12の統合・検証証拠を再確認し、P1〜4のWindows Alpha対象を確認した。P4の本人記憶/有限圧縮/復旧/独立DEV最小検査はmerge `5e1286f` とmain回帰まで完了。実LLMの記憶品質・macOS/Linux・配布まで完了した意味ではない。根拠とフェーズ別残件は[全件棚卸し](../quality/IMPROVEMENT_BACKLOG_AUDIT_2026-11-30.md)。

4.5Aのbuild分離と記憶検査、4.5Bの接続試験/方式判定/個別互換保護、P5の観察・管理・復旧UIは後続PRで前倒しした。各フェーズ全体の完了とはしない。全DEV/ターンファイル出力、app default/予算template/全tutorial、seed/STATE、倍率、ZIP/全画面/全OSは個別の採否・残件を維持する。現在の採否/対応状況は[改善バックログ](../product/IMPROVEMENT_BACKLOG.md)だけで管理し、本計画で独立更新しない。

現在はAlpha体験評価中。採用済み未完了の推奨順（観測とbaseline→WORLD契約確認→defaults採否後の互換範囲→P5残画面）は棚卸し報告の依頼作成用案であり着手指示ではない。IMP-030は比較だけの試験採用、IMP-029/031〜033等は未決定。新機能や品質変更を評価途中に先行実装しない。実API・利用者local推論は別途明示承認を必要とする。

## 利用者のマイルストーン（今回の承認範囲）

| Phase | 主要成果物 | 利用者ができること |
|---|---|---|
| 0 | 隔離技術検証 | 技術的実現可能性の部分確認 |
| 1 | 製品基盤 | Windows起動、世界・場・人格・接続先・モデル設定と保存 |
| 2 | ターン制御・最小O01 | モックと明示した自律会話の観察・テーマ投入・停止 |
| 3 | 会計・通信・最小観察UI | Playable Alpha。許可・安全ゲートを満たした実LLMで観察 |
| 4 | 個別記憶・圧縮・最小復旧（内部表示はDEV） | Memory Alpha。主観的な記憶と継続する日常の観察 |
| 5 | 全体UI・データ管理 | 日常利用可能なBeta |
| 6 | 品質保証・配布 | 一般公開可能な製品 |

各phaseでUI→ApplicationService→native→domain→SQLiteの動く最小経路を作る。P3はM01〜M07/I01/I02/O01/D01〜04/D10の必要部分、P4はM07/D10復旧を前倒しし、O03/O04内部表示はDEVへ分離する。全26画面、ZIP、検索、詳細意匠はP5に残す。画面ID/既存R・AC・Cは削除・再採番しない。

P2は本人が在席中に経験した直近の公開イベントを有限範囲で読み出す。P4の累積記憶を世界全体の要約で代用しない。全履歴、他者SOUL・内面・管理情報はLLMへ渡さない。

第3回レビューはM-11をP5へ引継ぎ（probeのvalidate_zipを製品に転用しない）、M-12をP1/P3の同一transaction内の口座・予約・revision・差分更新、M-13をP4のモデル別token計測、M-14をP4のfloor端数処理で対応する。記録は[第3回対応](../quality/reviews/2026-11-28-third-review.md)。

実装・自動テスト・実接続検証・人間の体験評価を別に判定する。実接続先の候補URLは利用許可ではない。自動テストはFake/loopbackのみ。有料API、許可未確認local、Linux nativeは未解放を維持する。

## Phase 0 後の実装ゲート

[ADR0012](../adr/0012-phase-zero-evidence-and-gates.md)とSUMMARY G1〜G6を追加する。P1の先行可能範囲は純粋domain/ports/fake/Windows最小基盤。G1の秘密/永続guard/atomic intent/IPC release試験まで実キー保管・実送信は不可。G2実sleep/多重起動/異常復旧まで自動連続実行を解放しない。P3 G3で全会計行列/TLS/DNS/proxy/鍵bindingを通すまでLAN例外/未検証provider/有料送信を解放しない。P2/P4 G4で記憶統合、P5 G5でportable全行列。P6前のG6でLinux glib/NOTICE/各OS実機を解決する。Linux native実行もG6の依存問題解消を先行条件とする。

有料API未検証だけでP1全体は止めない。重大機構を未検証のまま有効化することも認めない。前回AC16〜26/C16〜29に加えAC27〜31/C30〜35を所有phaseで検証する。P1 H-08/H-09の永続基盤、P3 M-08/M-09、P5 M-10の導入UXを担当。P0のprobeを製品へ無審査コピーしない。

## 順序と安全ゲート

`設計修正レビュー → P0 → P1 → P2 → P3 → P4 → P5 → P6`。P0の隔離された最小実API probeは、製品P1/P3完成前でもPHASE_0_PLANの専用許可/回数・出力・費用上限/秘密破棄を満たす場合に限り計画できる。今回呼出しなし。製品の有料利用はP1/P3安全基盤の完成が必須で、両gateを混同しない。通常CIに実キーなし。

P1で予約・不明保持・秘密・最小永続化を先行し、P3で補充/複数上限の全仕様を完成する。P5に永続化を全て後回しにするとP2の公開/課金復旧が成立しないため、P1に前倒す。これは機能追加ではなく既定の安全基盤の依存整理である。

| Phase / branch | 作業と依存 | 終了条件 / 必須検証 |
|---|---|---|
| 0 `codex/phase-0-feasibility` | 許可後、使い捨て技術検証。3OS/CPU、OS store、capabilities/CSP、sleep、モデル能力/usage/価格、E2E、installer/署名費用、ライセンスと版調査 | V01〜V12とQ03/05/08/14/15/17/31〜35の実装阻害点に判断または明示延期。T04/07/09/10の検証記録。mockと実API結果を区別し、未検証OSを成功扱いしない |
| 1 `codex/phase-1-foundation` | P0判断後にTauri/Reactひな形、3Crate、ports、定義CRUD、SQLite/migration/排他、set-only credential、gateway、全scope原子予約/口座別部分精算基盤/対象別pending revisions、allowlist IPC | AC01/08/09のmock検証、T03/04/05/07、C03/04/11。再起動Paused、保存失敗で送信禁止。実APIはまだ必須にしない |
| 2 `codex/phase-2-turns` | P1上でactor、180秒、同一snapshot、参加/発話抽選、境界テーマ/所属、最大一発話、公開commit、pause/stop | AC02〜04、C01/02/08/09、固定RNGで応答速度不依存・沈黙継続・生成失敗再抽選なし |
| 3 `codex/phase-3-budget` | P1基盤とP2利用経路上で3方式、日次/月次/手動、app/world重複上限、timezone、超過/Unknown精算UIの最小部 | AC05、C03〜05、M07口座別精算/容量固定補充/全体予算リンクUI。送信後crash・補充跨ぎ・減額/単位変更・価格不明を検証。ここまでの秘密/永続化/会計完了が有料APIゲート |
| 4 `codex/phase-4-memory` | P2/P3、本人experience、100/20%、token予算、累積/段階要約、head CAS、滞留/補充再開 | AC06/07、C06〜08。元範囲不変、他者sentinel不在、失敗/Unknownの自動再送なし、明示新ID復旧 |
| 5 `codex/phase-5-ui-data` | P1〜4、全26画面と新ID復旧/閲覧復元/手動能力設定、history検索/paging、snapshot再同期、ZIP/backup/import/初期化/削除 | AC10/11、T06/08 C09/10/12。旧archiveと別installationでgrant非復元、悪性ZIP拒否、keyboardと戻る |
| 6 `codex/phase-6-release` | 全P、3OS統合、脅威検証、性能目標実測、配布/署名、docs/notice/検証記録 | AC01〜26、T01〜10/12。実機matrixと既知制約、SBOM/checksum/署名状態。T11は予算許可がある場合のみ。公開前Q01/Q02/Q03確定 |

## 各フェーズの作業運用

1. 最新mainのclean状態と既存worktreeを確認し、専用worktree/上記branchを作る。P0も分離する。無関係な変更を破棄しない。
2. phaseの対象R/AC・未決判断を記録し、小さいTDDサイクルで進める。Redは狙った失敗と確認してからGreen、refactor後に関連回帰。安全基盤の迂回を仮実装で残さない。
3. diff/秘密/依存license/境界をレビュー、必要なformat/lint/test/buildを実行。記録に変更要件ID・結果・未検証・security findingsを残しcommitする。
4. PRに問題/変更後の動作/根拠/検証/残件を記載。対象SHAのレビューと必須CIを確認し、未解決指摘/権限不足時は未完了とする。force mergeしない。
5. merge後mainで該当回帰と必要な実機smokeを行い、merge SHAと結果を記録。未push/未保存変更がないことを確認して専用worktree/branchを削除する。

権限・remote・CI・対象OSが不足した場合、実施済み工程と未完了条件を報告して成果物を保持する。設計文書のレビュー/mergeはアプリ実装許可と同義にしない。P0結果が確定方針と矛盾する場合はOPEN_ISSUESと必要ADRで判断を求め、別技術やスコープへ無断変更しない。

## レビュー順と受渡し

最初にQ06/07/16/18/20（会計）とQ08/19/22（記憶）、次にQ12/14/17（実行/モデル）、最後にUI値域/配布を確認する。各PRのverification記録はphase、commit、OS、R/AC/テストID、実行コマンド、結果、未検証、security/依存所見を共通項目とする。テスト許可のない実API品質は「未評価」と残し、自然な会話の成立をmockから主張しない。

## 各フェーズの目的・成果物・範囲・移行条件

前表の依存/受け入れ条件と以下を一組で判定する。全phaseでWeb/WASM build/IndexedDB/OAuth PKCE/外部同期/BYOS/複数端末/PWA実装は対象外。将来技術は文書上の候補比較にとどめる。

| Phase | 目的 / 成果物 | 当該phaseの対象外 | セキュリティ確認 | 完了・次phase移行 |
|---|---|---|---|---|
| P0 | 実現性判定、V01〜V12結果・依存tag/license・改訂ADR/未決事項 | 製品ひな形/本機能。隔離実API probeは専用gate、Web試作なし | store秘密/IPC/予約/復旧、probeの秘密掃除 | Phase 0計画のblocking判定、レビュー/CI/merge後検査。成立しない安全境界はP1へ持込まず判断 |
| P1 | 製品Tauriひな形、3Crate/driver/ports、ApplicationService、fake adapter、定義/永続/キー/予約基盤 | 本格ターン/要約/全UI/同期 | native依存がdomain/engine公開型/feature componentへ漏れない、set-only秘密、保存前送信なし | 前表ACとAC14の基礎contract、commit復旧・秘密検査。P2はこの基盤でmock実行できる |
| P2 | 同一snapshotのターン/イベント/抽選、安全停止の試験群 | 予算周期全仕様、累積要約、完成UI | 私的情報の投影、最大1発話、停止後送信禁止 | AC02〜04、固定乱数/時計と異常系合格、P3用実行会計参照が追える |
| P3 | 3方式会計、周期/全体上限、補充/不明精算、会計fixture | 品質用実API実験の自動実行 | 原子予約、Unknown/価格不明/跨期間、手動精算の監査 | AC05と有料API安全ゲートの全前提。P4要約が同gatewayを使える |
| P4 | 個別記憶head/段階圧縮/滞留管理、契約試験 | 記憶直接編集、全履歴検索、関係性解析 | 本人限定入力、失敗で元範囲保持、未知段階自動再送なし・新ID復旧 | AC06/07、圧縮負荷/小文脈/枯渇後再開が通り、P5表示へ供給可能 |
| P5 | 全26画面、サンプル開始/高度設定、history、portable ZIP/backup/import、改訂mock | 新規Web/ログイン/cloud画面、PNGの今回改訂 | XSS/不正ZIP/秘密全種除外/会計巻戻し、破壊確認 | AC10/11/14/15、C10〜29。費用認識前呼出し0、通常導線/keyboard/戻る検証 |
| P6 | 3OS統合・配布/notice/SBOM/署名状態・release notes | 自動update/追加OS・CPUの無検証出荷 | S01〜09対策、依存監査/配布秘密/成果物検証 | AC01〜26と対象OS結果、重大指摘なし、release承認。将来S10〜13の未実装をMVP不具合としない |

P0詳細は[PHASE_0_PLAN](../verification/PHASE_0_PLAN.md)。NFR01を守るnative構成をP1で検証し、WASM互換性試験を全依存の出荷条件にしない。P5の利用者向け画面には内部crate/SQL/Workerの説明を増やさない。

後続実装では各phase開始時にテストリストを作り、一つの振舞いの期待した失敗を確認→最小実装→refactorを繰返す。phaseのPR単位は独立回帰可能に保ち、次phaseは先行PRのmergeとmerge後回帰を確認して開始する。

外部レビューH-01〜M-07対応の受け入れAC16〜26とC16〜29、V10〜12を各所有phaseへ追加する。P1は通信/結果/usage/口座stateを分離、P3は部分精算/訂正/補充/当選予約、P4は本文fragment/有限圧縮/明示新実行、P5はUnknown閲覧復元とMarkdown+metadataに対応。通常UIは全体予算1組、内部app/world制約は維持する。

## v0.6: Phase 4.5/5改訂計画（提案、今回実装しない）

設計調査当時はmain=P2、P3 draft、P4未開始。[当時の影響分析](POST_ALPHA_IMPACT.md)。現在地は冒頭の棚卸しを参照。従来のP4最小O03/O04通常記憶閲覧計画は置換し、M07/D10の復旧metadataとDEV内部観測へ分ける。P5「全26画面」は旧ID対応の意味に改訂、通常に内部画面を残す要求ではない。

順序: P3完成/merge/回帰→P4（head/coverage/圧縮/復旧）完成→4.5A→baseline→4.5B→採用した4.5Cを一項目ずつ→4.5D→P5→P6。設計/静的mockは先行できる。WORLD文言/独立倍率は依存を確認して小PRへ前倒し可、baseline前に品質変更を混ぜない。

| 作業単位 / branch候補 | 依存/実装順 | 受け入れ/リスク |
|---|---|---|
| 4.5A-1 codex/phase-45a-builds | P4完了、通常/DEV entry/feature/ACLの最小分離、observer/management DTO | AC39/C39。通常bundle/IPC/権限不在、復旧情報維持。identifier/storeはQ45判断が必要 |
| 4.5A-2 codex/phase-45a-traces | A-1、最小diagnostic port→trace schema→bounded writer→readonly O03/O04 | AC44/C45。同一fake結果比較、secret/容量/末尾/欠損。基盤導入後baseline取得、品質未向上でも可 |
| 4.5B-1 codex/phase-45b-evidence | P3 gateway/model contract再調査、Adapter/観測/resolver、test receiptの投影 | AC41/C41/42。上限不明ならtestも送信0、未知model名ハードコードなし。provider事後照会は実測まで未対応 |
| 4.5B-2 codex/phase-45b-defaults | B-1、Q42〜44採用→app/agent binding→migration→ZIP設計→最小M08/M04 | AC40/C40。旧個別保持、ターンrevision固定、budget copy/非互換、rollback、追加付与なし |
| 4.5C-1 codex/phase-45c-world-memory | baseline/A/B、WORLD説明/日常圧縮を別変更で比較 | AC43/C44。v1出力契約維持、本人入力/元記憶保護、実品質は予算許可後 |
| 4.5C-2 codex/phase-45c-seed | Q46採用/P4 head、任意初期summary/開始lock/復元/最小編集 | AC43。再参加/再起動/full/definitionsと既存記憶不変 |
| 4.5C-3 codex/phase-45c-state | seedとは独立採否、単一text vs3field比較、versioned schema/CAS | AC43、追加LLM0案、非当選/沈黙/error/未判断。品質不明なら不採用へ戻せる比較単位 |
| 4.5D codex/phase-45d-observation | A基盤、一時倍率/通常DEV比較/長時間評価、skipは未採用 | AC42/44、全既存回帰、費用増・容量/異常終了を評価。実API評価は別許可 |
| P5-1 codex/phase-5-design-system | mock承認後tokens/既存React component/normal DTO適用 | AC39/C46、engine意匠変更なし、keyboard/contrast/狭幅 |
| P5-2 codex/phase-5-creation | M00/M01/M02/M03/M04/I01/I02、sample/file/default/custom | AC40/C46、登録/参加/開始別、draft/有効予定値 |
| P5-3 codex/phase-5-data | O02/M05〜09/D群、ZIP codec/backup/復旧/互換 | AC10/23/39、C26/27/46、悪性ZIP/秘密/会計巻戻しなし、P3台帳対応 |
| P6 | P5/全gate、3OS、配布/権利/名称/素材/署名 | release gate、Q51、通常配布物非混入、未検証OSは未完 |

各単位で専用worktree、test list→Red→Green→refactor、小commit、PR、最新SHA review/CI、条件付き通常merge、merge後回帰、clean worktree削除。先行P3作業者の変更は取り込まず破棄しない。初期Aでは必要な情報境界/小debug UIのみ、詳細ファンタジー意匠はP5。実API予算と実装許可は別。

当時の次回案: 4.5Aの設計はレビュー可能だがP3/P4未完だった。後続でP3/P4とQ45の最小分離方式を採用・実装した。残るtrace方式/容量等は未決。設計PRをmergeしてもP4.5の製品実装へ自動移行しない。

## Phase 4後続依頼による実装範囲の更新

P3はmain f3c28b3へマージ済み。P4の[PR #12](https://github.com/mikoto2000/Mederium/pull/12)でhead/coverage/有限圧縮/復旧と、最新情報境界に必要な4.5A-1の独立DEV最小検査を前倒しした。[検証記録](../verification/phase-4/RUN_RESULTS.md)を参照。4.5A-2のtrace/JSONLは未実装。その他4.5/5には後続の先行実装があるため冒頭の棚卸しで区別し、フェーズ全体の完了や次フェーズへの自動移行とはしない。


## 2026-11-30: 活動・金銭分離の実装依頼

IMP-028/R22/ADR0015をP4後の独立改善として実装する。既存gateway/会計/DEVを再利用。default LLM/新住人template/全tutorialは従来4.5B/P5計画を維持し、方式をRequests/Tokens・費用確認→試験→方式提案へ改訂する。ZIP/JSONL/全47画面を完了扱いにしない。専用worktree、小さいRed/Green、PR/レビュー/ローカルCI/通常merge/回帰/清掃を実施する。

今回の正本: [ADR0015](../adr/0015-activity-and-money-separation.md) / R22 / IMP-028。旧3方式・料金必須の記述に優先する。


## 2026-11-30の採用追加

IMP-036 / R23 / AC55は、記憶整理の50%努力目標・生成枠分離・原因案内とモデル情報の説明を今回の専用worktreeで実装/CI検証する。元記憶・Unknown・有限予約・明示再開を維持する。

IMP-037は後続Phase 4.5/5の検証基盤としてPlaywright採用/未着手。今回導入しない。画面E2Eの対象導線、native連携の検証範囲、再現可能な架空データ、CI artifactとtraceの秘密除去を決め、独立した実装依頼後に進める。


## AODの後続候補（2026-12-01、未着手）

[設計依頼](AMBIENT_OBSERVATION_TASK.md)に対し、[設計](../design/AMBIENT_OBSERVATION_DESIGN.md)と[候補PR分割/テスト](AMBIENT_OBSERVATION_PLAN.md)を追加。観測不足の整理→固定baseline→個別の参加政策/公開行動/情景→必要時だけprompt比較とする。沈黙入力除外は最終手段として保留し、切替も実装しない。IMP-031/032/029の具体方式と製品着手は未決。既存Phaseの完了やIMP-033採用へ読み替えず、各採用後に専用worktree/小さいTDD/PR/正確なCI対象SHA/通常merge/回帰/清掃を行う。


## Phase 4.5: IMP-032 公開行動

[今回依頼](CURRENT_ACTIVITY_TASK.md)が公開行動の採用と製品着手を許可。詳細は[確定設計](../design/CURRENT_ACTIVITY.md)。snapshot/契約/原子保存/経験/観察/DEV整合を既存境界へ追加し、R27/AC59〜63で検証する。P1〜4の完了証拠は冒頭の統合記録を参照し、全Phase4.5完了へ拡大しない。専用worktree codex/agent-current-activity、TDD、PR/CI/レビュー/条件付き通常merge/回帰/清掃。実LLM品質と人間体験評価は未検証。


## IMP-042: 確認日時・期限・項目別再確認

[今回依頼](MODEL_CONFIRMATION_TASK.md)でR28/AC64〜66を採用・着手。native時刻/変更facts/legacy移行/具体エラー/実フォームを既存serviceとactorへ追加する。新規監視・推論・依存は追加しない。専用worktree、TDD、ローカルCI、PR/自己レビュー/条件付き通常merge/main回帰/清掃。実API試験の許可は別。


[性能・元気再設計依頼](PERFORMANCE_ENERGY_TASK.md)の順序を採用: A(IMP-041)→B(IMP-044)→C0(影響/詳細設計)→C1(世界token会計)→C2(元気)→C3(turn統合)→C4(UI/CSV)→C5(DEV診断/統合)。各段階は専用worktree/PR/通常merge/最新main回帰/清掃。A/Bの完了前にC0へ進まず、新旧混在を製品で有効化しない。C詳細はC0成果で決定。実LLMは未許可。


## 2026-12-01 Phase B: IMP-044

A完了後のbase main15644fbから独立worktree/PRで登録済み定義を固定。domain→native/SQLite→UI/サンプルの短いTDD、全48local CI、通常merge/main回帰/cleanupを行う。[契約](../design/IMMUTABLE_DEFINITIONS.md)、[証跡](../verification/immutable-definitions/RUN_RESULTS.md)。C0以降はBの工程終了後。過去の実装順案を今回の着手許可と混同しない。
