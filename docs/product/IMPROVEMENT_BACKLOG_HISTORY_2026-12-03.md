# IMP-026・031・043の旧現在欄（履歴専用）

2026-12-03、PR55の台帳再照合で保存。転記元 `6c2bf61c22dacfdad189755f92bfcf0293b8c53a`。以下は修正前の記述であり現在の進捗ではない。現在値は[改善台帳](IMPROVEMENT_BACKLOG.md)を参照。

<a id="imp-026"></a>

## IMP-026

### 現在の実装状況

個別モデル変更で承認/観測revision失効、準備と送信前に互換性を検証し非互換送信を停止。方式・残量・旧Unknownは保持。default変更の一括影響preview/保存blockはない。

C1のmain統合済み隔離実装では、料金と独立したtoken能力/総出力/Estimator port、native凍結identity再確認、Unknown保持/数量追記/全量超過精算・修正contract有限review/旧contract拒否を追加。モデル変更の製品導線や実モデル能力の検証はC3以後であり、新仕様へ切替済みとはしない。[C1 draft PR37](https://github.com/mikoto2000/Mederium/pull/37)。

### 実装・検証の根拠

[`crates/mederium-desktop/src/driver/contracts.rs`](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/crates/mederium-desktop/src/driver/contracts.rs)、[`crates/mederium-desktop/src/connection_methods.rs`](https://github.com/mikoto2000/Mederium/blob/6c2bf61c22dacfdad189755f92bfcf0293b8c53a/crates/mederium-desktop/src/connection_methods.rs) `check_activity_method_in`、[`crates/mederium-desktop/src/money_policy.rs`](https://github.com/mikoto2000/Mederium/blob/6c2bf61c22dacfdad189755f92bfcf0293b8c53a/crates/mederium-desktop/src/money_policy.rs)、[`crates/mederium-desktop/tests/inference_binding.rs`](https://github.com/mikoto2000/Mederium/blob/a0f0a899595369ed73df09bd411937e28c1d6d75/crates/mederium-desktop/tests/inference_binding.rs)、[`crates/mederium-desktop/tests/money_policy.rs`](https://github.com/mikoto2000/Mederium/blob/6c2bf61c22dacfdad189755f92bfcf0293b8c53a/crates/mederium-desktop/tests/money_policy.rs)。[分離の検証](../verification/budget-separation/RUN_RESULTS.md)のrevision競合/失効試験。

### 残作業・未検証事項

C1/C3で能力/計数/入出力/文脈・凍結revision・進行中予約/口座別精算・Unknownを新token契約へ移す。モデル変更で元気補充/持続力再評価/世界予算reset禁止。旧活動方式/金銭互換は廃止対象で追加完成させない。未採用default一括変更/共通LLMは今回対象外、採否を変更しない。

[C1記録](../verification/world-token-budget/RUN_RESULTS.md)、[resources/model.rs](https://github.com/mikoto2000/Mederium/blob/6c2bf61c22dacfdad189755f92bfcf0293b8c53a/crates/mederium-domain/src/resources/model.rs)、[resource_ledger](https://github.com/mikoto2000/Mederium/blob/6c2bf61c22dacfdad189755f92bfcf0293b8c53a/crates/mederium-desktop/src/resource_ledger.rs)のdomain model4/usage8/world7、native期間・初期化27/実行台帳38は局所Green。head141499eの標準local CI48件と通常merge0b76876/main回帰は完了。C1の記録/後片付けの実施結果は[PR38](https://github.com/mikoto2000/Mederium/pull/38)を参照。C3の実行入口への接続は未完了。



<a id="imp-031"></a>

## IMP-031

### 現在の実装状況

main81e6606にC3a内部基盤を統合済み。純domain/engineとNative全適格者判断、精算後厳密重み・最大一発話、全員cohort、原子commit/care/管理境界を結合した。head a5c4b46の全52 CIと同一treeのmain回帰（Rust667/UI80）が成功。製品入口は引き続き既存Alphaの参加抽選経路で、C3b切替・C5長時間/性能比較は未完了。採用/実装中を維持する。

C3b-1は[PR43](https://github.com/mikoto2000/Mederium/pull/43)を通常merge2a74927。Memoryの有限承認/再評価・Native計数・旧保留を残す新ID予約/両口座精算・段階採用/head確定と単一Driver停止中leaseを統合した。head56ac30bの全52 CIが成功（Rust688/ignored25、UI80、固定resource TLS10件/125 HTTP）。[記録](../verification/resource-product-cutover/RUN_RESULTS.md)・[CI manifest](../verification/resource-product-cutover/CI_RESULTS.json)。製品入口切替はC3b-2、C4/C5も未完了で、採用/実装中を維持する。 C3b-2の登録/公開DTO/停止中設定・usage確認は[PR45](https://github.com/mikoto2000/Mederium/pull/45) draftで局所検証中。新usage超過の隔離と事前確認中の電源/Pause後の再開を修正し、経路確認も接続した。Native lib245/ignored26・固定TLS11件/131 HTTPは成功し、製品入口切替と全CIは未完了。

### 実装・検証の根拠

[`crates/mederium-engine/src/turn.rs`](https://github.com/mikoto2000/Mederium/blob/6c2bf61c22dacfdad189755f92bfcf0293b8c53a/crates/mederium-engine/src/turn.rs) `TurnMachine::new`、[`crates/mederium-domain/src/turn.rs`](https://github.com/mikoto2000/Mederium/blob/6c2bf61c22dacfdad189755f92bfcf0293b8c53a/crates/mederium-domain/src/turn.rs) `participation`、[`crates/mederium-engine/tests/turn_machine.rs`](https://github.com/mikoto2000/Mederium/blob/6c2bf61c22dacfdad189755f92bfcf0293b8c53a/crates/mederium-engine/tests/turn_machine.rs)。登録commit `23fe1b8` は文書のみ。

C3aの正本は[PR41](https://github.com/mikoto2000/Mederium/pull/41)・[検証記録](../verification/resource-turn-integration/RUN_RESULTS.md)・[52項目CI manifest](../verification/resource-turn-integration/CI_RESULTS.json)。新経路は[`resource_turn_runner.rs`](https://github.com/mikoto2000/Mederium/blob/6c2bf61c22dacfdad189755f92bfcf0293b8c53a/crates/mederium-desktop/src/resource_turn_runner.rs)・[`generation2/turns.rs`](https://github.com/mikoto2000/Mederium/blob/6c2bf61c22dacfdad189755f92bfcf0293b8c53a/crates/mederium-desktop/src/generation2/turns.rs)。上記旧turnは製品入口としてC3bまで残る。

### 残作業・未検証事項

IMP-043と一体でC0の予約・回復・疲労投影設計に従ってC3実装・検証を行う。旧方式の比較記録: 3人元気85固定の条件なら判断数期待値は2.55→3（約17.65%増）だが、総費用/発話率や長時間の増加を保証しない。予約・判断/発話の計数・トークン・元気消費・実時間を比較し、実LLMは別許可後。



<a id="imp-043"></a>

## IMP-043

### 現在の実装状況

main81e6606にC3aの47断面を統合済み。Native cohort/finite Memory/入力圧力/原子turn/単一Driver/管理・care境界/別probe/新ID Stamina再試行・専用G2 vaultを結合した。head a5c4b46で全標準52 CI（Rust667/ignored21、UI80、固定resource TLS6件/108 HTTP）を新規実行し、同treeのmainでもRust667/UI80と境界/資料/台帳回帰が成功。自己レビューで発見した起動順序・隔離保存失敗・キーadapter境界はRed→Greenで修正した。

A/B/C0/C1/C2は各検証記録の範囲で統合済み。製品の予算/元気入口は既存Alphaのまま。C3bのNative Memory明示有限復旧・登録確認/公開DTO/必要UIとApp/Power/InspectorのG2切替、C4通常UI/利用量/CSV/旧撤去、C5診断/長時間/性能/有限Alpha計画は未完了。採用/実装中を維持し、実モデル品質や全OS/実OS＋G2 Bearer全体をFake合格へ読み替えない。

C3b-1は[PR43](https://github.com/mikoto2000/Mederium/pull/43)を通常merge2a74927。Memoryの有限承認/再評価・Native計数・旧保留を残す新ID予約/両口座精算・段階採用/head確定と単一Driver停止中leaseを統合した。head56ac30bの全52 CIが成功（Rust688/ignored25、UI80、固定resource TLS10件/125 HTTP）。[記録](../verification/resource-product-cutover/RUN_RESULTS.md)・[CI manifest](../verification/resource-product-cutover/CI_RESULTS.json)。製品入口切替はC3b-2、C4/C5も未完了で、採用/実装中を維持する。 C3b-2の登録/公開DTO/停止中設定・usage確認は[PR45](https://github.com/mikoto2000/Mederium/pull/45) draftで局所検証中。新usage超過の隔離と事前確認中の電源/Pause後の再開を修正し、経路確認も接続した。Native lib245/ignored26・固定TLS11件/131 HTTPは成功し、製品入口切替と全CIは未完了。

### 実装・検証の根拠

C0は文書のみ。[設計レビュー/検証](../verification/energy-budget-design/RUN_RESULTS.md)、R29〜32/AC77〜94/ADR0020。Phase1〜4のPR5/6/7/12と最新mainのancestor・既存コードを再確認。Fake/実モデル品質/製品完成を区別する。

C3aは[PR41](https://github.com/mikoto2000/Mederium/pull/41)・[検証記録](../verification/resource-turn-integration/RUN_RESULTS.md)・[CI manifest](../verification/resource-turn-integration/CI_RESULTS.json)。C1/C2は[世界台帳](../verification/world-token-budget/RUN_RESULTS.md)・[元気](../verification/energy-system/RUN_RESULTS.md)の境界を参照する。

### 残作業・未検証事項

C3b製品turn/G2安全切替とNative Memory明示有限復旧、C4 UI/usage/CSVと旧撤去、C5 DEV JSONL/500正常turn/性能比較/有限Alpha計画。新しい製品機能・実モデル生成品質は未検証。実LLMの実行許可は別途未取得。


<a id="imp-028"></a>

## IMP-028

PR56のG2旧core撤去に伴う現在欄の再照合で保存。元の採用範囲の完了履歴を保持し、現在の後継とは区別する。

### 変更前の現在の実装状況

通常設定/接続試験/活動方式/料金明細、上限なしのrevision確認、料金source、schema35→36非破壊移行、再有効化catchup・遅延訂正、独立DEVのread-only診断を統合。

### 変更前の残作業・未検証事項

採用範囲の残作業なし。R22後の実provider試験/会話・記憶品質/macOS/Linuxは未検証。AC52のZIP影響・AC53のtutorialは計画更新までの範囲。
