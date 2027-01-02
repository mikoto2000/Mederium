# #405 モデル設定・確認の現行仕様照合

対象は [Issue #405](https://github.com/mikoto2000/Mederium/issues/405) の受入条件4件と、改善台帳の IMP-035・042・046。2027-01-02 に Issue 本文とコメント0件を確認した。設計調査の証拠基点は公開 main [`658d35246a0af69ed045d92592d14fa920d154aa`](https://github.com/mikoto2000/Mederium/commit/658d35246a0af69ed045d92592d14fa920d154aa)。直前の PR #396 統合コミット `fb182ea` からの差分は改善台帳1ファイルで、[PR #407](https://github.com/mikoto2000/Mederium/pull/407) が既存の採否・対応状況を維持したまま #405 を紐付けている。

レビュー修正時は、GitHub の `main` と手元の `origin/main` が一致する [`7c88620871fee5e4ccda024cc345bfdf425c9f27`](https://github.com/mikoto2000/Mederium/commit/7c88620871fee5e4ccda024cc345bfdf425c9f27) に載せ替えた。設計基点以降の [PR #408](https://github.com/mikoto2000/Mederium/pull/408) は IMP-123 の台帳・#378 の記録・Fake IPC の試験と fixture の4ファイルを更新した。対象3件の台帳エントリと Native probe の試験定義に差分はなく、IMP-123 の更新・履歴を保全した。

今回の文書候補の統合基点は [`c89d8a05199c431327405017ba114959f0ad2bf6`](https://github.com/mikoto2000/Mederium/commit/c89d8a05199c431327405017ba114959f0ad2bf6)。[PR #409](https://github.com/mikoto2000/Mederium/pull/409)（#382、`db100a8`）と [PR #411](https://github.com/mikoto2000/Mederium/pull/411)（#380）を含む。両PRの台帳更新・履歴を保全し、上記の証拠基点と照合結果を引き継いだ。PR #409 以降の実利用・実行時の挙動の評価や再検証は今回の対象外。

## 受入条件1　旧版、現行の確認項目、後継の範囲

| 項目・追跡ID | 統合時点の証拠 | 設計調査の証拠基点で確認した内容 |
| --- | --- | --- |
| IMP-035 · R08/R16/NFR02 · AC46の初期値 · ADR0014 | PR #22（`de8dbcc`）は新規・接続先変更・能力不明時の初期値512,000／256,000、取得済み文脈の優先と出力推奨値を導入した。分離 Windows GUI で初期値と推奨操作を確認し、マージ後 UI 62件が成功した。 [PR #22](https://github.com/mikoto2000/Mederium/pull/22) · [当時の検証記録](../result-failure-diagnostics/RUN_RESULTS.md) · [ADR0014](../../adr/0014-defaults-and-capability-evidence.md) | 現行 `ProfileEditor` は手入力、同一モデルの保存値、選択した候補の取得値、空欄の順で表示する。取得値が欠けた欄は仕様・ローカル設定の確認を案内し、手入力できる。必須欄の欠落や最大出力が文脈容量以上なら保存を止める。AC46補足と画面仕様の入力済み512,000／256,000の記述と食い違う。#209／PR #239 は一覧取得・候補選択と手入力の導線を扱い、初期値の整合判断は既存の未決事項に残している。 [現行フォーム](https://github.com/mikoto2000/Mederium/blob/658d35246a0af69ed045d92592d14fa920d154aa/ui/src/ResourceConnections.tsx#L122-L365) · [AC46の初期値](https://github.com/mikoto2000/Mederium/blob/658d35246a0af69ed045d92592d14fa920d154aa/docs/quality/ACCEPTANCE_CRITERIA.md#L139-L143) · [画面仕様](https://github.com/mikoto2000/Mederium/blob/658d35246a0af69ed045d92592d14fa920d154aa/docs/ui/UI_SPECIFICATION.md#L415) · [既存の未決事項](https://github.com/mikoto2000/Mederium/blob/658d35246a0af69ed045d92592d14fa920d154aa/docs/product/OPEN_ISSUES.md#L314-L316) · [PR #239](https://github.com/mikoto2000/Mederium/pull/239) |
| IMP-042 · R28/R08/R16/R17/R22 · AC64〜66 · ADR0017 | PR #29（`abd538d`）は Native 時計による記録、旧期限の互換読込、料金・能力別の再確認と具体的な修正案内を導入した。コード `0ce87ac` のローカル検証42項目に旧実フォーム3シナリオを含み、マージ後のモデル契約6件、保存・旧DB移行7件、UI72件も成功した。 [当時の検証記録](../model-confirmation/RUN_RESULTS.md) · [PR #29 のマージ後報告](https://github.com/mikoto2000/Mederium/pull/29#issuecomment-7291316810) · [ADR0017](../../adr/0017-fact-scoped-model-confirmation.md) | 旧 `ModelContractPanel` は `4dc77c5` で、旧料金確認ストレージ・専用試験は PR #56 で退役。現行の項目はモデル確認に日時・期限の手入力がないこと、対象モデル・接続先・版の変更で古い候補を使えなくすること、対象と次の操作を案内すること、修正可能な入力を保持すること。旧料金・能力別の時刻、旧契約保存と移行は当時の証拠に限る。個別操作の承認・有効期限は別の契約。 [現行の版変更案内](https://github.com/mikoto2000/Mederium/blob/658d35246a0af69ed045d92592d14fa920d154aa/ui/src/ResourceConnections.tsx#L1384-L1415) · [旧画面の退役コミット](https://github.com/mikoto2000/Mederium/commit/4dc77c5) · [旧料金契約の退役記録](https://github.com/mikoto2000/Mederium/blob/658d35246a0af69ed045d92592d14fa920d154aa/docs/verification/resource-financial-core-retirement/RUN_RESULTS.md#L61-L65) · [PR #56](https://github.com/mikoto2000/Mederium/pull/56) |
| IMP-046 · R08/R17/R22 · AC68 · ADR0017 | PR #30（`15cb77b`）は有効な ConnectionTest の3キー応答を通常 Decision の4キー検査で無効扱いしていた誤判定を修正した。旧 SQLite と localhost で方式保存、単回送信、再読込後の receipt を確認。コード `2fed5f6` のローカル42項目とマージ後の対象回帰が成功した。 [当時の検証記録](../dialogue-speaker/RUN_RESULTS.md) · [PR #30 のマージ後報告](https://github.com/mikoto2000/Mederium/pull/30#issuecomment-7292505439) | AC68 の `requests=true`、活動予算方式、`connection_methods` は旧方式の証拠。PR #56 で旧方式表示を退役。現行は固定入力の応答確認、API形式の候補、モデル能力の根拠、利用量の確定・保留を区別する。#340／PR #348 は世界・観察仲間の予算管理を廃止し、利用量の記録・可視化を維持する範囲。#376／PR #396 は API 形式・応答確認を世界と観察先から独立させ、世界非所属の接続確認を利用量・復旧から参照する範囲。 [旧方式の退役](https://github.com/mikoto2000/Mederium/blob/658d35246a0af69ed045d92592d14fa920d154aa/docs/verification/resource-financial-core-retirement/RUN_RESULTS.md#L67-L71) · [#340](https://github.com/mikoto2000/Mederium/issues/340) · [PR #348](https://github.com/mikoto2000/Mederium/pull/348) · [#376](https://github.com/mikoto2000/Mederium/issues/376) · [PR #396](https://github.com/mikoto2000/Mederium/pull/396) |

#340 の廃止方針に対し、基点のモデル登録フォームには「世界のトークン予算に計上する」と休眠中の停止案内があり、合成 fixture もそのチェック欄を確認している。README の利用上の注意にも世界の上限を管理する記述がある。表示と文書の残存を確認した。実行・計上への影響は未検証。 [フォーム](https://github.com/mikoto2000/Mederium/blob/658d35246a0af69ed045d92592d14fa920d154aa/ui/src/ResourceConnections.tsx#L339-L350) · [fixture](https://github.com/mikoto2000/Mederium/blob/658d35246a0af69ed045d92592d14fa920d154aa/ui/tests/fixtures/resource-ui.html#L5276-L5282) · [調査基点のREADME](https://github.com/mikoto2000/Mederium/blob/658d35246a0af69ed045d92592d14fa920d154aa/README.md#利用上の注意)

## 受入条件2　合成環境で確認できる範囲

下表は設計調査の証拠基点 `658d352` とレビュー修正の照合基点 `7c88620` のテスト定義・assertion を、公開済みの実行記録と突き合わせた結果。今回の確認は静的照合で、ブラウザー・Native の合成試験は再実行していない。

| 対象・証拠の層 | 照合したケースと確認範囲 |
| --- | --- |
| IMP-035 の設定表示・入力案内 · 合成フォーム／Fake IPC | フォーム fixture の `with-both` は両上限の補完、`with-context` は文脈値の補完・出力空欄・推論を含む総出力の案内・保存不可・手入力後の単一 `apply_change` を直接確認する。Playwright の `snapshot retry reads only, then exposes the existing result without replacing a manual draft` は `without-limits` を選ぶ前に出力空欄、選択後に文脈空欄と保存不可を確認する。同ケースでは選択直後の両欄の案内を個別に assert していない。`an output limit beyond the model context identifies the output input` は出力欄のエラー、修正までの保存不可、修正後に `apply_change` だけが呼ばれることを確認。`renewed approval drops a listed limit and preserves a typed model ID and overrides` は取得値の失効と手入力ID・出典・上書きの保持を扱う。既存モデルを編集するときの上限の優先順は `ProfileEditor` の定義を照合した。 [フォーム fixture](https://github.com/mikoto2000/Mederium/blob/658d35246a0af69ed045d92592d14fa920d154aa/ui/tests/fixtures/resource-ui.html#L5283-L5308) · [Playwright 定義](../../../ui/tests/e2e/model-onboarding.spec.mjs) · [UI 単体](../../../ui/tests/resource-connections.test.mjs) · [#209 の既存結果](../first-model-onboarding/RUN_RESULTS.md) |
| IMP-042 の項目表示・修正案内 · UI単体／Fake IPC／既存 Native 契約 | UI単体の `resource connection preparation is explicit and does not infer model capabilities` と `accepted connection previews stay visible while network actions wait for application` は案内と反映待ちを扱う。Playwright の `empty and failed lists offer explicit retry and independent manual registration` は再試行と手入力への導線、`stale candidate is rejected after a pending read during ...` は新規・既存編集時の版変更、`delayed route errors cannot move to a reopened dialog or reveal unknown details` は開き直した画面への古いエラー混入と未知の詳細の非表示を確認する。Native の登録契約では保存値・版・根拠の扱いを補足できる。旧料金個別時刻と旧移行の確認範囲は PR #29 に限定。 [UI 単体](../../../ui/tests/resource-connections.test.mjs) · [Playwright 定義](../../../ui/tests/e2e/model-onboarding.spec.mjs) · [Native 契約](../../../crates/mederium-desktop/tests/support/token_model_contracts.rs) · [#209 の既存結果](../first-model-onboarding/RUN_RESULTS.md) |
| IMP-046 の後継確認 · Fake IPC／UI単体 | `format check runs without any registered world and keeps the observation scope unselected` は世界ゼロ件で形式確認の review・実行と候補表示までを確認。候補の明示保存は `format check follows first registration by ...` の一覧・手入力ケースで確認する。`format check Unknown leaves the existing saved format and manual reasoning untouched` は保存済み形式と手動設定の保持を確認する。`preparation offers an existing model probe without any registered world` の応答確認は世界ゼロ件で案内と `review_connection_probe` までを確認しており、実行・利用量確定はこのケースの対象外。世界登録済み・観察先未選択は UI 単体 `model checks do not depend on a registered or selected observation world` が場あり・なし双方の案内を確認する。登録済み・観察先未選択で応答確認の実行結果まで通した同条件の E2E 証拠は今回照合できていない。 [形式確認](../../../ui/tests/e2e/model-onboarding.spec.mjs) · [調査基点の応答確認](https://github.com/mikoto2000/Mederium/blob/658d35246a0af69ed045d92592d14fa920d154aa/ui/tests/e2e/resource-app.spec.mjs#L521-L579) · [UI 単体](../../../ui/tests/resource-connections.test.mjs) |
| IMP-046 の世界非所属記録 · Native／合成 SQLite | `format_check_runs_without_any_world_and_never_creates_or_selects_one` と `approved_response_probe_records_connection_test_without_a_world` は世界ゼロ件で形式確認・応答確認の世界非所属を確認。`pending_model_checks_stay_valid_across_world_switch_and_deletion` は、API形式確認を準備した後に別の世界へ切り替え、保留中の確認を承認できること、承認済みの確認が `validate_source` を通ること、世界非所属のスコープ記録が1件あることを確認する。このケースで世界削除、切替後のモデル応答確認、API形式確認の実行結果は未検証。`world_independent_connection_checks_are_referenced_separately_from_worlds` は世界非所属の利用量・CSV・未確定明細と世界別の照会を区別する。 [Native probe 定義](https://github.com/mikoto2000/Mederium/blob/7c88620871fee5e4ccda024cc345bfdf425c9f27/crates/mederium-desktop/src/resource_probe.rs#L842-L919) · [利用量のテスト定義](../../../crates/mederium-desktop/src/resource_ledger/usage_history/tests.rs) · [#376 の検証記録](../issue-376/WORLD_INDEPENDENCE_RUN_RESULTS.md) |

PR #396 マージ後の公開報告（`fb182ea`）は UI 単体83件、Edge/Fake IPC 121件、対象 Native `resource_probe::` 5件と `resource_ledger::usage_history::` 10件成功。別集計の Native 全体では基点 `7700819` でも再現する14件の失敗（互換HTTP12件、ワールドセット1件、v75移行1件）が記録されている。対象回帰の成功と全体の既知失敗を区別する。 [#376 のマージ後報告](https://github.com/mikoto2000/Mederium/issues/376#issuecomment-8307351396) · [既知失敗の内訳](../issue-376/WORLD_INDEPENDENCE_RUN_RESULTS.md)

PR #408 の追加 Fake IPC 試験は、世界を作成して場を未選択のまま準備に戻り、モデル設定を続けられるという #378 AC3 の報告。試験の操作記録は世界作成の `apply_change` と応答確認の承認前の `review_connection_probe` まで。世界切替・削除後の確認や、モデルへの送信・結果の確定はこの報告の範囲外。#405 では公開済み記録と試験定義を照合した。 [#378 の検証記録](../issue-378/RUN_RESULTS.md) · [PR #408 統合時の試験定義](https://github.com/mikoto2000/Mederium/blob/7c88620871fee5e4ccda024cc345bfdf425c9f27/ui/tests/e2e/resource-app.spec.mjs#L581-L671) · [PR #408](https://github.com/mikoto2000/Mederium/pull/408)

実利用者のモデル・接続設定とDB、実 WebView2 での手動操作、他OS・配布環境、実接続先が返す値や実課金は未確認。合成表示の証拠範囲は上表の状態と操作に限る。

## 受入条件3　能力と送信先の確認範囲

- 登録値と一覧メタデータは容量・出力欄へ入力する根拠。固定挨拶への応答はその接続先・モデルでの特定入力に対する結果。API形式の確認結果は明示保存前の候補。実配備の入力・総出力能力、実際の認証・経路通過、送信先の安全性、実料金はいずれも未確認。
- 準備状態 `Ready` は保存済み設定・経路等の判定で、判定時にランタイムの通信検査を行わない。形式確認は Responses の適合を扱い、任意の追加確認で適合応答と確定した明示的な推論トークン0を得た場合に、記憶整理向けの非推論候補を提示する。判定不能時は手動選択を案内する。 [準備判定](https://github.com/mikoto2000/Mederium/blob/658d35246a0af69ed045d92592d14fa920d154aa/crates/mederium-desktop/src/resource_binding.rs#L233-L271) · [形式確認の検証記録](../model-format-check/RUN_RESULTS.md)
- 変更差分の安全確認は文書と参照先に限定。承認・資格情報・実行制御・API送信・出力上限・情報境界・予算・停止／再開の変更や動作検証は範囲外。アプリ／サービスの起動、実LLM・有料API・利用者データ・資格情報の使用は0件。依存関係と CI 設定の変更なし。

## 受入条件4　台帳反映と残る検証

| 台帳 | 現在値 | 残る判断・検証 |
| --- | --- | --- |
| [IMP-035](../../product/IMPROVEMENT_BACKLOG.md#imp-035) | 採用／検証中 | AC46補足・画面仕様と現行の空欄契約の整合判断は #209 の既存未決事項を参照。初期値方針が決まった後に不足する表示ケースを評価する。個々のモデルの実容量と実配備での運用は未確認。 |
| [IMP-042](../../product/IMPROVEMENT_BACKLOG.md#imp-042) | 採用／検証中 | AC64〜66 の旧料金・時刻・移行の範囲と、現行の版変更・修正案内の適用範囲を資料で整合させる判断が残る。利用者の接続設定、実機操作、実LLM・全OSは未確認。 |
| [IMP-046](../../product/IMPROVEMENT_BACKLOG.md#imp-046) | 採用／検証中 | AC68 の旧方式を履歴として扱う文書判断、#340 の残存表示、#376 の世界登録済み・観察先未選択時の応答確認の実行結果に関する追加証拠は後続候補。世界削除時の保留中の確認と、世界切替後のモデル応答確認は上記 Native テストで未検証。実機・実接続・全OSは未確認。 |

3件について一覧・詳細・更新履歴に #405 の証拠と残作業を反映し、元の採用判断、対応状況、R/AC/ADR、PR #22/#29/#30 と起票時の PR #407 の経緯を保全した。要件・受入条件の本文改訂と製品対応は別判断とする。

隣接課題は、経路・一覧エラーと登録導線が [#154](https://github.com/mikoto2000/Mederium/issues/154)・[#209](https://github.com/mikoto2000/Mederium/issues/209)、形式・用途別設定が [#210](https://github.com/mikoto2000/Mederium/issues/210)・[#178](https://github.com/mikoto2000/Mederium/issues/178)、準備からの接続編集・復帰が [#372](https://github.com/mikoto2000/Mederium/issues/372)・[#378](https://github.com/mikoto2000/Mederium/issues/378)、承認範囲の棚卸しが [#339](https://github.com/mikoto2000/Mederium/issues/339)。PR #30 の発話本文修正は [#404](https://github.com/mikoto2000/Mederium/issues/404)、Playwright 基盤全体の保証範囲は [#406](https://github.com/mikoto2000/Mederium/issues/406) を参照する。

## 今回の文書検証

| 検査 | 結果 |
| --- | --- |
| `python -B scripts/check_docs.py` | 成功。Markdown 485件。 |
| `python -B -m unittest discover -s scripts -p test_backlog_contract.py -v` | 成功。12件。 |
| `git diff --check`／`git diff --cached --check` | 成功。対象は本記録と改善台帳の Markdown 2ファイル。台帳差分の一覧行と詳細は対象3件のみ。 |

独立レビュー、PR 作成・CI・マージ・マージ後回帰は後続工程。
