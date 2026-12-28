# 発話機会と観察できる日常の設計案

状態: **調査・設計提案。製品機能の採用/実装ではない。** 2026-12-01。調査基点main `e4a0990b0e04725413c3988e94d8f727802a8332`。[依頼正本](../development/AMBIENT_OBSERVATION_TASK.md)、[比較評価](../quality/AMBIENT_OBSERVATION_EVALUATION.md)、[実装順/テスト](../development/AMBIENT_OBSERVATION_PLAN.md)、[表示モック](../ui/wireframes/ambient-observation.html)、[表示案PNG](../ui/wireframes/screenshots-ambient/O01-public-activities.png)。

## 1. 今回確定したことと未決のこと

| 区分 | 内容 |
|---|---|
| 確定した方針変更 | 正常沈黙の保存/経験/判断/発話/圧縮入力を維持。入力除外は当面保留。観察価値と長時間の消費を併せて評価 |
| 既に実装済み | PR #25/26のdecision-v2、テーマの即時受け付け表示、住人画像。新しい依頼で自動撤回せず、比較の固定条件として明示 |
| 優先して設計する候補 | IMP-031の判断参加抽選見直し、IMP-032の公開行動、IMP-029の情景。具体方式と製品着手は未承認 |
| 採用済み観測機能の範囲 | IMP-006はMemory Inspectorが一部実装済み、IMP-007は形式設計。今回だけで全DEV/JSONL実装を始めない |
| 将来候補 | IMP-033コンパクト表示、必要時の追加プロンプト比較、表示上の沈黙集約。今回の採用/実装には含めない |

依頼§10の候補文言を新しく適用しない。既承認のdecision-v2は現行baselineとして固定し、その有効性は未評価のまま区別する。旧3keyの本文契約とprompt名decision-v2は別概念である。

## 2. 最新コードの実装調査

| 項目 | 実際の動作 | 根拠 |
|---|---|---|
| 元気 | `floor(100 × available / capacity)`を0〜100へ制限。capacity=0は0。時間回復なし | [Balance::energy](../../crates/mederium-domain/src/budget.rs) |
| 判断準備 | 記憶整備/再読込、用途別のサイズ/料金/予約可否を確認してから参加者を抽選。exact方式では非参加となる住人も計数準備の対象になり得る | [run_one_inner](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/crates/mederium-desktop/src/driver.rs)、[prepare_decisions](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/crates/mederium-desktop/src/driver/live.rs) |
| 参加抽選 | 安定ID順に `can_decide && draw(0..99) < energy`。予算等の条件は抽選の外にも存在 | [TurnMachine::new](../../crates/mederium-engine/src/turn.rs)、[participation](../../crates/mederium-domain/src/turn.rs) |
| 判断入力 | 本人SOUL/経験、WORLD/PLACE、在席者名、**energyも入力**。独立した固定snapshotを利用。実装の呼出しはforループで逐次であり、並列呼出し実装と呼ばない | [request/run_one_inner](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/crates/mederium-desktop/src/driver.rs) |
| 判断応答 | bool/0〜100整数/短い架空理由の3keyのみ。追加fieldは拒否。promptはdecision-v2 | [DecisionBody](../../crates/mederium-desktop/src/purpose_contract.rs)、[prompt](https://github.com/mikoto2000/Mederium/blob/a0f0a899595369ed73df09bd411937e28c1d6d75/crates/mederium-desktop/src/inference_binding.rs) |
| 候補 | 正常な判断、wants=true、desire>0、精算後の元気>0、発話の安全な予約可否が必要 | [candidate_weight](../../crates/mederium-domain/src/turn.rs)、[refresh_candidate_budget](../../crates/mederium-engine/src/turn.rs)、[prepare_candidates](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/crates/mederium-desktop/src/driver/live.rs) |
| 発言権 | 整数 `desire × energy` の重み付きで最大1人。全員の候補準備/精算後に抽選。重み総和0は抽選値0、再抽選しない | 同上 |
| 正常/異常 | 選択者なしは正常沈黙になり得る。選択者がいるが正常な判断が全くない場合はFailed。発話生成失敗もFailed。予算/記憶/中断の状態を沈黙率へ混ぜない | [TurnMachine::arbitrate/finish_utterance](../../crates/mederium-engine/src/turn.rs)、driver |
| 公開・経験 | Theme/入退出は実ターン開始時にPlace event化し在席IDへ投影、その後本人入力を再読込。発話/正常沈黙/本人判断・抽選の保存は終端transaction | [turns](https://github.com/mikoto2000/Mederium/blob/6da47b880ab16ac375da23b19167ca644a1d394a/crates/mederium-desktop/src/turns.rs)、[reload_memory_inputs](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/crates/mederium-desktop/src/driver.rs) |
| 沈黙入力 | SilenceRecorded→本人のPublic経験、記憶sourceのallowlist双方に含まれる。圧縮しても元記録/coverageは保全 | [agent_experiences](https://github.com/mikoto2000/Mederium/blob/6da47b880ab16ac375da23b19167ca644a1d394a/crates/mederium-desktop/src/turns.rs)、[memory::project](../../crates/mederium-desktop/src/memory/snapshot.rs) |
| 観察UI | 名前/画像/元気/公開ログ。AgentViewの既存activityは処理段階でserialize対象外。**この技術fieldを現在の行動として公開してはならない** | driver、[SimulationPanel](https://github.com/mikoto2000/Mederium/blob/b8905bb3cbc99c083605c712e459359be806038e/ui/src/SimulationPanel.tsx) |
| 行動/情景 | 現在の行動の保存/公開、Scene専用のイベント/commandは未実装 | 同上、[migration0004](https://github.com/mikoto2000/Mederium/blob/e802a335a778d7279db96fba53ef196107ddab91/crates/mederium-desktop/migrations/0004_turns.sql)、[management](https://github.com/mikoto2000/Mederium/blob/6da47b880ab16ac375da23b19167ca644a1d394a/crates/mederium-desktop/src/management.rs) |
| ZIP | 製品import/exportはP5未実装。文書のformatVersion2を実装済みと扱わない | [EXPORT_FORMAT](EXPORT_FORMAT.md) |

`weight = desire × energy / 100`は比例重みの説明としては同じだが、実コードは割らず整数積で保持する。整数除算で切り捨てるとdesire=1/energy=1の候補が消えるため、既存の整数積を維持する案を推奨する。

## 3. 確認できた事実と原因候補

- 依頼中のスクリーンショット暫定値は16完了turn中5発話/11沈黙、連続6。原ログ/モデル/版/母集団を確定できず、他の期間と合算しない。
- 直前の読取専用集計はturn117〜146の30件で発話2/沈黙24/中断4/失敗0。正常終端26件を分母にすれば2/26、開始/終端全30件なら2/30であり別指標。42の正常な判断event中trueは3。沈黙24ターンは全員false、判断なし4ターンは中断と対応する。
- 同期間の凍結済みDecision紐付け43件は**decision-v1**。42正常eventとの差は送信回数/使用量0の証拠ではない。本文/架空理由/鍵は読まず、実APIも実行していない。これは最新v2の効果測定ではない。
- 当該範囲では「発話希望者がいたのに抽選の沈黙枠に落ちた」という説明は成立しない。抽選には追加の沈黙枠がない。本人の判断がfalseだった理由は未確認。
- 二段階の元気制御、モデル/SOUL/WORLD/PLACEの影響、沈黙による自己強化、入力/JSON不正、文脈/予算/接続エラーは独立して調べる。集計だけから因果を断定しない。

## 4. 観測基盤の現状と不足

| 観測対象 | 既存の証拠/画面 | 不足する記録・将来の設計 |
|---|---|---|
| 世界/在席/turn/outcome | simulation_turnsのsnapshot/participant_ids/outcome/terminal_result、公開event | turn別の一覧/期間集計UI、開始だけの未完了を分母へ分離 |
| 正常な意思/欲求/架空理由、当選 | Self eventと本人経験、記憶検査 | 参加しなかった理由と全候補除外の閉じたcode。モデル内部推論は収集しない |
| 判断参加の乱数/重み | ランタイム入力に存在、保存eventの一部から再計算可能な範囲あり | 当時の全参加draw/精算後元気/除外理由を完全に復元できるとは限らない。既存値だけのコピーが必要 |
| LLM成否/usage/料金 | executions/inference_evidence/receipt/fee_facts/reservations、通常の利用明細 | 住人・turn・用途を横断するDEV view、欠損/遅延精算/usage Unknownの集計 |
| 実入力/記憶 | 独立Memory Inspector、read-only pagination、source/step/Unknown/予算 | 全turnの完全入力/出力/期間復元ではない。任意全文保存は機密面の別承認/設定候補 |
| JSONL | [既存の形式案](DIAGNOSTIC_TRACE_FORMAT.md)のみ | 製品writer、bounded queue、rotation、Gap、run manifest、欠番検証。SQLiteの存在はJSONL実装の証拠でない |
| 公開行動 | なし | 導入後の旧/提案/確定値と採否理由、モデルの未確定案を通常UIへ流さない |
| CPU/メモリ/容量 | 既存の通常OS観測が可能 | run別の一定間隔サンプル、記録負荷・trace容量の比較。新しい世界内時計は作らない |

最小案は既存確定結果からDEV専用のread modelへ投影し、原commit後に非ブロッキングのbounded queueへ複写する。型allowlistを使い、資格情報/認証URL/HTTP header/内部推論は受け取らない。既存drawを記録し、観測のための乱数/推論は追加しない。trace失敗は業務commitを取消さずGapとDEV警告へ、沈黙/架空行動へ変換しない。run完全性falseなら比較の欠損を明記する。容量候補は現行形式案のqueue256件/8MiB、record2MiB、file16MiB、run256MiB、総計1GiBを再掲するだけで採用済みにしない。

## 5. 元気の役割の見直し案（IMP-031）

| 項目 | 現行 | 比較候補E1 |
|---|---|---|
| 判断対象 | 実行可否を満たし、energy/100の参加抽選に通る人 | 参加確率を使わず、用途別の活動/金銭/会計/文脈/記憶/接続条件を満たす在席者 |
| 意思/欲求 | 本人の3key判断 | 本人の判断を維持。falseを上書きしない |
| 発言権 | 精算後のdesire×energy、最大1人 | 同じ整数積と安全な発話予約を維持 |
| 判断promptのenergy | 含む | 最初は含めたままにして参加政策だけを比較。除去は別条件E1c |
| 元気の式/補充 | 既存口座派生値 | 変更しない |

**元気0の境界は未決。** `budget::plan::plan_account`は正の残高でも丸め元気0のActivityを拒否する。参加抽選だけの廃止では完全な責務分離にならない。

- E1a: 現在の予約gateをすべて維持し、その通過者の参加抽選だけを廃止。最小の比較だが元気0は引き続き判断できない。
- E1b: 目的別のDecision予約に限り、元気ではなく必要量<=安全なavailableを使う候補。金銭制約/Unknown/会計guard/口座期間/権利/実際の予約は維持。元気0は発言権の重み0のまま。単にdriverのチェックを削る案ではない。
- 先にAを比較し、原則の完全分離としてBまで採用するかはAOD-Q01で判断する。Bは行動更新がない段階では話せない判断に費用を使い得るため、行動導入後を含めて価値を評価する。どちらも今回は未実装。

同じseedでも参加drawを消すと以後の抽選列がずれる。比較fixtureは目的別に固定drawを供給し、観測有無で既存drawが増えないことを別テストする。製品RNGの全面改修は先取りしない。

## 6. 公開行動の契約案（IMP-032）

内面STATE（IMP-010）とは別の、壁から観察できる本人の短文1つを候補とする。固定行動一覧/感情ゲージ/スケジューラは作らない。現在の`DecisionBody`を緩めず、凍結された新しい本文契約`decision-body-v2`/新prompt候補`decision-v3-activity`を明示選択する。現行prompt decision-v2の本文契約は3keyのv1である。

```json
{"wantsToSpeak":false,"speakingDesire":0,"reason":"読み進めたい","publicActivity":{"kind":"Set","text":"ソファで本を読んでいる"}}
```

```json
{"wantsToSpeak":false,"speakingDesire":0,"reason":"このまま読んでいたい","publicActivity":{"kind":"Keep"}}
```

[候補JSON Schema](proposals/decision-public-activity-v2.schema.json)は実行系から参照しない。トップ4key必須、unknown field拒否、Keepはkindだけ、Setはkind/textだけ。textは提案上64文字/UTF-8 256bytes以内・1行・空白のみ不可。理由は既存500文字/2048bytes以内。JSON SchemaのmaxLengthだけではbytes/trimを検証できず、native/pure validationが別途必要。普段の行動表現は短い1文を促すが、文字数を切り貼りして成功扱いにしない。

省略/null/空文字を暗黙のKeepにしない。旧3keyは旧契約でのみ受理し、新契約ではpublicActivity必須。レスポンスに自己申告させた版やfield形状で自動downgradeしない。接続確認の既存3key契約と切り分け、providerが新形式を扱えるかは承認付き試験が別途必要。追加の行動専用LLMは使わない。

構造上の検証と「外から見える内容であること」は別である。bounded textでも私的な思考の漏出やPLACEとの矛盾を自動証明できない。reasonからのコピー、他者の行動/所有権/環境を確定する記述、内部処理の言い換えを禁止するpromptとgolden例を用い、品質/情報境界の人間評価を採用gateにする。資格情報echoの既存検査は全応答で維持。不確かな出力の自動修理/別LLMへの判定依頼は行わない。

## 7. スナップショット・確定・発話との整合

```mermaid
flowchart LR
  A[確定済み公開行動と本人経験] --> B[同一turn snapshot]
  B --> C[各人の独立判断と行動提案]
  C --> D[厳格な検証と非公開staging]
  D --> E[発言権と既存の発話生成]
  E --> F[成功した終端transaction]
  F --> G[公開行動の保存と差分event]
  G --> H[後続turnの在席者入力]
```

- 全員は開始時の確定済み公開行動を使う。他人の同turn未確定案や応答速度を参照しない。逐次実行でも独立性を保つ。
- 発話希望なし/非当選/正常沈黙でも、正常な判断のSetを採用候補にできる。Keepや同一正規化textなら新eventを作らない。正規化は前後空白のtrim/改行拒否とし、意味判定やUnicodeの自動書換えは行わない。
- 未判断/判断失敗/費用不足/契約不正はその人の旧値を保持。turn全体がFailed/Interrupted、guard破棄、commit失敗なら新しい行動は全員保留/不採用として旧値を維持する保守案を推奨。
- 正常なSpoken/Silent終端だけで、新公開状態・Placeの差分event・在席IDへの経験参照・turn結果を同一transactionで確定する。commit前にUIへ流さない。rollback/CAS失敗は全部巻戻し、課金/Unknownは既存の独立精算どおり保持する。
- 同じturn再commitは同一結果を返し二重eventを作らない。旧terminal_resultを新形式で書き換えず、旧版receiptと新形式を区別する互換検査を実装時に必須とする。source/revision/turn/placeは管理メタデータでありモデル本文へ出さない。

発話との整合はAOD-Q04の未決事項とする。

| 案 | 方法 | 評価 |
|---|---|---|
| A（最小比較の基準案） | 発話は既存text契約のまま。本人だけに正常な自分のstaging案を渡し、旧確定値と区別して整合を促す。他者には開始時の値だけ | 追加推論なし・既存形式を維持できるが、睡眠と発話等の意味的整合を自動保証できない。採用前に人間評価が必要 |
| B（整合性を重視する代案） | 既存の発話callを版付き `{utterance,publicActivity}` へ拡張。winnerの正常なSetを最終案、Keepなら本人の判断案/旧値を維持 | 追加callなしだが第二の契約/adapter/検証/移行が必要。max出力/トークン増加を計測し、旧text契約との自動互換にしない |
| 不採用の近道 | 眠る表示をルールで「話している」に書換え、追加LLMで整合を修理、他人の未確定行動を発話入力へ混ぜる | 架空動作/追加費用/応答順依存を招くため行わない |

A/Bともまだ製品に採用しない。どちらであってもモデルの「眠っている」等を世界の実体へ強制的に作用させず、最大一発話と安全gateを維持する。

## 8. データ・経験・ライフサイクル案

| 要素 | 提案 |
|---|---|
| 純粋な型 | PublicActivityUpdate=Keep/Set(text)、確認済みPublicActivity。既存のprivate Decision/reasonと別の型/投影。Tauri/SQLxをdomainへ入れない |
| 永続化 | 新table候補agent_public_activities(agent_id, place_id, text, revision, committed_turn_id)。初期は行なし/unknown。schema migrationは既存記憶/口座/receiptを変更しない |
| 履歴 | PublicActivityChangedのPlace event。開始時に在席した本人/他者だけを既存経験参照へ結ぶ。離席者に事後経験を付与しない |
| 現在値の入力 | 現在の在席者の確定公開行動だけをname/textで固定snapshotへ。本人の旧値も渡しKeepを自然な選択にする。技術IDやprivate stateは入力しない |
| 記憶 | new kindを経験/圧縮の同じallowlistへ追加する案。元記録/coverageを保護し、沈黙はそのまま。過去の未観察行動を後からMEMORYに補わない |
| 重複 | exact正規化text/Keepはeventなし。意味的に同じ言い換えの過剰更新は品質評価で測る。別LLMで同義判定しない |
| 停止/一時停止 | 直前の確定値を保持し新しい動作を生成しない。最後に観察した様子として表示 |
| 再起動 | 最後の確定値をrestore、Pausedと「前回の様子」。自動推論/自動再開/経過時間による新動作なし |
| 退席/再参加 | 行はlast observedとして保持する候補。現時点の他者入力からは外し、再参加時の新正常判断まで前回値と明示。場所が違えばunknownにする案 |
| 活動枯渇 | 旧値を維持。「疲れて倒れた」等を予算エラーから捏造しない。既存の予算案内は管理側へ |
| 同名の住人 | UI/永続化はagent_idで結び、LLMは公開名に限定。名前だけの曖昧さは品質上の残課題で、架空の属性や他人の秘密で補わない |
| full ZIP（将来） | 確定行と参照する公開履歴を保護付き復元、再起動同様last observed。古い活動口座/Unknownや記憶headへ巻き戻さない |
| definitions ZIP（将来） | 一時的な現在値をテンプレートへ混ぜず初期unknownを推奨。任意初期MEMORYやSOULへ行動を勝手に記述しない |

通常の観察DTOは現在値と公開ログを同じread transactionで読み、異なるcommitの内容を混ぜない案とする。既存observer_timelineの読み取り境界を拡張する最小変更を検討する。

現在の行動は記憶の代わりでなく、過去の変更eventも現在値の代わりではない。過去eventの記録は持続状態を永久に断定しない。毎turn同じ記述をappendせず、現在値のbounded snapshot追加による文脈増加/圧縮頻度も評価する。機密性のあるprivate STATE/SOUL/MEMORYを通常DTOへコピーしない。

## 9. 情景イベント案（IMP-029）

2026-12-28 のワンショット採用と #278 の実装・受入手順は、[情景イベントの検証記録](../verification/scene-introduction/RUN_RESULTS.md)を参照。以下の開始時公開方式は PR #27 時点の提案として保全する。

既存のTheme受理/管理境界/publication_pending/在席投影を再利用するが、kindはSceneIntroduced等の閉じた新種別に分ける。publication_pendingの現行CHECKは3種限定なのでmigrationが必要。自由なkindや命令実行系にはしない。

封筒ダイアログで「話題の種 / 情景描写」を選ぶ候補。情景は周りで起きた自然言語の出来事であり、発話・他者の行動・所有権を強制するcommandではない。既存同様のUTF-8/文字数/trim/冪等command制約で保存し、投入自体の推論0。次の実ターン開始transactionで一度だけPlace eventへ公開し、その時点の在席者の共通経験へ投影した後に判断入力を再読込する。

観察者の受け付け通知を即時に置くなら「情景を預かりました」と公開と区別し、上部の常設待機カードは作らない。原稿を既に世界で確定した出来事として先行公開しない。過去閲覧の追尾停止、停止/再起動の安全性は現行Themeに合わせる。

天候の持続変数/時計/自動イベント/GM/物理/在庫を追加しない。過去の出来事として経験を残すことと、現在もその天候が続くことは別。持続期間、矛盾する情景、WORLD/PLACEに反する文章、他者を強制する文章の扱いはAOD-Q06で判断する。行動が反応する保証はしない。

## 10. 観察画面の案

モックは通常・沈黙・停止/再起動後の3状態と中央送信dialogの内容例。原本PNGの色/円形/封筒を参照しつつ、後続指示のヘッダ削除・元気表示・住人画像・即時テーマを優先する。原本PNG/ALL_SCREEN_DETAILSは上書きしない。

アイコン/名前/元気の近くへ短い確定行動を表示する。長文は折返し、横スクロールを増やさない。現在の行動を編集する通常フォームや内部JSON、気分/欲求/理由/抽選は表示しない。毎turnのtoast/音/点滅/変更義務なし。初期unknownは「—」等で情報なしとし、技術処理の「判断中」を住人の日常に見立てない。行動が変わらず沈黙でも、静かに同じことをしている価値を評価する。

行動の変更eventは保存/在席経験/DEV分析へ残す一方、主チャットへ全件を常設列挙しない案を推奨する。アイコン付近の現在値と、必要時に見る公開履歴の行動カテゴリを分ける。現行timelineはPlace全種を読むため、新kind導入時に観察DTOの表示allowlistを明示する必要がある。表示を簡略化してもevent/記憶を削除しない。

コンパクト表示はこの表示modelを将来再利用できるだけで、別window/常時最前面/追加機能を今回採用しない。沈黙をUIでまとめる案も独立提案であり、内部event/本人経験/LLM入力を削る実験ではない。

## 11. 未決と採用gate

[OPEN_ISSUESのAOD-Q01〜AOD-Q08](../product/OPEN_ISSUES.md)で、元気0/参加政策、公開行動の採否、契約の形/上限、発話との整合、失敗/復元境界、情景の持続/矛盾、比較条件、trace方式/容量を人間が判断する。設計資料をmainへ統合しても製品の新方式を有効にせず、採用と実装着手を別に記録する。世界内時計/行動scheduler/GM/強制発話/最低発話率保証/専用行動LLM/感情数値は今回の候補に含めない。
