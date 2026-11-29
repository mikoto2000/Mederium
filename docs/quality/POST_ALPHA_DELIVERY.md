# Phase 4後仕様改訂・UI計画の納品報告（2026-11-29）

設計・モック更新とローカル検証まで実施。PR/CI/マージの実状態は末尾とPRを参照。Phase 3/4完了や追加機能の実装完了は主張しない。

## 1. 決定事項

「内部は豊かに。技術設定は簡単に。観察画面は推しの会話だけ。」を最上位原則として反映。通常版から内面/活動開始後MEMORYを直接公開せず、本人の発話による自然な自己開示は許す。DEV専用ビルドにdebug/ターンファイル出力を限定し、通常版にはIPC/権限/モジュール/収集出力を含めない。ファンタジー調・小円形封筒・常設chat入力なし・Git内改善台帳を採用。ADR0013はこの方針のみAccepted。

## 2. 提案事項

app default LLM一式の動的継承/agent個別一式、活動予算templateの作成時copy、観測metadata/resolver、Cargo feature/独立frontend/JSONL、seed/STATE、倍率、M00管理入口、細部tokens、展開型非モーダルD01。ADR0014はProposed。画像の設定値やチェック状態を承認と解釈しない。

## 3. 未決事項

Q41: P3/P4未完。Q42〜44: 継承/予算copy/非互換保存。Q45: DEV保存先/identifier/trace容量。Q46: seed/STATE契約。Q47: 元気の通常表示（管理M07へ分離推奨）。Q48: 倍率/skip。Q49: tokens/画像/dark。Q50: CI不足。Q51: 名称/商標の公開前追加調査（依頼者のCONDITIONAL GO報告、原本未確認）。Q52: 作成後参加のapp既定候補。詳細は[OPEN_ISSUES](../product/OPEN_ISSUES.md)。

## 4. 改善バックログ

[IMPROVEMENT_BACKLOG](../product/IMPROVEMENT_BACKLOG.md)にIMP-001〜026を登録。各行に分類/発生元/優先度/採否/phase/R/AC、個別本文に背景/問題/案/理由/状況/ADR/Issue/PRを記録。001速度はUX/P1/要望、002skipはUX/P3/保留、003〜007は非公開/DEV/traceの採用、008〜012は内部拡張/将来候補、013〜014は意匠/封筒の採用、015〜018は画面/画像案、019WORLD役割明確化、020〜026はdefaults/接続能力/方式判定/互換性。採否と実装・検証を別に管理する。

## 5. 既存実装への影響

[POST_ALPHA_IMPACT](../development/POST_ALPHA_IMPACT.md)はmain `253739c`と未マージP3 `329e365`の型/関数/ファイルを区別する。mainの3crate、LlmGateway/execute、energy、管理revision/driver/SQLite、service/platform/Reactを再利用。P3のnative_gateway/transport/model_contract/response_contract/plan_inference/接続test承認と専用口座を再利用する候補。P4のhead/coverage/圧縮は未実装で先行が必要。全面再実装・crate再分割なし。製品Rust/React/SQL/manifest/lockfile差分0。

## 6. LLM・予算設計

AdapterはAPI契約の解析/metadata/usage/cost、Connectionは宛先・認証・network・timeout。既存profileはsource/期限/revision付きmetadata/観測の器へ整理し、全モデルカタログ/IDハードコードを作らない。testは短い固定架空本文1要求を基本候補、metadataとは別の明示承認で専用活動口座+app/world日月4金銭制約の共通会計入口を通る。

観測は本文採否と入力/出力/合計/cache/reasoning、costの直接/単価計算/固定契約/無課金/不明を分離。usage/costがあっても事前の有限安全上界と精算根拠がなければ方式を利用不可にする。Paid上限不明/課金Unknownでは回数を数えられてもtest含め送信不可。VerifiedNoChargeで安全token条件ありならtoken/回数可、usageなしなら回数可、金額活動は対象外推奨。正式表は[LLM_INTEGRATION](../design/LLM_INTEGRATION.md)。

send intent/結果/usage/口座別精算/Unknown/永続guard/同ID再送禁止を維持。既存agentはcustom保持、未設定draftは開始不可。変更は影響preview→管理境界→turn snapshotの有効revision固定、過去execution/記憶/会計/B不変。予算は新規作成時確認・copyだけ、非互換で自動換算/補充/fallbackしない。モデル情報はAPI→根拠あるcache→manualを候補にし、価格/文脈/出力/parameterの不足と失効を通知。利用者は宛先/model/課金根拠/有限上限/方式/B/補充を確認する。実API利用0、互換性/品質は未実測。

## 7. UIデザイン

Enchanted Terrarium: paper #F8F2E7、surface #FFFCF6、milk #E5D7C3、lavender #C9BEDD、sage #A6B6A1、gold #B99A5E、ink #51443E、補助文字 #5E4B37、focus #5D4775。見出しはOS serif/柔らかなsystem、本文はOS日本語/system font、外部font通信なし。カード/イニシャル/丸い操作/線画/入力/理由statusを共通化。goldは装飾専用。

[依頼者提供画像](../ui/references/README.md)11枚を参照し、新住人v3/アプリ設定v2を優先。O01は常設sidebarを外し、場カード/住人/会話/下部操作。M00はWORLD/PLACE縦積みと住人/追加カード。M04は創作欄とdefault要約、個別radioを段階表示。M08はLLM/新住人予算を分離。M06はAPI radio/項目別結果。DEVは別HTMLの密度高いreadonly表示。

本文と補助文字を4背景で4.5:1以上、focus/Escape/Tab/狭幅390/640CSSpx、長い日英名、画像なしを検証。実OS200%/screen reader/forced colorsと全製品UIは未検証。palette/dark/画像/参加初期値は未確定。

## 8. 画面モック

[通常index.html](../ui/wireframes/index.html)、[DEV developer.html](../ui/wireframes/developer.html)をローカルブラウザで開く。通常25状態、DEV2状態。O03/O04はDEVへ移管、M00新規案、残り旧IDを引継ぐ。モック画面索引/検証操作はアプリ枠の外。

O01/O02、M00〜09、I01/I02、D01〜11を整備。封筒/非モーダルD01の開閉・受付と公開、sample/file/個別切替、接続能力6例、DEVタブ/agent filterが操作可能。検索/ZIP/本物の保存・推論/速度処理は例示だけ。候補機能は明示、製品データへ混入なし。

[版別索引](../ui/wireframes/README.md)、画像はdocs/ui/wireframes/screenshots-v06の27PNG（新規作成/編集/sample/file/custom、能力各例、390pxも含む）。旧26PNGと旧HTML/CSS/JSは履歴保全。元の依頼者PNGは未編集、製品同梱素材にしない。

## 9. Phase 4.5・5計画

[IMPLEMENTATION_PLAN](../development/IMPLEMENTATION_PLAN.md): P3完了→P4完了→Aビルド/公開境界/診断/trace→baseline→B能力/方式/defaults/移行→採用したCのWORLD/圧縮/seed/STATEを一つずつ→D速度/長時間比較→P5 tokens/全導線/ZIP/a11y→P6配布。A/B/Cを小PRへ分割し依存/AC/危険を記録。P4.5は最小UI、詳細意匠はP5。今回はその設計モックのみ。各実装は専用worktree/TDD/PR/CI/条件付きmerge/回帰/清掃、実API評価は別予算許可。

## 10. 変更ファイルと理由

以下は本改訂の一覧（画像はディレクトリ単位で列挙）。製品コードは変更しない。

| ファイル | 変更理由 |
|---|---|
| [AGENTS.md](../../AGENTS.md) | 現在の範囲/読み順/改善台帳更新規則 |
| [README.md](../../README.md) | 現在の範囲/読み順/改善台帳更新規則 |
| [docs/README.md](../README.md) | 現在の範囲/読み順/改善台帳更新規則 |
| [docs/adr/0013-observer-and-developer-builds.md](../adr/0013-observer-and-developer-builds.md) | Accepted方針とProposed方式の判断履歴 |
| [docs/adr/0014-defaults-and-capability-evidence.md](../adr/0014-defaults-and-capability-evidence.md) | Accepted方針とProposed方式の判断履歴 |
| [docs/adr/README.md](../adr/README.md) | Accepted方針とProposed方式の判断履歴 |
| [docs/design/ARCHITECTURE.md](../design/ARCHITECTURE.md) | 責務・移行・LLM/予算/復旧/秘密/DEV診断の具体化 |
| [docs/design/DATA_MODEL.md](../design/DATA_MODEL.md) | 責務・移行・LLM/予算/復旧/秘密/DEV診断の具体化 |
| [docs/design/DEVELOPER_TOOLS.md](../design/DEVELOPER_TOOLS.md) | 責務・移行・LLM/予算/復旧/秘密/DEV診断の具体化 |
| [docs/design/DIAGNOSTIC_TRACE_FORMAT.md](../design/DIAGNOSTIC_TRACE_FORMAT.md) | 責務・移行・LLM/予算/復旧/秘密/DEV診断の具体化 |
| [docs/design/ERROR_HANDLING.md](../design/ERROR_HANDLING.md) | 責務・移行・LLM/予算/復旧/秘密/DEV診断の具体化 |
| [docs/design/EXPORT_FORMAT.md](../design/EXPORT_FORMAT.md) | 責務・移行・LLM/予算/復旧/秘密/DEV診断の具体化 |
| [docs/design/LLM_INTEGRATION.md](../design/LLM_INTEGRATION.md) | 責務・移行・LLM/予算/復旧/秘密/DEV診断の具体化 |
| [docs/design/PROMPT_SPECIFICATION.md](../design/PROMPT_SPECIFICATION.md) | 責務・移行・LLM/予算/復旧/秘密/DEV診断の具体化 |
| [docs/design/SECURITY.md](../design/SECURITY.md) | 責務・移行・LLM/予算/復旧/秘密/DEV診断の具体化 |
| [docs/development/ALPHA_TASK.md](../development/ALPHA_TASK.md) | 依頼/実装根拠/後続phase・リリース条件 |
| [docs/development/IMPLEMENTATION_PLAN.md](../development/IMPLEMENTATION_PLAN.md) | 依頼/実装根拠/後続phase・リリース条件 |
| [docs/development/POST_ALPHA_DESIGN_TASK.md](../development/POST_ALPHA_DESIGN_TASK.md) | 依頼/実装根拠/後続phase・リリース条件 |
| [docs/development/POST_ALPHA_IMPACT.md](../development/POST_ALPHA_IMPACT.md) | 依頼/実装根拠/後続phase・リリース条件 |
| [docs/development/RELEASE_PLAN.md](../development/RELEASE_PLAN.md) | 依頼/実装根拠/後続phase・リリース条件 |
| [docs/product/COMPETITIVE_ANALYSIS.md](../product/COMPETITIVE_ANALYSIS.md) | 原則・要求・用語・採否/改善台帳の整合 |
| [docs/product/GLOSSARY.md](../product/GLOSSARY.md) | 原則・要求・用語・採否/改善台帳の整合 |
| [docs/product/IMPROVEMENT_BACKLOG.md](../product/IMPROVEMENT_BACKLOG.md) | 原則・要求・用語・採否/改善台帳の整合 |
| [docs/product/OPEN_ISSUES.md](../product/OPEN_ISSUES.md) | 原則・要求・用語・採否/改善台帳の整合 |
| [docs/product/PRODUCT_PRINCIPLES.md](../product/PRODUCT_PRINCIPLES.md) | 原則・要求・用語・採否/改善台帳の整合 |
| [docs/product/PROPOSAL.md](../product/PROPOSAL.md) | 原則・要求・用語・採否/改善台帳の整合 |
| [docs/product/REQUIREMENTS.md](../product/REQUIREMENTS.md) | 原則・要求・用語・採否/改善台帳の整合 |
| [docs/quality/ACCEPTANCE_CRITERIA.md](ACCEPTANCE_CRITERIA.md) | AC/試験/追跡/評価/自己レビュー・実績と未検証の区別 |
| [docs/quality/DESIGN_REVIEW.md](DESIGN_REVIEW.md) | AC/試験/追跡/評価/自己レビュー・実績と未検証の区別 |
| [docs/quality/POST_ALPHA_DELIVERY.md](POST_ALPHA_DELIVERY.md) | AC/試験/追跡/評価/自己レビュー・実績と未検証の区別 |
| [docs/quality/POST_ALPHA_DESIGN_REVIEW.md](POST_ALPHA_DESIGN_REVIEW.md) | AC/試験/追跡/評価/自己レビュー・実績と未検証の区別 |
| [docs/quality/REQUIREMENTS_TRACEABILITY.md](REQUIREMENTS_TRACEABILITY.md) | AC/試験/追跡/評価/自己レビュー・実績と未検証の区別 |
| [docs/quality/SIMULATION_EVALUATION.md](SIMULATION_EVALUATION.md) | AC/試験/追跡/評価/自己レビュー・実績と未検証の区別 |
| [docs/quality/TEST_PLAN.md](TEST_PLAN.md) | AC/試験/追跡/評価/自己レビュー・実績と未検証の区別 |
| [docs/simulation/BUDGET_ACCOUNTING.md](../simulation/BUDGET_ACCOUNTING.md) | 情報境界/defaults/会計/記憶/速度と既存規則の整合 |
| [docs/simulation/CONFIGURATION.md](../simulation/CONFIGURATION.md) | 情報境界/defaults/会計/記憶/速度と既存規則の整合 |
| [docs/simulation/EVENT_CATALOG.md](../simulation/EVENT_CATALOG.md) | 情報境界/defaults/会計/記憶/速度と既存規則の整合 |
| [docs/simulation/INFORMATION_BOUNDARIES.md](../simulation/INFORMATION_BOUNDARIES.md) | 情報境界/defaults/会計/記憶/速度と既存規則の整合 |
| [docs/simulation/MEMORY_MANAGEMENT.md](../simulation/MEMORY_MANAGEMENT.md) | 情報境界/defaults/会計/記憶/速度と既存規則の整合 |
| [docs/simulation/SIMULATION_RULES.md](../simulation/SIMULATION_RULES.md) | 情報境界/defaults/会計/記憶/速度と既存規則の整合 |
| [docs/simulation/STATE_TRANSITIONS.md](../simulation/STATE_TRANSITIONS.md) | 情報境界/defaults/会計/記憶/速度と既存規則の整合 |
| [docs/ui/SCREEN_LIST.md](../ui/SCREEN_LIST.md) | 参照画像・画面/遷移/意匠・操作可能モック・版の整理 |
| [docs/ui/SCREEN_TRANSITIONS.md](../ui/SCREEN_TRANSITIONS.md) | 参照画像・画面/遷移/意匠・操作可能モック・版の整理 |
| [docs/ui/UI_SPECIFICATION.md](../ui/UI_SPECIFICATION.md) | 参照画像・画面/遷移/意匠・操作可能モック・版の整理 |
| [docs/ui/UX_GUIDELINES.md](../ui/UX_GUIDELINES.md) | 参照画像・画面/遷移/意匠・操作可能モック・版の整理 |
| [docs/ui/VISUAL_DESIGN_GUIDELINES.md](../ui/VISUAL_DESIGN_GUIDELINES.md) | 参照画像・画面/遷移/意匠・操作可能モック・版の整理 |
| [docs/ui/references/README.md](../ui/references/README.md) | 参照画像・画面/遷移/意匠・操作可能モック・版の整理 |
| [docs/ui/wireframes/README.md](../ui/wireframes/README.md) | 参照画像・画面/遷移/意匠・操作可能モック・版の整理 |
| [docs/ui/wireframes/developer.html](../ui/wireframes/developer.html) | 参照画像・画面/遷移/意匠・操作可能モック・版の整理 |
| [docs/ui/wireframes/developer.js](../ui/wireframes/developer.js) | 参照画像・画面/遷移/意匠・操作可能モック・版の整理 |
| [docs/ui/wireframes/index.html](../ui/wireframes/index.html) | 参照画像・画面/遷移/意匠・操作可能モック・版の整理 |
| [docs/ui/wireframes/script.js](../ui/wireframes/script.js) | 参照画像・画面/遷移/意匠・操作可能モック・版の整理 |
| [docs/ui/wireframes/style.css](../ui/wireframes/style.css) | 参照画像・画面/遷移/意匠・操作可能モック・版の整理 |
| [scripts/check_docs.py](../../scripts/check_docs.py) | 文書契約/モック操作・視覚検証の再現 |
| [scripts/test_wireframes.cjs](../../scripts/test_wireframes.cjs) | 文書契約/モック操作・視覚検証の再現 |

画像追加: docs/ui/wireframes/screenshots-v06/*.png（27枚、ブラウザ表示の検証証拠）、docs/ui/references/*.png（11枚、依頼者参照原本）。docs/ui/wireframes/legacy-v05/{index.html,script.js,style.css}（旧構造を保全）。既存screenshots/*.pngは変更なし。

## 11. 検証結果

[POST_ALPHA_DESIGN_REVIEW](POST_ALPHA_DESIGN_REVIEW.md)にコマンド/Red/Green/環境/自己レビュー/安全性/未検証を記録。Rust64成功3スキップ、UI7成功、文書/製品境界/build/format、隔離決定論18+3、mock Chromium操作/27画像/外部通信0/contrastが成功。後続画像の差分後はmock/文書/差分検査を再実行。製品コード不変のため同じRust/UI回帰を無意味に反復しない。実API品質/将来AC/3OS/debug製品buildは未検証。新製品依存なし、検証環境Playwright1.62.1 Apache-2.0を利用、素材ライセンスの未確認画像は製品assetへ転用しない。

## 12. Git作業

branch: codex/post-phase4-design。base: 253739c。worktree: F:/project/mederium/.worktrees/post-phase4-design。調査commit: 574f7a2。設計/モックcommit: 4cfee00。PR: [#8](https://github.com/mikoto2000/Mederium/pull/8)。報告追記commitを含む最終先端はPRのcommit一覧を参照。

GitHub Documentation/Product Foundationはいずれもdisabled_manually、main保護ルール取得はプラン制限HTTP403。CI成功/必要reviewを未確認のまま強制mergeしない。P3 PR #7のCI代替許可をこのPRへ流用しない。マージ/マージ後回帰/worktree削除は未完了として成果を保持、元のmain/Phase 3 worktreeを破棄しない。

## 13. 次回実装の準備

4.5Aの方針・具体案・AC・影響箇所はレビュー可能。**現状ではP3/P4未完のため4.5Aへ実装着手できる状態ではない。** 先行phase完了と最新コードの再調査、DEV具体方式Q45の採否、今回設計PRのレビュー/CI条件解消を要する。具体候補の採用と追加製品実装は次の依頼で決める。実LLM/有料APIには別途明示許可/予算が必要。

Git最終照会（4cfee00時点）: base main=253739c、正しい専用head、open/未マージ、競合なし（mergeable=true）。workflow runs0、commit statuses0、PR review0。自動生成のmerge候補SHAはマージ済み証拠と扱わない。CI/必要review未確認を理由にmergeを保留。worktreeとbranchを保持し、マージ後回帰/清掃は未実施。

## 後続依頼によるCI代替とマージ判断（2026-11-29）

上記のCI不足による保留は初回報告時点の履歴。後続依頼で、GitHub Actionsを停止したまま、ローカル検証とレビューを代替として問題がなければPR #8の通常マージ・マージ後確認・専用worktree削除まで行うことが明示承認された。Actions/保護ルール/支払設定を変更せず、管理者強制マージを使用しない。

最新main 253739cとPR head dc5ff93を照合し、競合なし、未解決review thread/変更要求なし、製品Rust/React/SQL/manifest/lockfile差分なしを再確認。自己レビューでは採用方針/Proposedの区別、通常/DEV情報境界、接続testの有限予約・Unknown・新ID復旧、旧予算/記憶を保つ移行、モックの無通信/安全なtext表示、要件/AC/試験の対応を確認し、マージを妨げる指摘なし。独立した第三者レビューを受けたとの主張はしない。

最終コミットのローカル回帰で文書/製品境界/整形/build、Rust/UI、隔離決定論、Chromiumモック操作を再確認してから、head SHAを条件に通常マージする。マージ後はmainで再検証し、専用worktreeと作業ブランチだけを削除する。マージコミット/確認/清掃の最終結果はPRの状態と作業記録・完了報告で示す。実API/実LLM/実キー利用は0を維持する。

後続依頼のマージ前検証結果: Rust64 PASS/3 ignored、UI7 PASS、frontend build/format、文書99件/製品境界、隔離決定論18+3、Chromium操作/contrast/狭幅/外部通信0、mock source整形、git diff --checkがすべて成功。製品コード/lock差分0、自己レビューのblocking指摘0。GitHub Actionsは停止のままでCI成功とは報告しない。
