# C4b-2 旧会計と共有処理の分離

base main **512041d42eefe719fd602f6cb27c60d8ae4e001e**。C4b-1のPR49/50・main回帰・source/record worktree cleanup後、codex/resource-financial-retirementで継続する。R26/R29〜32、AC58/77〜94の関連範囲、IMP-044/043/026/031。採用と実装中を維持し、C4全体/C5の完了とは扱わない。旧DB互換・移行・自動削除・実APIを追加しない。

## 断面1: G2の設定変更受付

G2のResourceChangeは安全な7種だけだが、受付時に旧management::Changeへ変換し、金融コマンドも扱う受付へ渡していた。旧層を撤去する前に、現行G2のプールで7種だけを受付する処理へ切り離した。旧金融の受付・試験はこの断面では保持する。

| 保持する契約 | 現行の検証 |
|---|---|
| 対象ごとの受付順/preview、受付・反映の両revision、再起動 | G2用に移したFIFO/target/CAS/restart試験。保存だけで開始しない |
| 二重受付 | 正規化前の元要求と両revisionをfingerprint化。反映前後の完全一致だけを再利用し、同じ正規化結果になる別要求もConflict |
| 失敗と独立性 | savepoint、依存した変更のDependencyFailed、無関係な対象の反映、実値へのpreview rebaseを検証 |
| WORLD/SOUL不変 | 登録済みだけでなく受付済み未反映の本文も固定。直接DTOとqueued変更の両方、名前変更を検証 |
| 通常の語彙/情報境界 | 旧6種の金銭/Mock commandをDeserializeしない。PendingViewは安全な共有DTOへ移し、旧層が再exportする |

既存試験の重要契約を先にG2へ移した5件が成功することを確認してから、旧層への依存を境界試験のRedで確認した。新受付と適用側は同じtyped revision更新を使う。Greenは境界7件、G2/旧管理/不変定義のintegration計20件、Refactoring後のG2受付5件と既存G2管理2件、Native/検証全targets Clippy。通常frontend buildも成功した。新依存・schema変更・追加LLM要求・実通信なし。

旧storageの構築/予約/精算、旧金融module、共用Memory/transportの残りは未撤去。Native超過review/承認とC5の独立診断build/JSONL/500正常Fakeターン/性能比較/有限Alpha計画も未完了。後続の整理は責務と代替試験を対応させ、少しずつ検証する。

## 断面2: 共有の停止境界

旧budget_definitionsにあった停止確認は予算を参照せず、checkpointの停止/一時停止、実行意図なし、未完了ターンなしを確認していた。先にG2 schemaで7状態×意図2通り×未完了2通りの28組合せとtotal_changes不変を確認し、金融定義への依存を境界試験のRedで確認した。同じSQL/判定をstorage/lifecycleへ移し、登録・持続力・probe・資格情報・routeと旧層の参照を更新した。旧名の互換aliasは追加しない。

境界8件、移動後の28組合せ1試験、全headless lib **225/0/21 ignored**、実Native registry3件、Native/検証全targets Clippyが成功した。この読取り確認は送信許可ではなく、既存のlease/電源/時計/Unknown/route/有限承認は各呼出し元で保持する。旧storage全体の上書き・schema変更・追加LLM/実通信は行っていない。

## 断面3: 許可リストと公開receiptを旧turn adapterから分離

G2が旧turn adapterから参照していた本人経験の許可リスト、公開event/所属/themeの3 DTO、テーマ受付と2 receipt helperをscene_storageへ移した。G2のturn/管理/payload/playerは新しい共有moduleを直接参照する。旧turn adapterは残る旧試験のために再exportするが、通常側はその確率的参加・固定元気・Mock口座の処理を参照しない。helperのSQL/JSON・transaction境界は変えず、他の本文を通常画面へ返す機能も追加しない。

5箇所の依存違反のRedを確認し、移動後は境界9件が成功。G2 turn7件・現在の管理5件、実payload3件・player情報境界3件、Native/検証全targets Clippyが成功した。最初のpayload試験はlib filterが誤って0件だったため証拠に数えず、integrationの正しい入口で3件を確認し直した。新依存・schema変更・実APIなし。旧adapter本体・旧金融/Memoryの整理は引き続き未完了である。

## 断面4: 記憶入力と要求型の共有境界

計数用/要約用の2つの入力builderをmemory/payloadへ移し、入力だけを持つPurpose/Requestをengine/inferenceへ移した。G2のMemoryは旧Native会計/Gatewayから入力を組み立てない。旧経路に必要な再exportはその経路を撤去するまで保持する。新しいadapter・backend選択・通信許可・会計処理は追加しない。

3箇所の依存Red→Greenで境界10件が成功。現行Memory worker/有限復旧 **7/0/3 ignored**、payload3件、Engine21件、Native/検証全targets Clippyが成功した。Gitの移動前commitと比較し、2 builder本文と要求型定義がそのまま一致することも確認した。生成内容・出力上限・UUID生成箇所・計数/生成回数を変更せず、実LLMや追加依存なし。

このPRは共有境界の切離しまでで区切り、全CI・自己レビュー・通常merge・main回帰・cleanupを行う。次の断面ではMemoryの保全試験をG2へ対応させ、旧金融/adapter/schemaを撤去する。Native超過review/承認とC5も残し、C4/IMP-043の完了にはしない。

## C4b-2の統合・main回帰

[PR51](https://github.com/mikoto2000/Mederium/pull/51)を通常merge **82f7d7272a040421792544d985d6f9a0735ddae5**。最終head **59a092ec7b46ea9e64f420bf0c9a7c16355ca515**、tested tree **83db38e1b7e9996abc3d244de405993aa445ea38**。一回の標準ローカルCI **48/48成功**。全48ログのbyte数/SHA-256・4 source commit・mainの3 raw logを[manifest](CI_RESULTS.json)へ保存した。

| 対象 | 結果 |
|---|---|
| workspace Rust | 684 passed / 0 failed / 21 ignored（81 result summaries、0件のdoc-testを成功数に加算しない） |
| UI/実画面 | 41 passed、実ResourceApp/adapterの通常・狭幅×5画面=10ケース |
| Native全lib | 231 passed / 0 failed / 21 ignored |
| build/情報境界 | 通常/Inspector Debug・Release、通常版への切戻し、registry/資格情報/読み取り専用境界が成功 |
| profile/通信/電源 | metadata-only profileと分析、現行固定localhost TLS12件、所有HWND、Clippyが成功。C5の性能再測定とは区別する |
| 資料/台帳/隔離 | 文書224、退役依存境界10、台帳/ambient、supplemental/isolatedの標準stepが成功 |

GitHub reviews/threads/commentsは空で、独立レビューは実施していない。自己レビューでは原要求fingerprint・両revision・未反映定義の不変化・対象独立性・許可リスト・元Memory/Unknown保持・送信権限と共有dataの分離を確認した。移動はtransactionやHTTPの境界を変えず、未解決の重大指摘はない。Documentation/Product Foundationのdisabled_manuallyと当該headのworkflow runsが空であることを確認し、READMEの承認済みローカルCI/自己レビュー代替運用で通常mergeした。新依存・ライセンス変更・実LLM要求なし。

merge後mainのtreeは検証treeと一致し、Rust **684/0/21 ignored**、UI **41/0**、構造・文書224・依存境界10・台帳12・ambient4が成功した。このphaseはmain-contracts.logもraw出力として保存した。

source worktreeはclean/expected head/merge祖先/絶対pathを照合して通常削除し、ローカルcodex/resource-financial-retirementも通常削除した。全raw logと最終ブラウザーDOM/stderr20ファイルを共通作業領域へ保全し、並行model-catalogのhead f4346b65は保持した。記録worktreeは追補PRのmain回帰後に通常cleanupする。

次はMemoryの原文/coverage DAG/確定失敗/restart/重複生成防止の保全試験を現行経路へ対応させ、残る旧金融/adapter/schemaを整理する。Native超過承認、C5の独立診断build/JSONL/500正常Fake/性能比較/有限Alpha計画、実LLM品質・実スリープ・全OS・CSV dialogの人間による操作は未完了であり、C4/IMP-043を完了にしない。
