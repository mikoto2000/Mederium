# C4b-3 Memory保全と旧内部処理の撤去

base main **bceb606ccc5e283fb149009ee1c5dec792663324**。PR51/52の通常merge・main回帰・両worktree cleanup後、codex/resource-memory-retirementで継続する。R26/R29〜32・AC58/77〜94、IMP-043/026/031の関連範囲。旧DB互換/移行・利用者DBの削除・実LLM/有料APIは追加しない。C4全体/C5は未完了、採用・実装中を維持する。

## 撤去前の保全対応

旧Mockのmemory_storage試験は、金銭/住人固定口座の仕様と、今も必要な原文/確定/coverage/再起動の保全が混在している。現行のresource worker/有限復旧・固定TLS・G2保存/公開境界と対応させ、不足する保全を先に現行G2で確認する。旧金銭だけのassertを新仕様の完成証拠として数えない。SQLで準備する過去の経験は保存fixtureであり、C5の500正常ターンには数えない。

## 断面1: 記憶確定失敗後の再起動と生成重複防止

既存のG2 fixtureの準備内容を変えず、test限定で保存先を差し替えられるhelperへ抽出した。通常buildへFake選択や任意pathの入口を追加しない。既存のFakeNetworkは、現行の計数/予約/claim/受信candidate/世界・元気の独立精算を通るものを再利用する。

専用の永続G2 DBで、head更新だけを失敗させるtriggerを注入した。Fake要約生成1回・精算後に確定が失敗し、世界/元気のKnown消費と保留0、受信candidate/Accepted staging、元の原文と旧head revision0が残ることを確認した。DBを閉じて開き直しても自動開始せず、同じ原文/candidate/旧headが残る。fixtureで明示再開すると、**追加生成0・追加計数0**でhead revision1を一度確定し、元の消費を変えず、古い原文をactive memoryへ二重注入しなかった。

この新規保全試験1件とNative/検証全targets Clippyが成功した。通常frontend buildも成功。既存の安全な振る舞いを旧層撤去前にG2へ移した確認であり、製品の不具合修正や500正常ターン完了とは扱わない。新依存・schema変更・実APIなし。旧内部の撤去と残るcoverage等の保全確認、全体CIは継続中。

## 断面2: 原文coverageと要約参照DAG

現行G2メモリ内DBでprivate coverage guardを直接検証する2件を追加した。全原文を順番どおり一度だけ使う正常例と、中間要約経由の正常例を確認し、欠落・逆順・重複・部分範囲・UTF-8不正境界・不明source・hash不一致、および未来のgeneration・不正ordinal/depth・循環参照を拒否した。直接guardの試験であり、架空の精算やhead更新権限を作らない。外側の計数・精算・確定権限は既存G2 worker/復旧と断面1で検証する。

`cargo test -p mederium-desktop --lib resource_coverage_tests --locked`: **2 passed / 0 failed**。Native/検証全targets Clippy成功。raw logsは共通作業領域のcoverage-port.log/coverage-clippy.log。旧仕様の金額会計は移植せず、原文保全の契約を移した。

## 断面3: 廃止した通常UI投影を撤去

現在の通常入口はresource_playerの障害status投影とResourceMemoryRecoveryReview/Receiptを使い、Memoryの旧PlayerMemoryReview/Hold/Receipt（住人活動口座・最悪金額・旧口座の保留）には製品呼出し元がない。これらの型と変換、旧inference_evidenceを参照するtest専用notice再構成、およびそれだけを検証した4件を撤去した。現在の通常境界はC4a/C4b-1のG2投影/IPC/UIで検証する。旧金額表示を新しい製品へ再導入しない。

Continue/Reevaluateの選択型はG2でも使うため、旧金額復旧からrecovery_choice.rsへ同じ定義を移した。通常UIが内部maxSteps/maxDepthを上書きできない既存テストは保持。境界検査を先にRed（1 failure/11件）確認し、変更後11件成功。Memory unit全体は28 passed / 0 failed / 3 ignored。Native/検証全targets Clippy成功。旧財務Memory native/recovery自体はまだ撤去していない。


## 追加承認前の中断記録

[Native binding対応案](NATIVE_BINDING_MAPPING.md)に旧送信・受信証拠・金額修復・旧Memory nativeの参照先/保全契約/テスト名を記録した。自動承認レビューが削除を2回拒否し、いずれも未実行。現行G2会計一覧は旧reconciliationの関数を呼ばず、別型とresource_* tableから作ることを追加の境界試験で検証する。旧財務層の撤去全体/C4/C5は未完了。削除前のG2 unit回帰84件成功と、削除後の未検証を区別する。旧モジュールの撤去を成功扱いしない。


## 断面4: 承認済みの旧Native binding/receipt/修復の撤去

2026-12-02の依頼者の明示承認を受け、[対応表](NATIVE_BINDING_MAPPING.md)の旧金融Native binding/計数/復旧、旧transport_evidence、旧reconciliation、旧Memory nativeと専用試験を撤去した。共通transport/parser/route/credentialsとG2 Gateway/bindingは10ファイルの変更前後hash一致を確認した。旧機能だけから呼ばれたprivate helperを整理し、旧判断契約モジュールは残った歴史的試験だけでコンパイルする。新依存・schema変更・実APIなし。旧財務層の残部/共有Memory plannerの旧分岐・Native超過承認・C5は別の残作業であり、本PRの完了とは区別する。

境界試験Redは13件中1 failure、その後Greenは13件成功。cargo check全targets成功後、未使用となった旧helperを整理し、Native/proof全targets Clippy成功。全体CI前のG2回帰84件成功は撤去前baselineであり、撤去後全体CIは別途記録する。

旧ソースへの相対リンク5箇所は、削除前commit a0f0a89のGitHub履歴へ固定した。過去の設計分析と台帳の根拠を、現在の製品コードが存在する証拠へ混同しない。


## C4b-3 統合・main回帰

[PR53](https://github.com/mikoto2000/Mederium/pull/53)を通常merge **2c2dbfbb253eacbe22bfba9a2cfef8c560bfc166**。検証head **632ca63a311b18b485821aa3253dd304b1310b9c**、tested tree **eeafd4632c069c4b8b97231e9ea0ca86d3d9b3f6**。標準ローカルCI **48/48成功**。[manifest](CI_RESULTS.json)に全48ログとmainの3 raw logのbyte数/SHA-256、source5 commits、保持した共通source10ファイルとブラウザー証跡20ファイルを記録した。

| 対象 | 結果 |
|---|---|
| workspace Rust | 628 passed / 0 failed / 21 ignored、79 result summaries。0件のdoc-testを成功数へ加算しない |
| UI/実画面 | UI41件、通常・狭幅×5画面の10ケース成功 |
| Native全lib | 196 passed / 0 failed / 21 ignored |
| build/情報境界 | 通常版/InspectorのDebug・Release、registry、資格情報名前空間、通常版への切戻し、読み取り専用境界が成功 |
| profile/通信/電源 | プロファイルと分析、現行固定localhost TLS12件、所有HWND1件、Clippyが成功。C5の性能再測定とは区別する |
| 資料/隔離 | 文書226、退役依存境界13、台帳12・ambient4、supplemental/isolatedの標準stepが成功 |

旧専用試験の撤去は59件、新規G2保全は3件。削除による件数減を成功証拠にはせず、[契約の対応表](NATIVE_BINDING_MAPPING.md)と現行G2の保護を根拠とする。価格/Requests口座のassertを新仕様へ戻さない。

自己レビューでは、G2の会計一覧が旧reconciliationの関数/型を使わないこと、claim一回限り・Unknown保持・口座別精算・原文/受信candidate/旧head保全と、共通transport/parser/route/credential/G2 gateway・bindingの削除前後hash一致を確認した。新依存・schema/ライセンス変更・実LLM要求なし。レビュー/threads/commentsとheadのworkflow runsは空で、独立レビューは未実施。Documentation/Product Foundationのdisabled_manuallyを確認し、READMEで承認済みのローカルCI/自己レビュー代替運用で通常mergeした。追加承認前の自動承認拒否は履歴として保全し、依頼者の明示承認後に今回の範囲を実施した。

merge後mainのtreeは検証treeと一致し、Rust628/0/21 ignored、UI41/0、構造・文書226・退役境界13・台帳12・ambient4が成功した。全rawログと最終ブラウザーDOM/stderr20ファイルは共通作業領域へ保全した。source worktreeはclean/expected head/merge祖先/絶対pathを照合して通常cleanupし、並行model-catalogのhead f4346b65を保持した。記録worktreeは追補PRのmain回帰後に通常cleanupする。

今回のPR53範囲は完了したが、旧財務/共有Memory plannerの旧分岐/旧schema残部、Nativeの超過review/承認、C5の独立診断build・JSONL・500正常Fake・性能比較・有限Alpha計画は未完了。実LLMの品質・実スリープ・全OS・CSV dialogの人手操作も未検証であり、C4/IMP-043全体を完了扱いしない。
