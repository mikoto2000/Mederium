# Phase 4後改訂: 実装調査と影響分析

調査日: 2026-11-29。設計対象の基点は最新取得済み main `253739c`。Phase 3の参照先は別worktreeのclean HEAD `329e365`、[draft PR #7](https://github.com/mikoto2000/Mederium/pull/7)。後者は未マージの参考実装であり、本PRへ取り込まない。以後の変更は実装開始時に再調査する。

2026-11-29後続更新: native計数/生成のbinding・候補準備・見積り/承認/復旧と最新最小観察UIを[PR #7](https://github.com/mikoto2000/Mederium/pull/7)へ実装し、[公式計数/生成の限定実機試験](../verification/phase-3/COUNTED_PROVIDER_TRIAL.md)も精算/キー削除まで合格した。自己管理LLMの製品10推論とは別の証跡である。[実行記録](../verification/phase-3/RUN_RESULTS.md)と同PRの対象SHAで最終CI/レビュー/マージを追跡する。通常DTOから元気と個別の処理段階を除き、中央モーダル/円形封筒を反映。以下の329e365比較表は履歴であり、現在の未実装一覧とは区別する。Phase 4は未開始。

## 完了状況

| Phase | 証拠 | 判定と残件 |
|---|---|---|
| 1 | main、PR #5、verification/phase-1/RUN_RESULTS.md | 製品基盤はマージ済み。対象OS/安全gateの制限は継続 |
| 2 | main `253739c`、[PR #6](https://github.com/mikoto2000/Mederium/pull/6)、verification/phase-2/RUN_RESULTS.md | Windows x64の固定mock観察をマージ済み。実LLM/記憶Alphaの完成を意味しない |
| 3 | PR #7、最新RUN_RESULTS/LIMITATIONS/TEST_LIST、COUNTED_PROVIDER_RESULT | 3方式の製品統合と限定実接続検証を実施。最終SHAのCI/レビュー/マージはPRを参照。過去の限定許可を再利用しない |
| 4 | mainにmemory head/jobの製品実装なし、PR #7もPhase 4未開始と明記 | 未開始。隔離probeの要約試験を製品実装と扱わない |

依頼名の「Phase 4 完了後」は改訂の適用目標であり、現状の完了証明ではない。設計とモックは今作成できる。Phase 4.5の製品実装は先行Phase完了・採否・別依頼を条件とする。

## コード上の対応

パスはリポジトリルート相対。mainとP3参照を区別する。行番号は更新で変わるため型/関数も示す。

| 対象 | mainで再利用する資産 | P3 `329e365` の追加資産 | 必要な差分 / 不要な変更 |
|---|---|---|---|
| LLM所有者 | domain/src/configuration.rs `Agent.model_profile_id`、desktop/src/catalog.rs `AgentDto`, `ProfileDto`, `normalize_profile` | desktop/src/model_contract.rs `ModelContractDto`, `ValidatedModelContract::estimate/estimate_from_count` | app defaultとagent bindingを追加。接続/認証所有者をagentへ移さない |
| Application設定 | catalog.rs `Catalog`、management.rsの対象revision、migrations/0002_configuration.sql | budget_definitions/periods/timezoneのapp/world設定 | app singletonにdefault参照/作成用budget template。JSON内外FKの整合を維持 |
| Adapter/HTTP | engine/src/gateway.rs `LlmGateway`, `execute`, `Purpose::ConnectionTest`, `FakeLlm`。mainには実provider parserなし | desktop/src/native_gateway.rs、transport.rs、route_policy.rs、credential_lease.rs | HTTP/キー/許可/pinを共用。OpenRouter cost解析は新規候補。会計をadapterへ複製しない |
| 使用量・費用 | main Responseはtext/account_targetsのみ。正規化の製品完成なし | response_contract.rs `parse_chat_response/parse_responses_response`, domain/src/budget/pricing.rs `TokenUsage`, `Pricing::reservation_bound/settlement_money` | 部分usage/内数/費用根拠を観測結果へ投影。浮動小数点会計を導入しない |
| 能力profile | catalog.rs `ProfileDto`（context/max output/billing）、phase-0/model-profiles.jsonは隔離例 | model_contract.rs `EvidenceDto`、input_token_count.rs、responses_payload.rs | profileをmetadata/evidenceの器として残す。モデル網羅カタログ・名前による判定なし。計数証明の未統合gateを開かない |
| 接続テスト | gatewayの用途/予約/intent/guard、application.rsの限定IPC | driver/connection_tests.rs `review_connection_test/approve_connection_test`、inference_binding/recovery.rs、ConnectionTestPanel.tsx | 専用口座とapp/world全scope再利用。observed capabilitiesと理由付きresolverを追加 |
| 元気/予算 | domain/src/lib.rs `energy`/`settlement`、engine/src/turn.rs、desktop/src/storage.rs | domain/src/budget/plan.rs `plan_inference/plan_verified_free_request`、budget.rs、budget_activity.rs | resolverは純粋domain判定、元気はavailable/Bのまま。provider/model名を認識させない |
| 安全反映 | engine/src/management.rs、desktop/src/management.rs、turns.rs、driver.rsの単一driver | model_contract_storage.rs、inference_binding.rs、接続test lease/quote | 実turn snapshotに有効binding/profile/price revision固定。未解決guard/CAS保持、過去execution不変 |
| 情報公開/IPC | application.rs `snapshot`/`simulation_control`とgenerate_handler、driver.rs、turns.rsのprivate判断保存 | ui/src/application.ts、platform/tauri.ts、SimulationPanel.tsx、BudgetPanel.tsx | 通常observer/management DTOをallowlist化。O03/O04/private eventの透過返却を禁止。保存データ自体は削除不要 |
| React | ui/src/App.tsx、SimulationPanel.tsx、application.ts、platform/tauri.ts | 既存接続/料金/予算panel | componentとservice再利用。カード/導線変更とCSS token変更を分離。意匠のみでengineを変更しない |
| 記憶/プロンプト | turns.rsの有限recent experience、engine/src/turn.rsの本人入力 | P3 turns.rs `P4 replaces the cap`、driver/live.rs、purpose_contract.rs | P4のactive head/coverageを先行。初期記憶/STATEは任意候補、v1判断のextra key許可を先行しない |
| SQLite | migrations/0001〜0006、immutable migration照合、CAS | P3は0007〜0028を追加中 | 新migration番号はmerge後に採番。旧SQL改変なし、backup→transaction→検証。起動で推論なし |
| ZIP/セーブ | EXPORT_FORMATは設計、製品codec未実装 | P3会計/guard/receiptを将来portable記録へ | P5 codecでdefault意図/effective snapshot/初期記憶lockを版付き追加。生DBコピーや旧grant復活なし |
| テスト/CI | crates/*/tests、ui/tests、scripts/check_docs.py/check_product.py、docs.yml/product.yml | P3のparser/planner/claim/replay/実registry試験、scripts/local_ci.ps1 | build組合せ、bundle/IPC不在、通常/DEV同一入力比較、mock/画面試験追加。既存回帰は維持 |
| OS | Windows x64/S3のP2実測、process_lock/power/credentials | P3のWindows network/WebView proof、他OS gate閉鎖 | DEV identifier/store分離は3OS影響を採否判断。macOS/LinuxをWindows結果から合格にしない |

`crates/mederium-`以降の略記は各domain/engine/desktop crateに対応する。mainで未実装の機能をP3参考から実装済みと数えない。

## 変更の粒度

意匠: 共通CSS tokens/余白/見出し/封筒。構造: M00管理入口とM03一覧/M04編集の再利用。遷移: 通常O03/O04リンク除去、DEV専用入口。契約: private payloadを通常IPCから排除、復旧はM07/D10へ。ドメイン: defaultsの解決/互換性と一時倍率のみ。初期記憶/STATEは採用後にP4へ加算し、全面再実装しない。

## 保持する未達

G1〜G6は対象構成ごとに判定する。PR #7のActions停止は当該PRの記録であり、本PRのCI省略許可と推論しない。本依頼の実照会でもDocumentation/Product Foundationはdisabled_manually、保護ルールAPIはプラン制限403を返した。merge前に現SHAのCI/承認を照会し、不足ならPRを保持する。商標原本は今回の調査範囲では見つかっていないため、依頼者報告以上を作らない。

## 後続Phase 4実装の更新

設計調査のmain=P2は履歴。P3はmain `f3c28b3`（PR #7）で検証・マージ済み。P4は[PR #12](https://github.com/mikoto2000/Mederium/pull/12)で個別主観記憶、有限圧縮、原子head、旧Unknown保持の確認付き復旧、通常metadataと独立DEV read-only最小検査を実装した。[検証](../verification/phase-4/RUN_RESULTS.md)に100実ターンFake/再起動/情報境界/GUIを記録する。P4最小DEVの分離部分は4.5A-1から前倒しし、全trace/JSONL/全47画面や未採用仕様の完了とは扱わない。最終clean HEADのCI/通常マージ/マージ後確認はPRと作業記録が正本。実LLMの記憶品質評価は未実施。


## 2026-11-30: 2026-11-30の後続改訂

過去のPhase進捗調査は当時の記録。今回の確定追加依頼は活動・金銭分離であり、最新main d85dce9から専用作業する。旧金額活動・全方式必須料金の設計部分はADR0015で置換。default/tutorial/JSONL/ZIPの未実装部分を先行完了としない。

今回の正本: [ADR0015](../adr/0015-activity-and-money-separation.md) / R22 / IMP-028。旧3方式・料金必須の記述に優先する。


## 2026-12-01 C0での最新main再確認

基点e50fd35でPhase1〜4のPR5/6/7/12をclosed/mergedおよびancestorとして確認。旧main=P2/P4未開始の記述は履歴。Windows Alphaの既実装と未実施の実品質・他OS等を区別し、[今回の影響分類](ENERGY_WORLD_TOKENS_IMPACT.md)を後続作業の正本にする。A/BはPR32〜35・main回帰/cleanup済み、C0は設計のみ。
