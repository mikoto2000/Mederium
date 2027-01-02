# #376 世界非依存のモデル確認と接続確認の利用量

[Issue #376](https://github.com/mikoto2000/Mederium/issues/376)・[IMP-121](../../product/IMPROVEMENT_BACKLOG.md#imp-121) の恒久対応。部分対応は [案内と世界依存の調査](RUN_RESULTS.md) を参照。関連要件は R08・R09・R16・R29・R36・R46、関連受け入れ条件は AC46・AC92・AC95・AC111〜112・AC137・AC162。部分対応の基点は `7700819324a69333640aa35a0376eb8cec7519dd`（PR #383 のマージ後 main）。恒久対応は作業中に main が #379・#381・#391・#375 系（PR #395・#394・#399・#400）へ進んだため、`a37ba9a2b8014fbb2caf1b035d274427c2004504` へ載せ替えて競合（準備・管理・利用量履歴・台帳）を解消し、#379 の案内・共通ナビ・利用量の閲覧対象、#375 の準備中の読み込み表示、#391 の世界一覧の再取得状態と合わせ直した。

## 変更の要約

- **API 形式確認とモデル応答確認を世界・観察先から独立させた。** UI の `catalog.world` による無効化・案内を外し、Native の `prepare_model_format_check`・`prepare_resource_probe` は世界の存在を要求しない。世界や観察先を作成・選択・変更しない。
- **接続確認の実行行と確認記録を世界非所属として保存する。** `resources_0082.sql` で `resource_executions.world_id`・`resource_probe_reviews.world_id`・`resource_probe_scope_reviews.world_id`・`resource_metadata_context.world_id` を `ConnectionTest` に限って NULL 許容にし、`scope` と整合する CHECK を備える。既存行と既存の不変トリガー・索引は保持する。`World` は従来どおり世界 ID 必須。
- **確認候補は世界に依存しない。** 形式確認の binding は接続先・登録モデル・版・経路・認証・ポリシーから作り、UI の再確認バインディングから `catalog.world` を除いた。Native の承認前検証フィンガープリント（`Source::fingerprint`）からも世界 ID を除き、無関係な世界の追加・切替・削除では承認前の確認・承認済みプローブを失効させない。接続先・モデル・経路・認証の実質変更では従来どおり再確認・失効する。
- **世界に所属しない接続確認の利用量を参照できるようにした。** `UsageHistoryFilter` と `UsageReviewQuery` の `worldId` を `null` 許容にし、`null` は `world_id IS NULL` の ConnectionTest 記録だけを返す。利用量の検索・CSV と「未確定・精算待ちの明細」の世界選択に「世界に所属しない確認（接続確認）」を追加した。世界別の集計・履歴・精算には混ぜない。
- **既存の安全条件を維持する。** 停止中・Native モード・経路承認・認証・明示承認と有限上限・単回送信・取消・Unknown 保持・未精算・隔離・全体ガード・二重送信防止・会計の不可変性・世界削除時の未精算ガードは変更していない。API キーを新たに保存・返却しない。

## 実装

| 層 | 主な変更 |
| --- | --- |
| Native/DB | [schema/resources_0082.sql](../../../crates/mederium-desktop/schema/resources_0082.sql)、[データモデル](../../design/DATA_MODEL.md) の記述、[resource_probe.rs](../../../crates/mederium-desktop/src/resource_probe.rs)、[format_check.rs](../../../crates/mederium-desktop/src/resource_probe/format_check.rs)、[probe.rs](../../../crates/mederium-desktop/src/resource_ledger/probe.rs)、[probe_scope.rs](../../../crates/mederium-desktop/src/resource_ledger/probe_scope.rs)、[metadata_count.rs](../../../crates/mederium-desktop/src/resource_ledger/metadata_count.rs)、[resource_gateway/probe.rs](../../../crates/mederium-desktop/src/resource_gateway/probe.rs)、[usage_history.rs](../../../crates/mederium-desktop/src/resource_ledger/usage_history.rs)、[usage_history.sql](../../../crates/mederium-desktop/src/resource_ledger/usage_history.sql)、[administration.rs](../../../crates/mederium-desktop/src/resource_player/administration.rs) |
| IPC/Adapter | [resourceTauri.ts](../../../ui/src/platform/resourceTauri.ts)、[resourceApplication.ts](../../../ui/src/resourceApplication.ts) の `queryUsageReview` の `worldId` を `string | null` へ |
| UI | [ResourceConnections.tsx](../../../ui/src/ResourceConnections.tsx)、[ResourcePreparation.tsx](../../../ui/src/ResourcePreparation.tsx)、[ResourceRecovery.tsx](../../../ui/src/ResourceRecovery.tsx)、[ResourceUsageHistory.tsx](../../../ui/src/ResourceUsageHistory.tsx)、[ResourceManagement.tsx](../../../ui/src/ResourceManagement.tsx) |

## 受け入れ条件との照合

| #376 本文順 | 確認 |
| --- | --- |
| 1. 世界・場・住人ゼロ件で接続先・モデル登録から確認・反映まで | Native 合成 SQLite で世界ゼロ件のまま `prepare_model_format_check`・`prepare_resource_probe` が成功し、確認記録の `world_id` が NULL、`worlds` は 0 件のままであることを確認。Fake IPC で `review_model_format`／`execute_model_format` と `review_connection_probe` が世界・観察先を変えずに呼ばれることを確認。 |
| 2. 世界あり・切替・最後の世界の削除後の妥当性 | 形式確認のバインディングから世界を除いたため、世界の追加・切替・削除で候補が失効しない。接続先・モデル・経路・認証の変更による失効は既存テストを維持。 |
| 3. 世界登録済み・観察先未選択で誤案内が消え確認を実行できる | Fake IPC の E2E で、世界・観察先未設定のまま準備の「モデルの応答確認へ」が表示され、承認前の `review_connection_probe` が呼ばれ、世界の作成・観察先設定・観察開始が 0 件であることを確認。 |
| 4. 既存の安全条件の回帰 | 既存の Native/合成 SQLite と Fake IPC の承認・取消・Unknown・停止・隔離・会計の試験を維持し、実行した範囲で成功。 |
| 5. 世界非所属の利用量・復旧対象の参照 | Native 合成 SQLite で `worldId: null` の履歴・CSV・未確定明細が ConnectionTest 記録だけを返し、世界別の照会には出ないことを確認。世界をすべて退役させた状態でも参照可能。UI の選択肢を追加。 |
| 6. 横断調査 | [部分対応の調査](RUN_RESULTS.md) を更新。 |
| 7. 三層検証と文書 | UI 単体・Fake IPC/Playwright・Native/合成 SQLite の結果を下記に記録。 |

## 検証結果

Windows、Node.js 24.22.1、Rust 1.99.1、Playwright 1.66.1 (Edge headless)。実 LLM・有料 API には接続していない。Native の試験は合成 SQLite とオフライン loopback/fixture wire のみ。

### 実行した検証

| 検証 | 結果 |
| --- | --- |
| UI 単体 `npm test` | 83 件成功（#379・#381 系で追加されたテストを含む）。世界非依存の案内判定の期待値を更新し、世界ゼロ・観察先未選択でモデル確認が利用可能となることを確認。 |
| UI ビルド `npm run build` | 成功。 |
| Playwright `model-onboarding.spec.mjs` (Edge headless、Fake IPC) | 47 件成功。世界ゼロ件で「API形式を確認」が有効になり、`review_model_format`・`execute_model_format` が呼ばれ、世界・観察先が変化しないことを確認。世界だけで次の1手が進む場面で任意の接続先編集を選ばない既存回帰も維持。 |
| Playwright `resource-app.spec.mjs` | 39 件成功。世界ゼロ件で準備の「モデルの応答確認へ」から `review_connection_probe` が呼ばれる更新テストを含む。 |
| Playwright `observation-navigation.spec.mjs` | 7 件成功。観察の案内は世界一覧の状態を区別し続け、モデル確認は世界の登録・選択に依存しないことを確認。 |
| Playwright `preparation-entry.spec.mjs`・`usage-history.spec.mjs` | 6・10 件成功。世界ゼロ件で利用量の選択肢に「世界に所属しない確認（接続確認）」が現れ、検索を実行できることを確認。 |
| Playwright `companion-hold-guidance.spec.mjs`・`garden-management.spec.mjs` | 14・10 件成功。 |
| Playwright `observation-companion.spec.mjs` | 12 件成功。世界ゼロ件でも利用量に「世界に所属しない確認（接続確認）」の選択肢が現れること（空状態の案内が消えること）を確認。 |
| Native 単体 `resource_probe::` | 5 件成功。世界ゼロ件での形式確認・応答確認の準備と承認、確認記録・スコープの `world_id` が NULL、世界の作成0件、世界切替後も承認済み確認が有効であることを確認。 |
| Native 単体 `resource_ledger::usage_history::` | 10 件成功（3件は既存の opt-in 測定で ignored）。`worldId: null` の履歴・CSV・未確定明細が ConnectionTest 記録だけを返し、世界別の照会と混ざらないことを確認。 |
| Native 単体 `resource_binding::` | 成功。 |
| Native `cargo test -p mederium-desktop --locked --offline --lib -- --test-threads=1`（既知の基点失敗を除く） | 516 件成功・失敗0件（35 ignored）。既知失敗を除いた実行。 |
| Native `cargo test -p mederium-desktop --locked --offline --tests`（すべて、`--test-threads=1`） | 556 件成功・14 件失敗（37 ignored）。失敗14件はいずれも下記の基点既知失敗で、新規の失敗なし。 |
| `cargo check --workspace --locked --offline --all-targets`・`--features experiment-dev --tests` | 成功。 |
| 文書・台帳検査 `python scripts/check_docs.py` | 成功（483 Markdown ファイル）。 |
| 台帳検査 `test_backlog_contract.py` | 12 件成功。 |
| 整形 `npm run format:check`・`cargo fmt --all -- --check` | 成功。 |

Native の結果は Rust 差分が最終の載せ替え前と同一のため、載せ替え前（基点 `7700819`〜`fee96ff` 相当の作業ツリー）の実測を記録する。載せ替え後も `resource_probe::` 5件・`cargo fmt`・`cargo check --workspace` は再実行した。

### 基点 `7700819` でも失敗する既知の失敗

次の失敗は変更前の `7700819` を同じ環境で実行して再現した（今回の変更による回帰ではない）。

- Native `resource_driver::tests::registration_contracts::compatible_http::` の一部12件（`accept_resource_change` の Member 受入れが Conflict）。
- Native `world_set::native_tests::native_definition_round_trip_omits_local_state_and_stays_stopped`。
- Native `resource_ledger::period_adjustment::tests::v75_migration_rolls_back_then_retries_without_changing_existing_facts`（期待スキーマ版 75 が実際の最新版と一致しない既存テスト）。
- Playwright の既知失敗（`observation-companion.spec.mjs` の7件、`resource-app.spec.mjs` の2件）は基点 `7700819` で再現したが、後続 main（`a37ba9a`）で解消している。

### 未実施・環境依存

実 WebView2、実利用者 DB、実 LLM、配布環境は未確認。CI は無効化中。

## PR #396 のマージとマージ後協回帰

恒久対応は [PR #396](https://github.com/mikoto2000/Mederium/pull/396) を main に統合した（マージコミット `fb182ead5fb923879c306f678f32697b4e6d9297`、統合前の main は `a47c696`）。マージ後の main（`fb182ea`）で次を確認した。

| 検証（マージ後 main） | 結果 |
| --- | --- |
| UI 単体 `npm test` | 83 件成功。 |
| UI ビルド `npm run build` | 成功。 |
| Prettier・`cargo fmt`・`check_docs.py`（485 ファイル）・`test_backlog_contract.py` | 成功。 |
| Playwright 対象6スペック（Edge headless、Fake IPC） | 121 件成功。 |
| Playwright 全体 | 321 件成功・2 件失敗。失敗は下記の残対応で修正した（世界選択肢の期待値、既存の不安定な1件は単体で成功）。 |
| Native `resource_probe::` | 5 件成功。 |
| Native `resource_ledger::usage_history::` | 10 件成功。 |
| Native lib 全体（`--test-threads=1`、`RUST_MIN_STACK=134217728`） | 562 件成功・14 件失敗（37 ignored）。失敗は既知の基点失敗（compatible_http 12件、v75、world_set native）。 |

## マージ後の残対応

- `period-usage-adjustments.spec.mjs` の世界選択肢の期待値に「世界に所属しない確認（接続確認）」を追加（世界ゼロ件の選択肢の重複名・連番名の回帰を維持）。
- 世界非所属の未確定・精算待ち明細（`scope=ConnectionTest`、`worldId=null`）を利用量の明細から選択して `接続確認（世界予算外）` として参照でき、所有世界A/Bの明細に混ざらないことを Fake IPC の追加試験で確認。
- `resource_executions` の `scope='World'` 行が `world_id` NULL を拒否し、同じ行が世界 ID を伴えば受理されることを Native/合成 SQLite の追加試験で確認（0082 の CHECK の裏付け）。
- 世界非所属の確認マーカー定数を `resourceApplication.ts` に集約し、未使用になった世界案内の定義を準備画面から削除した。
- 独立レビュー（マージ後、`a47c696`→`ac84a76` の差分）は **GO-with-notes**（必須指摘0）。指摘は世界非所属の `resource_probe_reviews`・`resource_probe_scope_reviews` の NULL がスキーマ制約ではなく呼出経路で限定されている点（防御の厚みの情報）、重複定数、未使用の案内定義、台帳の旧記述だった。定数・未使用定義・台帳は本対応で整理し、スキーマ制約の限定は既存の呼出経路（ConnectionTest 専用スコープ）を変更しない既知の設計事項として記録する。
