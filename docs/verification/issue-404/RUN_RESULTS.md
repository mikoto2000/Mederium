# Issue #404 観察品質の受入証拠

2027-01-02、[Issue #404](https://github.com/mikoto2000/Mederium/issues/404) の4項目を照合した。設計の証拠基点は公開コミット [`658d35246a0af69ed045d92592d14fa920d154aa`](https://github.com/mikoto2000/Mederium/commit/658d35246a0af69ed045d92592d14fa920d154aa)。文書整理時に GitHub の `main` とローカルの `origin/main` を確認し、どちらも同じ SHA だった。設計調査時のローカル参照 `fb182ea` からは、起票と台帳を整理した [PR #407](https://github.com/mikoto2000/Mederium/pull/407) の差分だけが加わっている。

独立レビューの修正は [PR #408](https://github.com/mikoto2000/Mederium/pull/408) 統合後の公開 `main` [`7c88620871fee5e4ccda024cc345bfdf425c9f27`](https://github.com/mikoto2000/Mederium/commit/7c88620871fee5e4ccda024cc345bfdf425c9f27) を作業基点とした。#116 の研究ノートは設計の証拠基点から同一で、以下の版・終端はその公開記録を再照合した。

候補は PR #409 を含む公開 `main` の `c89d8a05199c431327405017ba114959f0ad2bf6` に整合させた。以下の実装・表示・試験の証拠は設計の証拠基点の版を指す。PR #409 以降の実装・観察は再検証していない。 [PR #409](https://github.com/mikoto2000/Mederium/pull/409) · [PR #411](https://github.com/mikoto2000/Mederium/pull/411)

## 受入条件との対応

| #404 の条件 | 記録と判定 |
| --- | --- |
| 1. 現行仕様・テスト・記録済み評価を項目別に照合 | [項目別の証拠](#項目別の証拠)に、導入と現行実装、構造・表示、意味品質の残件を記録した。 |
| 2. #116・#265 の評価観点と公開観察の限界を対応 | [既存の観察結果](#既存の観察結果)に、通常の沈黙と中断・失敗・欠測、発話中の描写と公開行動・参加状態の区別を記録した。 |
| 3. 合成試験・利用者提供の観察で確認できる範囲と本人評価 | 項目別の既存試験、[#222 の合成検証](../../experiment-evaluation/EXPERIENCE_EVALUATION_RESULTS.md)、利用者の提示資料と [本人に残す確認](#本人に残す確認)を照合した。 |
| 4. 台帳と残評価の追跡先を更新 | [改善バックログ](../../product/IMPROVEMENT_BACKLOG.md) の4行・4詳細・更新履歴を更新。体験の再評価は [#265](https://github.com/mikoto2000/Mederium/issues/265)、長期の観察根拠は [#116](https://github.com/mikoto2000/Mederium/issues/116) につないだ。 |

## 項目別の証拠

試験結果の件数は各 PR に記録された当時の実績。現行の根拠は基点 SHA のコード、試験の検査内容、通常画面の表示実装を静的に照合した結果。

<a id="imp-019"></a>

### IMP-019 WORLDの背景・一般常識契約

- **実装済み（R01、AC43 の WORLD 範囲）**。PR #8（`42ebe72`）で役割を明文化し、PR #12（`5e1286f`）で当時の記憶経路を実装した。現行の判断・発話の `FrozenResourcePayload` は `world` と `place` を USER データに含め、技術指示は SYSTEM に置く。記憶整理の非 H1 経路には `data.world/place` がある。既定 H1 の通常の評点入力は候補 ID と本文の配列で、初期記憶がある場合も別ビルダーで評点入力を組み、WORLD を独立項目として渡さない。 [PR #8](https://github.com/mikoto2000/Mederium/pull/8) · [PR #12](https://github.com/mikoto2000/Mederium/pull/12) · [現行のプロンプト仕様](../../design/PROMPT_SPECIFICATION.md) · [記憶リクエスト](../../../crates/mederium-desktop/src/memory/payload.rs) · [H1 入力](../../../crates/mederium-desktop/src/memory/h1.rs)
- **構造・表示**。`frozen_payload_uses_only_allowed_text_and_keeps_count_and_generation_identical` と `conversation_wire_moves_only_the_fixed_top_level_fields` は許可フィールド・指示とデータの分離・計数と生成の入力一致を確認する。登録画面の欄名は「世界の背景」で、空欄や登録後の訂正について案内する。 [入力試験](../../../crates/mederium-desktop/tests/resource_payload.rs) · [登録画面](../../../ui/src/ResourceEditors.tsx)
- **意味品質・残件**。住人の共通知識としてどう書くか、現実の常識との関係や秘密を書かない理由まで伝える説明は残る。自然な活用と過剰説明は既存の観察例で部分的に確認できる。具体的な SYSTEM 文言は提案段階。AC43 に併記された seed／STATE 候補は別の採否・検証範囲。**採用／一部実装済み**。 [設計改訂依頼の §5](../../development/POST_ALPHA_DESIGN_TASK.md) · [台帳](../../product/IMPROVEMENT_BACKLOG.md#imp-019)

<a id="imp-032"></a>

### IMP-032 住人の現在の行動の公開表示

- **実装済み（R27・R30、AC59〜63・AC87）**。PR #28（`fb9cb59`）で `decision-v3` と正常終端での原子的な公開行動・経験保存、通常観察の住人表示を統合した。当時のローカル41項目と、マージ後の engine 10・保存6・UI 70件などが記録済み。現行 `decision-v6` は行動本文と種別を含む5キー契約で、両方 null の継続と、本文・種別の組による更新を検証する。 [PR #28 の統合・回帰記録](https://github.com/mikoto2000/Mederium/pull/28#issuecomment-7289465409) · [当時の検証](../current-activity/RUN_RESULTS.md) · [現行の判断契約](../../../crates/mederium-desktop/src/resource_decision_contract.rs)
- **構造・表示**。`normal_turn_commits_actions_kinds_experiences_and_exclusive_recovery_once` は正常沈黙でも行動・経験等を確定し、再処理で重複しないことを確認する。通常画面の住人カードは確定した現在行動を表示する。変化の時系列は評価用の公開エクスポートにある `ActivityChanged` で追跡できる。カードの現在値と時系列の証拠は別々に照合する。 [統合試験](../../../crates/mederium-desktop/tests/generation2_turn.rs) · [観察画面](../../../ui/src/ResourceObserver.tsx) · [公開評価投影](../../../crates/mederium-desktop/src/experiment/memory_observation.rs)
- **意味品質・残件**。外から見える行動か、単なる言い換えか、人格・場の設備・発話と整合するか、静かな時間の存在感に寄与するかを残す。既存の自然な活動例にも、活動の区切りや場の活用に関して評定差がある。**採用／検証中**。 [台帳](../../product/IMPROVEMENT_BACKLOG.md#imp-032) · [#265](https://github.com/mikoto2000/Mederium/issues/265)

<a id="imp-039"></a>

### IMP-039 日常の会話を促す発話判断

- **実装済み（R25・R02・R06、AC57。後継の共通原則は AC113）**。PR #25（`966204c`）の `decision-v2` は相づち・短い感想・質問・自発雑談を許容し、話さない選択も維持した。当時のローカル40項目、マージ後の判断関連4件・UI 69件が記録済み。現行 `decision-v6` にもこの指示がある。AC57 の3キーは導入時の版の契約。後継の共通プロンプトは IMP-067 で追跡され、体験評価 ver.2 で正式採用された。 [PR #25](https://github.com/mikoto2000/Mederium/pull/25) · [当時の検証](../observer-polish/RUN_RESULTS.md) · [現行の判断契約](../../../crates/mederium-desktop/src/resource_decision_contract.rs)
- **構造**。`valid_all_false_is_normal_silence_but_invalid_utterance_or_interruption_publish_nothing` は、判断済み全員 false の正常沈黙と、発話不良・中断で公開しない経路を区別する。 [現行の engine 試験](../../../crates/mederium-engine/tests/resource_turn.rs)
- **意味品質・残件**。導入前の117〜146ターンは発話2、正常沈黙24、中断4、失敗0。沈黙24件は全員 false と記録済み。後継の共通プロンプトを含む本人の体験評価 ver.2（135〜319）は31/40、自然さは ver.1 の2から最終4。評価条件の差があり、IMP-039 単独の改善幅は未評価。発話率の最大化を目標にせず、自然なきっかけ・自律復帰・話題の広がりを [#265](https://github.com/mikoto2000/Mederium/issues/265) で扱う。**採用／検証中**。 [本人の ver.2 評価](../CONVERSATION_EXPERIENCE_V2.md) · [台帳](../../product/IMPROVEMENT_BACKLOG.md#imp-039)

<a id="imp-045"></a>

### IMP-045 発話本文への話者名の混入防止

- **実装済み（R03・R10・R11、AC67）**。PR #30（`15cb77b`）で導入。当時のローカル42項目、マージ後の engine 12・保存7・発話指示1・UI 72件などが記録済み。現行の `utterance-v6` は名前ラベルを禁止し、`validated_speaker_utterance` は当選者名と完全一致する先頭ラベルを一度除いて本文を再検査する。生成失敗後の通常観察の同一話者での再試行は R44 の既存契約。 [PR #30 の統合・回帰記録](https://github.com/mikoto2000/Mederium/pull/30#issuecomment-7292505439) · [現行の発話指示](../../../crates/mederium-desktop/src/resource_decision_contract.rs) · [本文検証](../../../crates/mederium-engine/src/resource_turn.rs) · [要件](../../product/REQUIREMENTS.md)
- **構造・表示**。現行 engine 試験には半角・全角コロン、呼びかけ・文中・引用・他者名の保持、空本文・長さ上限の検査がある。同じ本文を公開と在席者の経験に使い、保存の `speaker`・`text` と通常画面の名前・本文は別項目。 [engine 試験](../../../crates/mederium-engine/tests/resource_turn.rs) · [公開・経験の保存](../../../crates/mederium-desktop/src/generation2/turns.rs) · [観察画面](../../../ui/src/ResourceObserver.tsx)
- **本人確認・残件**。元の画面報告は不具合が発生した根拠。修正版を本人が操作して確認した記録は今回の資料から確認できなかった。確認対象は、発話の見出しに話者名が1回あり、本文の先頭に余分な同名ラベルがないこと。公開済みの表示から補正前の出力や混入率は判定できない。話者名を伏せた人格識別は別の指標。**採用／検証中**。 [当時の不具合と検証](../dialogue-speaker/RUN_RESULTS.md) · [台帳](../../product/IMPROVEMENT_BACKLOG.md#imp-045)

## 既存の観察結果

### #116 長期の実利用

| 系列 | 製品版の根拠 | 評価区切りと終端 |
| --- | --- | --- |
| 改善前 | 研究ノートは旧通常版の実行ファイル `e28b07a` とアプリの DB を照合したと記録している。 | **932** は利用者が決めた探索評価の区切り。公開された DB 照合結果では **938** まで通常確定し、**939** は中断で終端した。 |
| 改善後 | クリーンスタート環境として `cac7fd3e2bb0b4c692e12e3677066f0812f7944a` の Windows 通常版を準備済み。準備時点では利用者による初期設定・観察は未実施で、提示ログの実適用ビルドと用途別モデル・推論設定等の照合は未確認。 | 1,000ターン到達時に提示された表示ログの末尾は **1,049**。実際の停止操作と DB の最終確定ターンは未照合。 |

[研究ノートの環境準備・旧系列の照合・新系列の開始](https://github.com/mikoto2000/Mederium/blob/658d35246a0af69ed045d92592d14fa920d154aa/verification/memory-comparison-phase3e3b/RESEARCH_NOTE.md#L210-L222) · [1,000ターン到達時の記録](https://github.com/mikoto2000/Mederium/blob/658d35246a0af69ed045d92592d14fa920d154aa/verification/memory-comparison-phase3e3b/RESEARCH_NOTE.md#L376-L378)

| 範囲・分母 | 観察できた事象 | 判定の限界 |
| --- | --- | --- |
| H1 導入後・空間制約改善前の系列。805〜892の88ターンは会話56・明示沈黙32、893〜932の40ターンは会話8・明示沈黙32。 | 628のお開き提案から925の歩行描写まで297ターン差。900〜905で話題が展開し、906〜924は明示沈黙、925〜926に会話が復帰した。利用者はまとめて読むと展開に物足りなさを感じた。 | 帰宅・歌唱は公開描写として扱う。実際の退出・行動状態と H1 の寄与はこの表示から判定できない。途中のモデル変更があり、正式な全区間採点は未完了。 |
| 空間制約改善後の新規系列、1〜1,000。会話724、明示沈黙259、提示資料に未記載17。 | 953〜961の明示沈黙後、962で以前のタルトの話題が再開。観察目標の外側では1,043に作業の完結、1,044に労いが描写された。 | 明示沈黙と未記載は別。適用版・モデル・設定を統制した比較ではなく、記憶の参照元や欠落区間の状態は未確認。1,063以降の話題の種投入後は、無介入の観察に合算しない。 |

公開された範囲の根拠は [#116](https://github.com/mikoto2000/Mederium/issues/116) と [長期観察の研究ノート](../../../verification/memory-comparison-phase3e3b/RESEARCH_NOTE.md)。観察ログの抜粋と実機の完全な状態は証拠の範囲が異なる。

### #222 の合成検証と #243 の比較結果

- [#222](https://github.com/mikoto2000/Mederium/issues/222) の合成検証は、同一ターンの明示沈黙と公開行動、停止と欠測、活動の休止・再開と右打ち切りを区別できることを示した。PR #240 の記録は Python 31件、Native 28件（既定除外2件）、1,201イベント照合、固定8ケースの出力16件一致。合成検証で確認できるのは観測・採点契約の動作。 [合成検証結果](../../experiment-evaluation/EXPERIENCE_EVALUATION_RESULTS.md)
- [#243](https://github.com/mikoto2000/Mederium/issues/243) は A（日常）→ B（夜の探索）の固定順、独立 Fresh、同じ3住人・同一モデル、各1回・各100正常ターン・60秒間隔、欠測各0。WORLD と PLACE の同時変更による記述比較で、設定ごとの因果効果は判断できない。再参照は [PR #274](https://github.com/mikoto2000/Mederium/pull/274) が公開した[匿名報告](../issue-243/RUN_RESULTS.md)に限った。比較時の実行 SHA や実効設定の詳細は当該公開報告の範囲で扱い、棚卸しの基点 SHA を実行版として扱わない。

以下の数値は匿名報告の独立した二票を評定者 A、B の順に転記した。差や判断不能は元の分母で保全した。

| 観点 | 匿名報告で確認できた範囲 |
| --- | --- |
| WORLD と場の整合・活用（IMP-019・IMP-032） | 条件 A の世界整合・世界活用は両票とも候補0で率なし。B の世界整合は5/5・8/8、世界活用は5/7・7/8。場活用は A が4/5・4/4、B が6/8・9/11。B-PU-07（76〜92）は自然な未使用と有意味な活用で分かれた。B-OW-02（11〜20）の足元注意の反復は両票で確認され、過剰適応は B 全体で1/10・0/9（後者は判断不能1）だった。 |
| 公開行動と自然な完結（IMP-032） | A-ACT-04 の収納は100ターン目にも継続し、両票とも右打ち切りとした。79〜80の成果は局所進展と別目標の完了に分かれ、閉じた明示目標の自然完了は A が3/3・4/4、B が1/2・1/2。B では明示沈黙と公開行動の同居も記録された。 |
| 沈黙、自発的な話題、反復（IMP-039） | 明示沈黙は A 3/100・B 14/100で両票一致。自発話題は A 4件・6件、B 6件・5件。反復は A 39/97・44/97、B 27/86・23/86。新情報は A 52/97・51/97、B 45/86・54/86。分母は条件ごとの全発話。本人の継続観察意欲は未回答。 |
| 話者ラベル（IMP-045） | 匿名報告に修正版の画面表示を本人が確認した記録はない。話者識別は名前を伏せた別標本の評定で、A 0/3・9/12、B 3/3・11/12。両票の標本は各条件で重複0。 |

### #265 へ引き継ぐ判定規則

- 根拠に版・観察窓・ターンまたは公開イベント・必要な設定箇所を付ける。公開発話の描写、公開行動の変更、参加・退出イベントを区別する。場外の予定・思い出・想像は自然な会話として扱い、現在の場の前提に反する移動・完了を描写した場合は明示制約と照合する。盤面・座標・内部理由・私的記憶は公開観察の判定範囲外。
- 正常沈黙、休息、窓末に継続する活動は個別に記録する。処理の失敗・中断・停止と資料の欠測を別欄に置く。未記載から沈黙や停止は確定できない。活動の自然完了は着手と明示目標があり観察窓内で閉じたものを分母とし、休止・右打ち切り・欠測・判断不能を別掲する。
- WORLD・PLACE の整合、活用、過剰適応は各軸の判定済み機会が分母。候補0・適用外・判断不能・欠測は区別する。反復と新情報は全発話、人格識別は話者を伏せて評定した発話が分母。自然さと断続観察の魅力は本人評価に残す。 [評価規則](../../experiment-evaluation/EXPERIENCE_EVALUATION_DESIGN.md) · [再評価の受入条件](https://github.com/mikoto2000/Mederium/issues/265)

## 本人に残す確認

| 確認項目 | 既存の追跡先と確認方法 |
| --- | --- |
| 活動の自然さ、沈黙中の存在感、会話の自然さ・自律復帰、断続観察での再訪意欲（IMP-019・IMP-032・IMP-039） | [#265](https://github.com/mikoto2000/Mederium/issues/265) の既存票・評価観点に対応付ける。長期事例は [#116](https://github.com/mikoto2000/Mederium/issues/116) に保全。 |
| 「世界の背景」欄の説明で何を書くか理解できるか（IMP-019） | [IMP-019 の残作業](../../product/IMPROVEMENT_BACKLOG.md#imp-019)。既存の画面表示や合成画面で確認可能。具体的な案内文言を変更する場合は別の提案・採否として扱う。 |
| 修正版で見出しの話者名と本文を読み分けられるか（IMP-045） | [IMP-045 の残作業](../../product/IMPROVEMENT_BACKLOG.md#imp-045)。公開済みの修正版表示または同等のオフライン合成表示で本人が確認できる。過去の履歴書き換えや装飾付き・多話者ラベルへの拡張は別課題候補。 |

## 検証と範囲

- 設計の証拠基点は PR #8・#12・#25・#28・#30・#240 の統合コミットを祖先に含む。#243 匿名報告の SHA-256 は PR #274 の記録 `d34984373c64b3af6cb8215e1f0ca9722e8beed1c4a43d7848dc20c9ea833cc9` と一致した。
- 今回の差分は Markdown 2件。公開済み資料と基点のソース・試験定義に限って証拠を照合した。通常画面の確認は表示実装と既存記録の照合まで。実機での追加観察、新規生成、実 LLM・追加送信、利用者の DB・非公開記憶の参照は未実施。
- 差分の安全確認では、実行・承認・送信・情報境界・予算・停止・再開・資格情報・CI の変更、および秘密や非公開の観察素材の追加がないことを確認した。要件・AC の定義と依存関係は変更対象外。
- 文書検査の結果は `python -B scripts/check_docs.py` が Markdown 485件、`python -B -m unittest discover -s scripts -p test_backlog_contract.py -v` が12件成功。`git diff --check` も成功。
