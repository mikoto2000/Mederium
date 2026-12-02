# C4b 旧内部方式の撤去と安全境界の保全

base main `b8905bb3cbc99c083605c712e459359be806038e`（C4a PR47/48のmain回帰・cleanup完了後）。専用codex/resource-retirement。R29〜32・AC77〜94の関連範囲、IMP-043/026/031。旧DB互換・移行・自動削除を追加せず、実LLM/有料APIは呼ばない。C4b/C5全体は継続中。

## 断面1: G2から旧モデル料金・HTTP構成への依存を外す

G2の能力読取りが、料金契約ストレージ内のprofile lookupを参照していた。ID/JSON revisionと保存列revisionの一致を検証する同じlookupをcatalogへ移し、G2から料金層をimportしないようにした。旧層も撤去まで同じhelperを使い、読取り処理を重複させない。G2のbinding/probeが参照していた実通信ready定数もG2 gatewayへ移した。値とPhase 3の根拠は変えず、Native gateを緩めない。

依存境界試験2件（3つの違反）のRedを確認し、移動後に成功。既存token能力2件、G2 source binding5件、Native全targets Clippyが成功した。旧層の子moduleが親から暗黙に受けていたProfileDto importは明示化し、通常libも検証した。新依存・DB変更・追加LLM要求なし。この境界試験を標準CI/hosted定義へ追加し、現時点のローカル標準は54項目。

## 撤去時に保つ対応

| 旧層の範囲 | 今回の扱い・保持する証拠 |
|---|---|
| 料金/住人固定口座/Requestsと旧UI・DTO・schema | 製品から撤去。C4a時点の735件等は旧試験込みの履歴であり、新しい試験件数を偽装しない |
| 予約・Unknown・口座別精算・承認付き新ID | C1/C2/G2の資源会計・Native固定TLSと復旧試験へ対応させて保持 |
| 時計・期間・乱数・公平な抽選 | 純粋な時計/period・G2全員判断/LCM整数抽選と差替えportを保持 |
| catalog・経験の許可リスト・Memory | 共用型/保存処理を抽出し、元記憶/headと全必要job確定の境界を保持 |
| HTTP・認証・結果 | G2が使う固定経路/DNS/TLS/中断/headers/usage/echo検査を保持し、旧実行の権限構成だけを撤去 |
| 観察・狭幅・沈黙・復旧 | 実ResourceApp/adapterへ既存回帰の必要範囲を移してから旧画面試験を撤去 |

通常の超過保護は回復/上限変更で解除しない。残るNative復旧導線と残量/超過の表示を、確定設計と照合してC4の仕上げで確認する。C5のDEV JSONL/500正常Fakeターン/性能再測定/有限Alpha計画と、人間による実品質評価は未完了。

## 断面2: 旧UI試験をG2へ移す前の機能保全

R26/R16・AC58、IMP-040/044/047とR29の回帰。旧画面に対するicon試験をG2へ移すと、G2の住人編集に画像取込み部品がないRedを確認した。既存AvatarPicker/Nativeの画像検証を再利用し、画像の保存/削除と、decode中の送信禁止を接続した。SOULは登録後の元本文を使い、画像変更で書き換えない。サンプルもG2の確認画面で本文を編集できないことをRedで確認し、WORLD/PLACE/3人のSOULを登録前に編集して一括確定する既存契約を戻した。

世界設定に残量通知の有効/無効と0〜100の閾値を接続した。Nativeの既存保存/実変更revisionを使い、料金上限とは分ける。上限なしは明示同意必須、有限capは大整数文字列のまま送る。

沈黙の表示試験を実ResourceObserverへ移し、閲覧位置保持と末尾追従も実ResourceAppへ移した。末尾追従の描画競合がブラウザーで再現したため、旧画面と同様に描画前のlayout effectへ揃えた。fixtureの再読取りも、実Appが処理するvisibilitychangeへ揃えた。失敗した試行は残し、待機時間を増やして隠していない。

撤去前の全UI **114/0**、実ResourceApp/adapterの **2幅×5画面=10ケース** が成功。通常/Inspector frontend buildと分離check・Prettier成功。画像decode中の早期submit/二重保存/削除、SOULのDOM改変、サンプル編集と一括登録/登録後固定、scroll、通知設定/上限なし、CSV/精算復旧と外部送信なしを確認した。これは架空portのUI試験であり、Native正常ターン500件や人間の実機操作の代替ではない。新依存・追加LLM/実APIなし。

旧UI/旧専用fixtureの撤去は次の断面で行う。参照元の旧実装の証拠リンクは、存在をgit objectで確認した撤去前commit b8905bbへ固定し、実装履歴を消さない。

## 断面3: 旧UIの並行コンパイルを撤去

通常/Inspectorの2 entrypointから到達するmoduleを検証し、切離された旧UIもtscがコンパイルしているRedを確認した。G2の機能保全後に旧UI19 module、旧方式専用の16試験ファイル（73件）、旧専用ブラウザーscript/fixture各5を撤去した。共用AvatarPicker・ActionDialog・沈黙投影・Inspectorは保持した。icon3件/沈黙4件はG2へ移して存続し、現行UIは **41/0**。旧方式の114件と現在の41件は対象が異なるため、同じ試験件数として扱わない。

G2実画面10ケース、到達性を含む境界3件、通常/Inspector build・分離check・文書・Prettierが成功。現在の回帰入口をtest:resources-uiへ集約し、旧専用5stepを標準から除いたため現時点で49項目となる。過去C4aの53項目/試験実績は履歴として保全する。旧ソース参照21ファイルは削除前commitで存在を確認し、3文書の証拠リンクを固定した。新依存・実APIなし。

Rustの旧実装/旧schemaはまだ撤去しておらず、全体CI・統合とC5は継続中。

## 断面4: Powerの旧Actor依存を分離

旧Actorの責務とG2の代替を[対応表](DRIVER_MAPPING.md)に記録した。PowerEventをruntimeへ移し、製品Power adapterから旧Driver参照を外した。旧ActorのHWND fixtureだけはtest/windows限定の変換を置き、旧試験を壊さない。境界4件、Power unit2件、所有HWNDへの合成通知1件、全targets Clippyが成功した。実スリープ・実LLMは行っていない。

複数moduleとstorage全体の一括置換は自動承認レビューで拒否され、実行していない。共有処理の対応表、小さな変更、段階的な検証を先に行う方法へ切り替えた。旧Actor本体と他の旧層はこの断面では保持している。

## 断面5: 旧Actorを撤去

Power分離後、旧driver moduleの呼出し元が残らないことをcrates/verificationで再確認し、対応表に従って13 source fileを撤去した。共有storage/Memory/transportは保持した。この撤去で未使用になった旧turn予約・HWND fixture・旧計数完了/推定関数・permit分解・ready別名だけを削除した。残る旧方式試験から参照する補助関数はtest限定へ移し、未使用警告の抑制は加えていない。G2の正本・Unknown保持・現行のMemory計数は変更しない。

コンパイル境界のRed→Green（5件）、旧Actor除外後のheadless **224/0/22 ignored**、補助整理後のNative構成 **230/0/22 ignored**、Native/検証全targets Clippy、文書222件のcheckが成功した。旧Driverに含まれた試験・A性能基準は撤去前履歴へ固定し、C5のG2再測定を成功扱いしない。2文書の旧Actor参照6 pathはGit objectで存在を確認してb8905bbのリンクへ変更した。新依存・実通信なし。旧会計/Memoryの残りとC5は継続中。

## 断面6: 利用可能量・超過・保留不足と消費率

通常DTOのavailableが負数になるRedを確認し、利用可能量を0以上へ投影した。原本のC/Hや符号付き残量は保持し、確定済み超過max(C-cap,0)と保留による不足をNativeのi128で区別する。消費率C/capはbasis pointsの文字列で渡し、UIはBigIntで小数2桁を表示するだけとした。上限なしの率/残量/超過はnullで、0%に見せない。これは世界トークンだけの表示であり、元気の数値/率は追加しない。

巨大な2期間の保留・i64を超える負数・通常残量・保留だけの不足・確定超過・上限なしを検証し、Native通知/投影7件、UI41件、実画面2幅×5ケース、frontend build、Native/検証全targets Clippyが成功。UIの率欠落もRedを確認した。会計/通知receipt/停止条件を変更せず、実LLM・新依存なし。

## 断面7: 旧NativeGatewayを撤去

[対応表](GATEWAY_MAPPING.md)で旧試験から現行の送信・結果・usage・保留・新ID復旧への対応を確認した。通常の呼出し元がない旧NativeGateway/旧count TLS fixture/旧専用integration試験を撤去し、旧input_count内のGateway専用2件も整理した。共有transport/認証/headers/routeは保持する。実行権限無効化/中止でDNS・要求・claimを作らない試験を現行Gatewayへ追加した。旧Gatewayだけが呼んだgetter/endpointを削除し、旧方式試験が必要とする補助はtest限定とした。

境界のRed→Green（6件）、新しいNoNetwork試験1件（2状態）、Native/検証全targets Clippy、現行固定localhost TLS **12/0** が成功。旧Gatewayの7件・旧input_count内2件・旧count TLS1件は撤去した対象であり、現行試験へ加算しない。CIから旧TLSだけのstepを外し、現行標準は48項目。新試験の最初のcompileでscope import/SQLxの動的SQL禁止を検出し、静的SQLへ修正した。実LLMや外部通信なし。

## C4bの分割と残作業

PR49をC4b-1（旧UI/Actor/GatewayとG2機能保全）として統合検証する。共有storage/Memory/旧financial graphの撤去はC4b-2以降で、各責務と代替試験を確認して進める。Native超過承認導線・C5も未完了であり、このPRだけでC4/IMP-043を完了にしない。

## C4b-1の統合・main回帰

[PR49](https://github.com/mikoto2000/Mederium/pull/49)を通常merge **ed91f2edce2163a9ce9ac1f99401fe0c6ec7683a**。最終head **dbb28207b61ce3f51c6e61b3d14f3a6b8ee15f2d**、tested tree **29f8f016de9c88319d4572a2374efbbdc7c9e18e**。標準ローカルCIは一回の通し実行で **48/48成功**。全ログのbyte数/SHA-256・9 source commit・main回帰は[manifest](CI_RESULTS.json)へ記録した。

| 対象 | 結果 |
|---|---|
| workspace Rust | 678 passed / 0 failed / 21 ignored（80 result summaries、doc-testの0件を成功件数に加算しない） |
| UI / 実画面 | 41 passed、実ResourceApp/adapterの通常・狭幅×5画面=10ケース |
| Native全lib | 230 passed / 0 failed / 21 ignored |
| build/分離 | 通常とInspectorのDebug/Release、通常版への切戻し、登録/CSP/資格情報/読取り専用境界が成功 |
| profile | 通常/Inspector・Debug/Releaseの各9 passed / 1 ignored、分析試験成功。C5のG2性能再測定ではない |
| 通信/電源 | 現行固定localhost TLS12件、所有HWND通知、全targets Clippyが成功 |
| 文書/台帳/隔離 | 文書223件、台帳・ambient・supplemental・isolatedの標準stepが成功 |

GitHubのDocumentation/Product Foundationがdisabled_manuallyであること、当該headのworkflow runsが空であることを確認した。READMEの承認済み代替運用に従い、ローカルCIと自己レビューで通常マージした。レビュー/threads/commentsは空で、独立レビューは実施していない。自己レビューでは予約/送信前後/Unknown/新ID復旧/元Memory/画像検証/通常情報境界を確認し、未解決の重大指摘はない。新依存・ライセンス変更・実API呼出しなし。

source commitの途中で削除済みpathをgit addへ渡したため、3f21008は削除だけを含んだ。直後のdbb2820で登録解除等の残りを揃えた。48項目はこの最終headに対して実行したものであり、中間commitをビルド確認済みとは扱わない。

merge後のmainはtested treeと一致し、Rust **678/0/21 ignored**、UI **41/0**、構造・文書223・撤去境界6・台帳12・ambient4が成功した。main-contracts-observed.jsonはツールで確認した結果の要約であり、生のshell transcriptではない。Rust/UIのraw logとはmanifestで区別する。

source worktreeはclean/expected head/merge祖先/絶対pathを確認して通常削除し、ローカルcodex/resource-retirementも通常削除した。ブラウザーの最終DOM/stderr20ファイルと全raw logを共通作業領域に保全した。並行model-catalogのhead f4346b65は保持した。この記録worktreeは追補PRのmain回帰後に通常cleanupする。

残りはC4b-2以降の旧financial graph/shared Memory/schema整理、Native超過review/承認、C5の独立診断build/JSONL/500正常Fakeターン/性能比較/有限Alpha計画。実LLM品質・実スリープ・全OS・実CSV保存dialogの人間による操作は未検証。採用・実装中を維持する。
