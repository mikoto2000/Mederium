# #402 開発者向け診断の棚卸し

2027-01-02。独立設計の証拠基点は [PR #407](https://github.com/mikoto2000/Mederium/pull/407) 統合後の公開 main `658d35246a0af69ed045d92592d14fa920d154aa`。独立レビュー修正の基点は再取得した [PR #408](https://github.com/mikoto2000/Mederium/pull/408) 統合後の公開 main `7c88620871fee5e4ccda024cc345bfdf425c9f27`。両基点の差分は #378 の検証記録・台帳・UI テストと fixture で、下記2件の静的所見の根拠となるコードと既存記録は両基点で一致する。[Issue #402](https://github.com/mikoto2000/Mederium/issues/402) · [IMP-006](../../product/IMPROVEMENT_BACKLOG.md#imp-006) · [設計の証拠基点](https://github.com/mikoto2000/Mederium/commit/658d35246a0af69ed045d92592d14fa920d154aa)

IMP-006 の採否は **採用**、対応状況は **一部実装済み**。専用ビルドでの読み取り専用診断とターン記録は採用済み。旧画面 ID、タブ構成、差分表示、診断の具体的な追加範囲は提案段階。根拠は [ADR0013](../../adr/0013-observer-and-developer-builds.md)、[旧画面仕様と参考モック](../../ui/references/2026-11-29-package/ALL_SCREEN_DETAILS.md)、[全画面レビュー](../../ui/PLAYER_UI_REVIEW.md#全47画面の評価)。

## 現行の入口と出力

| 入口 | 基点で確認した実装と境界 |
| --- | --- |
| Memory Inspector（`memory-dev`） | 独立した画面・IPC・保存先を持つ。所定の DEV ストア内の既存 G2 DB を読み取り専用で開き、住人一覧・詳細・記憶整理の段階だけを返す。通常版との分離には別 frontend、固定 identifier、別権限を使う。根拠は [画面](../../../ui/src/MemoryInspector.tsx)、[DEV IPC](../../../crates/mederium-desktop/src/memory_dev_application.rs)、[読取処理](../../../crates/mederium-desktop/src/memory/inspector.rs)。 |
| 診断実行版（`diagnostic-dev`） | 通常観察と同じ Application/Driver・画面を、独立バイナリと別 identifier、DB、lock、cache、資格情報 namespace で使う。ここでのみ型付き JSONL を出力する。診断出力は受動的な観測で、診断実行版の通常観察操作と独立 Inspector の読み取り権限は別。根拠は [ビルド構成](../../../crates/mederium-desktop/Cargo.toml)、[診断版設定](../../../crates/mederium-desktop/tauri.diagnostic-dev.conf.json)、[出力契約](../../design/DIAGNOSTIC_TRACE_FORMAT.md)。 |
| 診断読取 CLI（`scripts/analyze_diagnostic.py`） | 既存の JSONL を読み、run ごとの保持状態、ターン結果、用途・住人別の利用量、Unknown、回復とお手入れを集計する。選択したファイルに収録された記録が集計対象。確定ターンと抽選候補、Unknown と実測値、同一実行の更新版を区別する。[CLI 実装](../../../scripts/analyze_diagnostic.py) · [読取テスト](../../../scripts/test_analyze_diagnostic.py) |
| 通常版 | 診断 writer と内部の診断画面をビルド時に除外する。利用量の履歴・集計・CSV と metadata-only の性能 profile は既存の通常機能。固定合成の評価 CLI は診断読取 CLI と別の入口。[通常版の構成を照合するテスト](../../../scripts/test_resource_diagnostic_build.py) · [性能 profile](../../design/PERFORMANCE_PROFILE.md) · [評価 CLI](../../experiment-evaluation/CLI_EVALUATION.md) |

## 旧7画面と観測項目

「実装済み」は基点のコードに対応がある項目。「未実装」は旧画面・表示方式に対応する現行 UI がない項目。「未検証」は実装または仕様に対し必要な実行証拠がこの棚卸しでは揃わない項目。「不要」は後続仕様で置換された旧項目。未採用の画面案は正式な未消化要件に数えない。

| 旧画面 | 実装済みの対応 | 未実装・未検証・不要の内訳 | 要求・受入条件 |
| --- | --- | --- | --- |
| DEV-agents（旧 O04） | Inspector の住人選択、人格、保存状態、元気、行動種別、要約・本人経験と最近の実行利用量。診断 JSONL に住人単位の開始・終了、判断対象と回復。 | 独立した Agent タブ、実効設定の網羅表示は未実装。旧活動予算の残量・金銭方針を現行診断として拡張する必要はない。 | R15/AC39、R32/AC93（資源観測） |
| DEV-turns（旧 O03） | JSONL にターン開始・確定結果、判断の有無と欲求、抽選の重みと既存の抽選値、仮当選、回復。CLI で正常・失敗のターンを区別。 | 専用のターン一覧・横断遷移は未実装。旧参加抽選は R31 で廃止。発話抽選は現行。架空理由・生本文の表示は候補外。新しい実行経路を含むイベント網羅性は未検証。 | R15/AC39・AC44、R32/AC93 |
| DEV-llm | JSONL の固定項目で実行 ID・用途、通信／結果／利用量、根拠と更新版、口座別の事実を確認できる。条件付きの固定診断や補正リンクも既存。CLI は用途・住人別の既知量と Unknown を集計する。 | 専用 LLM Trace 画面は未実装。生の入出力、推論・判断理由、接続 URL の表示は候補外。処理時間は利用可能な既存項目と性能 profile の範囲に限る。世界非所属の接続確認を含む観測の網羅性と全 OS は未検証。 | R15/AC44、R32/AC93 |
| DEV-memory（旧 O04） | Inspector で累積要約、未整理経験、整理履歴、対象範囲、入力・中間要約、段階、候補・試行と口座別状態を読む。#12 の最小画面に対応。 | 専用の差分比較と任意ターンの全文復元は未実装の旧案。#12 時点の Windows 架空 DB 閲覧実績あり。基点の配布 GUI、全 OS、実 LLM の記憶品質は未検証。 | R15/AC39・AC44、AC93 は限定 JSONL との分離 |
| DEV-world | JSONL の既存の `lifecycle` / `runReason`、ターンと住人の観測。診断実行版は既存の観察画面を利用。 | 専用 World/Scheduler 画面、設定版やスケジュールの網羅表示は未実装。旧予算に固有の診断画面は #340 の廃止方針で不要。旧休眠分岐の残存は #360 の静的所見で、現在の実動作は未確認。 | R15/AC39、R32/AC93 |
| DEV-budget | Inspector の世界・実行会計欄と記憶整理の口座別明細、JSONL の口座別利用量・既知／Unknown、残存する旧履歴。通常版には利用量の閲覧経路がある。 | 専用 Budget Inspector は未実装。世界・観察仲間の上限／残量／予算期間更新・予算固有の承認や調整を再建する必要はない。既存の履歴、取得可能な利用量、独立した精算状態は引き続き調査できる。 | R32/AC93 の診断部分。旧予算部分は #340 適用後の範囲で解釈 |
| DEV-logs | 有限 writer と読取 CLI で保持範囲、欠番・重複、末尾不完全、欠損数を判定する。 | 専用ログ一覧・閲覧 GUI は未実装。ファイル出力・形式の重複課題は IMP-007。任意のログや非公開本文の汎用閲覧は候補外。 | R15/AC39・AC44、R32/AC93 |

表の照合元は [旧7画面](../../ui/references/2026-11-29-package/ALL_SCREEN_DETAILS.md)、[現行の診断型・writer](../../../crates/mederium-desktop/src/diagnostic.rs)、[現行の観測項目](../../../crates/mederium-desktop/src/diagnostic_observations.rs)、[Inspector の資源・利用量照会](../../../crates/mederium-desktop/src/memory/inspector/resources.rs)。

## 要求と受入条件の判定

| ID | 証拠に基づく判定 |
| --- | --- |
| R15 | 独立の読み取り専用 Inspector、限定の自動記録、通常版からの診断除外を実装済み。旧7画面の構成は提案段階で、項目の一部は既存画面や出力で確認できる。根拠は [DEV 方針](../../adr/0013-observer-and-developer-builds.md) と [C5 構成・出力](../../design/DEVELOPER_TOOLS.md)。 |
| R32 | #58 の DEV 資源診断、通常 profile との分離、別保存先、500 正常ターンの Fake を確認。通常版の予算関連項目には #340 の後継方針を適用する。R32 の全体判定と実品質は未検証。[要求](../../product/REQUIREMENTS.md) · [C5 実行記録](../resource-diagnostics/RUN_RESULTS.md) · [#340 の統合 PR #348](https://github.com/mikoto2000/Mederium/pull/348) |
| AC39 | #12 は通常／Inspector の実 IPC・権限・ビルド境界と Windows 架空 GUI、#58 は通常バイナリからの診断除外と診断版の自動記録を確認。内面・開始後 MEMORY の境界、通常の復旧と公開観察は別の責務。R16 の意匠・操作性を含む AC39 全体と基点の配布 GUI は本棚卸しで再判定していない。[Phase 4 実行記録](../phase-4/RUN_RESULTS.md) · [C5 CI](../resource-diagnostics/CI_RESULTS.json) |
| AC44 | #58 では同じ Fake 条件で trace OFF／ON／実 worker 書込失敗を各36正常ターン比較し、公開結果・会計・記憶・行動・Clock/RNG が一致。限定ケースの秘密除外と欠損・末尾不完全も記録済み。この比較は診断版内の切替で行ったもので、基点での通常版対診断版の同一入力比較や対象 OS 別の受入は未確認。[不変性の実行記録](../resource-diagnostics/RUN_RESULTS.md) · [C5 安全性自己レビュー](../resource-diagnostics/SECURITY_REVIEW.md) |
| AC93 | #58 の限定出力について、有限 writer・欠損検出・障害隔離・通常版非混入・追加 LLM/RNG なし・profile 回帰の実績がある。今回の追加確認は現行コードの静的照合と下記のオフラインテスト。基点での Native 一式の再実行と後続経路までの観測範囲の実測は未確認。[受入条件](../../quality/ACCEPTANCE_CRITERIA.md) · [C5 CI](../resource-diagnostics/CI_RESULTS.json) |

## PR と既存検証の照合

| 根拠 | 確認できる範囲 | 残る判定 |
| --- | --- | --- |
| [PR #12](https://github.com/mikoto2000/Mederium/pull/12)（`5e1286f`） | 最小 Inspector の分離、3 読取 IPC、Windows 架空 DB で要約・生経験・段階・Unknown 明細を閲覧し、前後の DB ハッシュが一致。[Inspector 手順と検証](../phase-4/DEVELOPER_INSPECTOR.md) | 現行 G2 の配布 GUI と全 OS は未検証。書込不可、対象外の DB や DB がない場合の拒否、削除済み住人除外は [現行 Inspector の既存テスト](../../../crates/mederium-desktop/src/memory/inspector.rs) を参照。 |
| [PR #20](https://github.com/mikoto2000/Mederium/pull/20)（`d7f1cc7`） | 当時の活動／金銭分離に対応した Inspector 読取診断、通常／DEV 境界・実 IPC を検証。[活動・金銭分離の検証](../budget-separation/RUN_RESULTS.md) | 当時の画面項目は履歴。現行の旧予算廃止と G2 の読み取り範囲は現行コード・#340 で判断。 |
| [PR #27](https://github.com/mikoto2000/Mederium/pull/27)（`864e8c2`） | 参加・抽選、行動、用途別利用量の不足を静的に調査し、比較計画とモックを検証。[AOD 設計](../../design/AMBIENT_OBSERVATION_DESIGN.md) | 設計と静的成果物の証拠。製品の診断出力や専用画面の実装実績には数えない。 |
| [PR #58](https://github.com/mikoto2000/Mederium/pull/58)（`60af83e`） | `a8bbd281584e622553c7a4a5cdd5b1e1bcd52bca` のローカル CI 65 項目。通常／Inspector／診断版の構成、診断分析、通常版の実バイナリからの除外、writer と不変性を含む。Native の生 I/O のみを Fake にした500正常ターン（発話52・沈黙448、2 run で欠損0）。文書追補後の統合・当時の main 回帰を確認。[CI manifest](../resource-diagnostics/CI_RESULTS.json) · [長時間の集計](../resource-diagnostics/LONG_RUN.json) · [main 回帰](../resource-diagnostics/RUN_RESULTS.md) | 当時のローカル CI と自己レビュー。Hosted CI、独立第三者レビュー、全 OS・配布 GUI、実 LLM の品質、基点での全 CI 再実行は未確認。 |

### 旧予算と重複作業

[#340](https://github.com/mikoto2000/Mederium/issues/340) は世界と観察仲間の予算上限・残量・予算期間運用、しきい値、予算固有の停止や承認を廃止する V1 方針。[PR #348](https://github.com/mikoto2000/Mederium/pull/348)（`1a97aea98ce04222daea2ff0cefa52ae9b47ed8b`）の main 統合、[現行 README](../../../README.md#利用量を振り返る) と [#340 の検証記録](../issue-340/RUN_RESULTS.md) で照合した。R32/AC91・AC92 や #58 当時の文書に残る旧上限・休眠・通知は DEV の残画面に数えない。Inspector に残る旧世界設定や JSONL の旧予算フィールドは、既存記録として読めることと現行の制御要件とを区別する。新しい記録で値がない場合は 0 で補わない。利用量、Unknown、独立した精算事実、送信安全と復旧、実験用の有限上限は各現行契約に従う。[IMP-106](../../product/IMPROVEMENT_BACKLOG.md#imp-106) · [#340 先行・後続の検証](../issue-340/RUN_RESULTS.md)

#360 は通常観察の開始処理に旧上限を参照して休眠を選び得る分岐が残ると静的に報告した。PR #408 統合後の基点でも、該当分岐の残存をコード上で確認した。旧上限だけで実際に休眠へ遷移するかは未確認で、廃止方針との整合は #340 の既存未決事項で追跡する。#402 の作業は文書への参照追加まで。[#360 の検証記録](../issue-360/RUN_RESULTS.md#安全性と未検証事項) · [#340 の既存未決事項](../../product/OPEN_ISSUES.md#issue-340-予算廃止の方針と現行の動作)

記録対象・形式・欠損・rotation の契約は [IMP-007](../../product/IMPROVEMENT_BACKLOG.md#imp-007) と [JSONL 仕様](../../design/DIAGNOSTIC_TRACE_FORMAT.md) が追跡する。#402 は画面と既存情報の読取に関する棚卸し。旧設計資料に古い予算要件や統合前の記述が残る点はこの資料で適用範囲を示し、既存の履歴・Issue・要件本文は編集対象から外した。

### 観測範囲の未確認

#376 で、世界に所属しない接続確認を保存し、通常版の利用量履歴・CSV・未確定明細から参照できることを合成検証した。公開仕様と現在の DEV 観測コードを照合すると、この種の接続確認が既存の実行診断記録に含まれない可能性がある。診断上の欠損は静的所見で、実際の発生は未確認。後続候補は、利用可能な既存の非機密な診断記録に対する読み取り専用の完全性確認に限る。[#376 の既存検証](../issue-376/WORLD_INDEPENDENCE_RUN_RESULTS.md#受け入れ条件との照合) · [診断範囲の既存記録](../issue-376/RUN_RESULTS.md) · [現行の観測項目](../../../crates/mederium-desktop/src/diagnostic_observations.rs)

静的照合では、基点の実行スナップショットに補正・再生成との関連項目があり、項目の取得条件は用途に依存する。後続の実行・確定経路まで含めて、判断と発話の双方で既存出力から実行とターンを関連付けられるかは未確認。CLI の run 完全性は開始・終了、sequence、欠損等から判定するため、観測対象ごとの網羅性は別途確認が要る。これは診断の欠損可能性に関する静的所見で、欠損の発生・範囲は未確認。既存の非機密な合成証跡で表示と関連付けを照合できる場合に限り、別課題候補として扱う。[現行の観測項目](../../../crates/mederium-desktop/src/diagnostic_observations.rs) · [CLI の判定](../../../scripts/analyze_diagnostic.py) · [後続の合成検証記録](../normal-turn-generation-retry/RUN_RESULTS.md)

## 未採用の表示候補と検証方法

新しい画面が必要かは既存 Inspector と CLI で不足する閲覧操作を基に判断する。最小候補は独立した DEV 読取表示で、既存の公開済み非機密の診断項目だけを使う。操作は対象選択・絞り込み・表示に限る。読み取りの境界は閉じた既存項目のままとし、任意の SQL、実行や再送、承認や停止、書き込み、新規診断出力、共有・アップロード、資格情報や非公開本文へのアクセスを追加対象に含めない。

| 未採用候補 | 必要性と別途の確認方法 |
| --- | --- |
| run・ターンの一覧と絞り込み | CLI の数値集計から個別のターンを確認したい場合。既存仕様に沿う合成済み JSONL で、発話・沈黙・失敗・中断、仮当選と確定結果を区別し、欠番・途中切れ・開始消失の場合は保持が不完全と表示する。既存の CLI テスト結果と照合する。 |
| 実行利用量とターンの関連表示 | CLI 集計だけでは個別の実行をたどりにくい場合。既存の固定 ID・用途・既知量・Unknown・リビジョンだけで表示する。合成済み JSONL の同一実行の複数版、関連先なし、未報告の件数を使い、二重計上や 0 補完がないことを確認する。 |

候補の受入には、合成データを使ったオフラインの表示試験で、空・不完全・読み取り失敗時の表示、キーボードでの選択、表示範囲の絞り込みを確認する。既存 Inspector の読取専用性と通常版への非混入は、既存の構成・権限・IPC の証拠で照合する。実データを使った再現、実サービス接続、製品の制御や情報境界の変更は今回の検証範囲外。

## #402 受入条件と今回の検証

| Issue の条件 | 根拠 |
| --- | --- |
| 1. R15/R32 と AC39/44/93 を照合し、実装済み・未実装・未検証・不要を判定 | 入口、旧7画面の対応表、要求・受入条件の判定、#340 の後継範囲。 |
| 2. 既存テスト・文書・#58 を照合し、追加課題の理由と範囲を整理 | PR と既存検証の照合、読取 CLI の合成試験、観測範囲の未確認。ファイル出力は IMP-007 の既存追跡に紐付けた。 |
| 3. 採用範囲と未決の DEV UI・検証方法を分け、台帳を更新 | 未採用の表示候補と確認方法を記録。[IMP-006 の一覧・詳細・履歴](../../product/IMPROVEMENT_BACKLOG.md#imp-006) に関連証拠を追記し、採用／一部実装済みを維持。 |

独立レビュー修正後に `python -B scripts/check_docs.py`（485 Markdown）、`python -B -m unittest discover -s scripts -p test_backlog_contract.py -v`（12件）、`git diff --check` を再実行し、すべて成功した。初回候補では診断読取テスト11件と診断版構成テスト3件も成功。診断読取テストは初回に既定の一時ディレクトリへの書き込みが拒否されたため、一時ディレクトリを専用 worktree 内に指定して再実行した。レビュー修正で追加した2件の所見は公開済みの仕様・コード・記録の静的照合に限った。

安全性の自己確認は基点の公開済みソース・記録の照合と文書差分の確認。差分はこの棚卸しと IMP-006 の台帳だけ。製品、実行・承認・送信・停止／再開・情報境界、資格情報、依存・ライセンス、CI 設定は検証対象として参照した範囲で変更していない。実 LLM、有料 API、利用者 DB・ログ・資格情報、配布 GUI・全 OS の動作試験、基点での Native 受入再実行は今回の検証対象外。修正候補の独立再レビューは後工程。
