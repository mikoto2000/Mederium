# 性能・不変定義・元気・世界token再設計の統合報告

**A/B/C0〜C5の許可された製品実装・機械検証・全PR通常マージ・main回帰・専用worktree cleanupを完了。実LLMによるAlpha品質と全OS/配布GUIは別途未検証。**

正本は[依頼](../development/PERFORMANCE_ENERGY_TASK.md)、[詳細設計](../design/ENERGY_WORLD_TOKENS.md)、[改善台帳](../product/IMPROVEMENT_BACKLOG.md)。実LLM/有料APIは0。旧DB移行・後方互換は依頼者の方針により実装せず、既存ファイルを削除/上書きしない新しいG2保存先で開始する。

## 統合履歴と証拠

以下のCI対象headと通常mergeは履歴として保持する。各記録は同treeのmain回帰と専用worktree cleanupを記録し、生ログmanifestへの参照を持つ。別々の記録PRがある場合は実装/追補の順。第三者レビューと自己レビューは区別する。

| Phase | PR | CI製品head | 通常merge（実装 / 記録） | 検証正本 |
|---|---|---|---|---|
| A | [#32](https://github.com/mikoto2000/Mederium/pull/32) / [#33](https://github.com/mikoto2000/Mederium/pull/33) | `8554c2b` | `0dc48c8 / 15644fb` | [結果](performance-profile/RUN_RESULTS.md) / [CI](performance-profile/CI_RESULTS.json) |
| B | [#34](https://github.com/mikoto2000/Mederium/pull/34) / [#35](https://github.com/mikoto2000/Mederium/pull/35) | `3b89ddf` | `c9c88fc / e50fd35` | [結果](immutable-definitions/RUN_RESULTS.md) / [CI](immutable-definitions/CI_RESULTS.json) |
| C0 | [#36](https://github.com/mikoto2000/Mederium/pull/36) | 設計・参照検証 | `76c0344` | [影響分析](../development/ENERGY_WORLD_TOKENS_IMPACT.md) / [詳細計画](../development/ENERGY_WORLD_TOKENS_PLAN.md) |
| C1 | [#37](https://github.com/mikoto2000/Mederium/pull/37) / [#38](https://github.com/mikoto2000/Mederium/pull/38) | `141499e` | `0b76876 / 06488ee` | [結果](world-token-budget/RUN_RESULTS.md) / [CI](world-token-budget/CI_RESULTS.json) |
| C2 | [#39](https://github.com/mikoto2000/Mederium/pull/39) / [#40](https://github.com/mikoto2000/Mederium/pull/40) | `ad202b2` | `5063764 / f04e72e` | [結果](energy-system/RUN_RESULTS.md) / [CI](energy-system/CI_RESULTS.json) |
| C3a | [#41](https://github.com/mikoto2000/Mederium/pull/41) / [#42](https://github.com/mikoto2000/Mederium/pull/42) | `a5c4b46` | `81e6606 / 1f1ffeb` | [結果](resource-turn-integration/RUN_RESULTS.md) / [CI](resource-turn-integration/CI_RESULTS.json) |
| C3b1 | [#43](https://github.com/mikoto2000/Mederium/pull/43) / [#44](https://github.com/mikoto2000/Mederium/pull/44) | `56ac30b` | `2a74927 / 411f057` | [結果](resource-product-cutover/RUN_RESULTS.md) / [CI](resource-product-cutover/CI_RESULTS.json) |
| C3b2 | [#45](https://github.com/mikoto2000/Mederium/pull/45) / [#46](https://github.com/mikoto2000/Mederium/pull/46) | `ad01b56` | `c999e96 / 1baae96` | [結果](resource-app-cutover/RUN_RESULTS.md) / [CI](resource-app-cutover/CI_RESULTS.json) |
| C4a | [#47](https://github.com/mikoto2000/Mederium/pull/47) / [#48](https://github.com/mikoto2000/Mederium/pull/48) | `8cc2dc6` | `860db2e / b8905bb` | [結果](resource-operations-ui/RUN_RESULTS.md) / [CI](resource-operations-ui/CI_RESULTS.json) |
| C4b1 | [#49](https://github.com/mikoto2000/Mederium/pull/49) / [#50](https://github.com/mikoto2000/Mederium/pull/50) | `dbb2820` | `ed91f2e / 512041d` | [結果](resource-retirement/RUN_RESULTS.md) / [CI](resource-retirement/CI_RESULTS.json) |
| C4b2 | [#51](https://github.com/mikoto2000/Mederium/pull/51) / [#52](https://github.com/mikoto2000/Mederium/pull/52) | `59a092e` | `82f7d72 / bceb606` | [結果](resource-financial-retirement/RUN_RESULTS.md) / [CI](resource-financial-retirement/CI_RESULTS.json) |
| C4b3 | [#53](https://github.com/mikoto2000/Mederium/pull/53) / [#54](https://github.com/mikoto2000/Mederium/pull/54) | `632ca63` | `2c2dbfb / 6b5efa3` | [結果](resource-memory-retirement/RUN_RESULTS.md) / [CI](resource-memory-retirement/CI_RESULTS.json) |
| C4b4 | [#55](https://github.com/mikoto2000/Mederium/pull/55) | `6c2bf61` | `b506bd3` | [結果](resource-core-retirement/RUN_RESULTS.md) / [CI](resource-core-retirement/CI_RESULTS.json) |
| C4b5 | [#56](https://github.com/mikoto2000/Mederium/pull/56) | `465ce16` | `58770a0` | [結果](resource-financial-core-retirement/RUN_RESULTS.md) / [CI](resource-financial-core-retirement/CI_RESULTS.json) |
| C4b6 | [#57](https://github.com/mikoto2000/Mederium/pull/57) | `bb7230b` | `cfbe627` | [結果](resource-overrun-review/RUN_RESULTS.md) / [CI](resource-overrun-review/CI_RESULTS.json) |
| C5 | [#58](https://github.com/mikoto2000/Mederium/pull/58) | `a8bbd28`（65/65成功、文書のみ最終`e532563`） | `60af83e` | [結果](resource-diagnostics/RUN_RESULTS.md) / [CI](resource-diagnostics/CI_RESULTS.json) |

## 製品で変わったこと

処理時間profileは通常版Debug/Releaseで起動時opt-in。WORLD/SOULは登録前に確認・変更でき、登録確定後はNative/SQLite/UIで不変。名前・アイコン・接続/モデル・PLACEは変更できる。登録済み本文を変える場合は新しい世界/住人として登録する。

世界は日次/月次/自由更新・上限なしのtoken予算を持ち、住人の元気とは別口座。元気はSOULに基づく5段階持続力の固定容量、入力+出力の消費、活気3段階の自律回復で変化する。正常な非発話・休息・お手入れは各ルールで回復し、他者のお手入れは場の効果を重複適用しない。ユーザーcareは世界内の評価済み住人に25%回復し、不在も含む。世界予算は回復しない。

元気による確率的な判断参加抽選を廃止し、決定的なE/R admissionで不足住人の判断を省略する。個別判断・最大1発話・意思/欲求/元気による発言権の重み付き抽選は維持。全員元気不足でも正常な無推論turnで回復できる。世界token admission不足では既存run intentだけを保持して休眠し、適切な予算/期間/scene更新時に再検討する。明示停止・再起動から勝手に開始しない。

通常UIはゲージ/定性的な疲労と観察中の会話/現在行動、世界利用量・残量アラート・接続/モデル別実績・安全なCSV。内部の容量/理由/Memory/行動種別を通常UI/CSVへ公開しない。超過確認は現在の同一Native source/能力を再読込して準備/承認を分け、追加通信や編集可能な上界入力を必要としない。

## 撤去と維持

撤去したのは住人別固定活動予算、requests/tokens/legacyMoneyの旧単位選択、回数元気・日次/月次元気補充、金銭上限・料金表・通貨換算/金銭互換、旧Native binding/ledger/schema/Mock復旧/旧UI金額投影。現行のテストへ対応を示してから旧試験を撤去した。恒久的な新旧選択flagや移行コードはない。

維持/再利用したのは入力上界、予約全体の事前確認、独立したWorld/Energy精算、usage根拠・版・Unknown保留、超過guard、承認付き新ID/新予約による復旧、元Memory/coverage/CAS保全、排他Driver/epoch/時計/期間保護、接続先/固定model/能力revision/credential/routeの一致、DNS pin/peer/redirect/timeout/取消/秘密echo除外。同一execution IDの自動再送は禁止。

IMP-026は旧金銭/単位互換の独立完成を終了し、必要な9安全条件をIMP-043のWorld/E契約へ統合する。モデル変更でE・持続力・世界予算を初期化しない。未採用のアプリ共通LLM設定は追加しない。IMP-031は判断参加抽選の廃止を統合し、発言権抽選を維持する。IMP-028の過去実績は履歴のまま保全。IMP-006/007は今回の限定ファイル出力と既存残作業を分け、全DEV機能完了とはしない。IMP-021の旧住人別予算前提は後継仕様を参照し未採用のまま。IMP-030は保留。

## 利用方法と未検証範囲

新規G2でローカルサンプルを確認して世界/場/住人を登録する。WORLD/SOUL確定後、世界token予算と活気を設定し、接続先・固定モデル能力/計数契約・経路承認・OSキーを準備する。持続力の評価による追加利用を確認して明示評価し、住人を招待して開始する。保存/登録/招待だけでは通信しない。旧Alphaのデータをコピー/移行しない。

通常版Releaseは起動前に`$env:MEDERIUM_PROFILE="1"`、無効化は`Remove-Item Env:MEDERIUM_PROFILE`（既定OFF）。出力は通常app-dataの`profiles/profile-{0..3}.jsonl`、診断DEVは独立simulation rootの`profiles`、Memory Inspectorは独立rootの`profiles-dev`。[性能ログ仕様](../design/PERFORMANCE_PROFILE.md)。DEV診断は[別ビルド・保存先・形式・分析](../design/DIAGNOSTIC_TRACE_FORMAT.md)を使用し、通常版から環境変数で開放できない。

分析例は`python scripts/analyze_profile.py <profile files>`と`python scripts/analyze_diagnostic.py <diagnostic files>`。親子spanの合計をturn実経過と混同せず、DEVのusage snapshotはexecution/最新版で集計する。Unknownや欠損を0や現在値から補完しない。

[有限Alpha計画](resource-diagnostics/ALPHA_PLAN.md)は別承認・予算を要し、今回実行しない。実LLM品質、自然な生活リズム、人格に沿う休息/maintenance、反復/話題、ながら観察の快適さ、他OS・配布実機GUIは未検証。容量/回復率を機械テストだけで最適としない。次の追加判断は個別の有限Alpha実行許可/料金確認であり、この作業中の再承認待ちではない。

C5性能は[最終の有限比較](resource-diagnostics/PERFORMANCE.md)と[全raw値/条件/内訳](resource-diagnostics/PERFORMANCE.json)へ記録済み。旧DemoGatewayとNativeの経路差・初回との変動を明記し、速度改善/消費削減を断定しない。全65CI成功後、PR58通常merge60af83e・main Rust444/UI44/文書238/退役33/台帳12/ambient4・専用worktree/branch通常cleanupまで完了した。[CI/main/hash/cleanup正本](resource-diagnostics/CI_RESULTS.json)。

## 完了条件と検証の範囲

| 依頼の完了条件 | 実装・検証の証拠 |
|---|---|
| Release性能計測、登録確定後のWORLD/SOUL不変 | A（IMP-041/AC70〜72）とB（IMP-044/AC73〜76）の通常merge/main回帰。C5で通常Debug/Releaseのprofileと不変定義/管理回帰を再確認 |
| 世界token予算と住人Eの分離、5持続力、3活気、正常回復と25%care | C1/C2/C3のDomain/SQLite/NativeとC4通常UI。C5は5住人/3在席/2不在・3活気・500正常・1500回復/50care・World独立精算を照合 |
| 既存判断の休息/maintenance、判断参加抽選廃止、発言権抽選維持、全員不足から回復 | AC88〜89の現行Native経路、52発話/448沈黙/256無推論、実抽選52乱数word、全員不足後の判断再開。Fakeの応答を実parser/commitへ通し、実LLMの自然さは未評価 |
| World不足休眠、条件更新時再検討、明示停止/再起動で自動開始しない | Driver・モデルrevision/能力再確認・期間更新/明示停止・実DB close/reopen、過去C4b5の実process kill保全。E回復でWorld予算は増えない |
| 通常利用量/残量alert/CSV、不要旧方式整理、情報境界 | C4通常UI/12画面ケースと退役33、保持した通信/Unknown/Memory安全性対応表。通常/Inspector/診断のDebug/Release build/registry/OSキー・実binary除外/選択 |
| 有限DEVログのファイル分析、仕様/ADR/試験/台帳整合 | R32/AC93〜94、分析11、実500成果物gate、trace OFF/ON/worker故障の不変性、全65CI/文書/台帳。新DEV分析画面は追加しない |
| 全フェーズ統合・main回帰・worktree cleanup | 上表の全PR/mergeと各manifest。C5はCI a8bbd28、文書e532563、merge60af83e。同tree main Rust444/ignored21/UI44/文書238/退役33/台帳12/ambient4成功、所有worktree/branch通常削除。他作業model-catalogを保持 |

変更要求はIMP-041/044、IMP-043のR29〜32/AC77〜94、統合対象IMP-026/031、限定DEVのIMP-006/007。各フェーズの設計判断・コミット一覧・レビュー修正・追加依存/ライセンス・回帰は上表の個別正本へ記録した。C5は新規依存/schema変更0。自己セキュリティレビューであり独立第三者レビューは未実施。Hosted CIはDocumentation/Product Foundationのdisabled_manuallyを再確認し、READMEにある継続的な全ローカルCI/レビュー代替方針で通常マージした。過去PR固有の例外承認は流用していない。

IMP-026は採用した9安全条件を現行World/E契約へ統合して完了、旧金銭/Requests互換と未採用共通LLM/default変更は実装しない。IMP-031は決定的判断admissionへの変更と発言権抽選維持の機械条件を完了。IMP-006/007は今回限定出力が完成しても一部実装済み、IMP-043は許可された製品作業完了と未実施Alpha品質を分け検証中を維持する。改訂前の現在欄/判断/残作業を台帳履歴へ保全した。

実API/実LLM呼出しは0。診断/性能計測が追加生成や計数を行うこともない。製品の明示持続力評価は初回に追加生成を使い、記憶整理や有限probe/新ID復旧は既存の目的・独立口座と明示許可を維持する。500 FakeではStamina5を含む生成823/metadata3274、記憶整理323。実際のLLM消費削減や会話品質の改善は断定しない。

追加判断が必要なのは、別の有限Alphaを実行するか、そのモデル提供状況・計数料金等を確認して個別予算/送信を承認するかである。提案予算は計画であり許可ではない。この依頼の許可された実装作業に未完了はなく、実LLM評価を無許可で埋めない。
