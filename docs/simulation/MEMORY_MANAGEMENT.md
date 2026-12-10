# 記憶管理仕様

> 2026-12-01 C0後継契約: [元気・世界トークン予算](../design/ENERGY_WORLD_TOKENS.md)。ADR0020/R29〜32/AC77〜94。圧縮は本人energyとworld tokenへ計上する。元記憶/coverage/head CAS/承認新実行は維持。回復/care/Dormantで架空の経験や記憶を生成しない。 C0時点の製品は未切替であり、旧仕様の対象部分は履歴として区別する。

## Phase 0 の検証範囲

[V11](../verification/phase-0/V11-MEMORY.md)でscalar/UTF-8 coverage、SQLiteの選択attempt+revision CAS、元本文/staging保持、無縮小/深さ16/128呼出し停止を確認。graphemeをまたぐ表示上の分割はあり得る。元データは結合で完全復元する。raw8192/summary2048/深さ16/128段階は品質・負荷の適正値を実証した値ではなく候補。P2/P4で予算/kill復旧/再注入抑止を製品DBで統合し、実要約品質は別評価する。

状態: 2026-11-28 外部レビュー修正版。関連R06/R07、H-04/H-07/M-01。本人在席時の公開経験と本人の意思/当落の世界内投影だけを保持。判断不参加・予算枯渇でも在席者は公開経験を蓄積し、不在時の出来事は追加しない。沈黙も経験ターンとして数え、PLACE全履歴を本人へ与えない。

## 範囲と容量

既定100経験ターンで古い20%（20）を累積主観要約へ統合、直近80を直接保持。100到達時に要約必要を記録し、次判断前に圧縮する。閾値未満でも文脈/token限度なら圧縮。失敗/予算不足では元記憶/active headを保持し、当人の次判断を止める。他の活動可能者は継続、全員予算不足はBudgetWaiting、設定/技術問題ならPaused。

生記憶上限は次LLM入力の制限で、保存された経験を無断削除する上限ではない。公開履歴は全件保持、圧縮済み生経験を通常判断/発話へ再注入しない。要約LLMだけが指定対象範囲を処理できる。本人の人格/モデル編集でも記憶を維持し、個別記憶の直接編集は提供しない。

文脈はsystem+SOUL+WORLD+PLACE+参加者名+必要な本人元気+既存要約+対象経験+最大出力+adapter overhead+安全marginの合計。旧初期候補のraw=min(8192,残文脈50%)、summary=min(2048,20%)は履歴とし、現在の目標・生成枠はR23節を参照する。モデルprofileの合計検証を優先する。SOUL等の必須固定部分と最低出力だけで収まらなければMemoryConfigurationBlocked、設定短縮/モデル変更へ誘導する。モデル能力の手動補完/見積り確度は[LLM_INTEGRATION](../design/LLM_INTEGRATION.md)。

## 分割・再圧縮（H-04）

job開始時に本人ID、active head revision、source summary/経験集合、モデル/プロンプト/見積りrevisionと目標tokenを固定する。入力snapshotは本人用投影後の内容で、管理イベントを混ぜない。

1. 複数ターン→単一ターン→イベント/経験→本文fragmentの順に粒度を縮める。既存累積要約自体が大きければ同じfragment処理を先に適用する。巨大な一件を理由に永続活動不能としない。
2. 本文はUTF-8 decode後のUnicode scalar境界で分割し、元source ID、UTF-8 byte開始/終了、hash、順序、前後継続flagを付ける。結合すると元本文へ完全一致し、重複/欠落を禁止。書記素境界を優先するが、巨大な結合文字列ではscalar境界まで縮めてよい。途中句は「元イベントの一部」と明示し、独立した新しい出来事と見なさない。
3. 各fragmentに本人/公開範囲、発話者と順序の最小ラベルを付け、入力上界+出力+overheadを毎回再算定する。制約に入るまで分割し、最小1 scalarと必須contextでも入らなければ設定修正で停止。文字数切捨てで通さない。
4. fragment要約をstagingへdurable保存し、複数を目標内の中間要約へ段階統合する。既存summaryの再圧縮もstaging内で行い、SOUL/WORLD/PLACE自体を要約で改変しない。結合順はsource順、各sourceのcoverageを追跡する。
5. 全対象がcoverage証明付きで統合され、出力/schema/token検証を通った時だけ、元head revisionとjob generationのCASでactive head+summary+compacted rangeを一括commit。失敗/競合時はactive head不変、支出は結果採否と独立に精算する。

終了条件（R23改訂）: sourceのcoverageと有限の深さ/段階数で進行を管理する。生成結果の短縮率は採用条件にしない。要約対象の推定量の50%は努力目標であり、完成した出力が元以上でも、出力枠などの採用条件を満たすなら保全・統合できる。jobの深さ16、LLM段階128回を初期候補のhard cap（P0で妥当性検証）、上限達時はstagingを保存して管理者の確認待ち。残り範囲から別jobへ継続する場合も明示許可・新しい有限上限を要する。無限自動job生成はしない。

## 中断・復旧（H-07）

予算不足は未送信段階を待機、成功済みstaging/coverageは保持。送信後crash/切断は本文取得状態と口座精算状態を別管理する。料金だけ判明しても段階成功とはしない。

- providerに結果照会があれば、request IDとinput hashに対応する完全本文を取得して検証する。usage照会だけでは本文復旧を成功としない。照会が有料なら別の明示許可と予約が必要。
- 本文が失われた段階はMemoryResultMissing。通常M07/D10（DEV O04）で記憶本文なしに旧実行・残hold・追加費用上限・対象範囲を表示し、利用者が「この段階を新規実行」と明示した時のみ新execution IDで予約する。
- 旧execution/利用実績/Unknown holdは保存し、同一IDの無条件自動再送は禁止。新実行は`replaces_execution_id`で関係を記録するが、旧実績を0へ置換しない。新予約と旧hold両方が予算制約に入る。
- 成功済み中間要約をinput/model/prompt revisionが一致する範囲で再利用し、失われた段階だけやり直す。モデル変更は新job generationを作り、非互換stagingは監査用保持し無理に再利用しない。
- 一つのstepで採用できるattemptは一つ。明示再実行の受理transactionでstep generationを進め、遅延した旧応答は料金だけ記録しhead/coverageへ採用しない。二重commitをCASで防ぐ。

復元/部分精算の後も同じ規則。原データはあるため、設定修正・必要予算確保・新実行承認で復旧できる。ただし追加費用なし/任意の小モデルで必ず完了する保証はしない。[DATA_MODEL](../design/DATA_MODEL.md)、[ERROR_HANDLING](../design/ERROR_HANDLING.md)参照。

## 初期記憶と自然言語状態（R20 / IMP-008〜010、未採用候補）

初期記憶方式比較: summary seedは既存headと圧縮経路を使え容量が明確、生経験seedは仮のturn/在席証拠を偽造しやすい。推奨はsource=UserAuthoredInitialの主観summary seed一つ。空も可、忘却不能pinなし、通常要約と同じ容量/再圧縮/予算/失敗保全。合成の公開eventや架空turnを作らない。サイズ上限は既存summary/context合計で検証し、固定32KiB候補だけで文脈適合を保証しない。

agent作成時/活動前にのみ編集可能。最初の本人活動準備transactionで`activity_started`を永続lockし、その後の送信許可/本人経験の追加より先に確定する保守案。未送信失敗でも一度lockしたら戻さない。作成だけではlockしない。途中参加の新agentは自分のseedのみ、再参加/一時停止/再起動では解除しない。既存に経験/実行があるagent移行はlocked、証拠不明も安全側locked。fullはlock/headを保持、definitionsのseedは明示新規agentへの取込のみで既存上書きなし。既存記憶を初期入力へ流用しない。

STATE比較: mood/interest/intentionの3fieldは分析しやすいがschema/入力負荷増、単一自然言語stateは最小だが意味分離が弱い。まず単一任意text（上限1KiB候補）で評価、必要性が示された場合だけ3fieldへ。独立の好感度/感情ゲージ/達成目標なし。他者印象はMEMORYを使用。

採用時は既存Decisionの別版出力へ任意更新を組み込み追加LLM0を推奨。未判断/予算不足/不正/LLM errorでは旧値維持。検証済み判断の更新は非当選/正常沈黙でも採用候補、発話後や他者発話だけでは追加推論しない。更新は本人turn結果のcommitでCAS、公開会話と同じsnapshot由来、途中中断は未commit更新を破棄。usage精算は採否と独立。公開event/通常通知へstate変化を出さず、本人の次入力/DEVだけへ。急変/繰返し/空更新の品質はbaselineとの差で評価する。

任意サイズ、lock時点、Decision v2と採用範囲はQ46の判断待ち。P4のhead/coverage/元記憶保全を先行し、採用決定なしにschema/製品コードを追加しない。

## Phase 4 の製品実装（2026-11-29）

R06/R07/R14/R15、AC06/07/09/10/34/39、C37/C38、M-13/M-14。[実行記録](../verification/phase-4/RUN_RESULTS.md)を参照。実装は既定100/20と `max(1,floor(N*p/100))` を維持し、正常完了だけ必要な次prefixを再評価する。失敗した有限枠は自動更新しない。深さ16・生成128・同一世代の計測intent1024を実装上限とし、明示継続で1/8/32/128生成の新しい有限世代を発行する。旧世代を封じ、成功stagingと保存候補の後処理だけを引き継ぐ。旧Unknownと旧費用を消さず、新実行の最初のattemptへ旧失敗executionの関係を保存する。

モデル別の同一frame計数差分は進捗・目標量の指標であり、厳密なtoken上界ではない。全生成の文脈/費用は完全なimmutable request bodyに束縛した従来の計数・予約gateで再確認する。未証明の推定を厳密Tokens/従量料金へ転用しない。本文分割は書記素候補を優先し、巨大な単一clusterではscalar境界へ縮小する。

一括読込は65536 turn/source/event行、本文合計64MiBの運用上限で事前拒否する。これはtoken予算ではなくメモリ資源の制限であり、切捨てて送信しない。超過jobも本文を読み込まない明示的再評価で終了でき、元データは保持する。新設定でも資源上限を超える場合は処理を拒否する。無限の保存量で必ず圧縮完了する保証はない。

通常M07/D10は件数/固定原因/対象範囲/上限/旧保留だけを返す。DEV専用の読み取り専用検査は通常ビルドからDTO/collector/handler/frontend/ACLを除外する。初期seed/STATE/新default/JSONLの未採用提案は引き続き実装しない。


## R23: 50%努力目標と独立した生成枠

通常の100経験ターン整理では「これまでの累積要約＋古い20%の経験」が対象で、直近80ターン相当を直接保持する。経験の20%選択と、要約サイズの50%目標は別である。大きな対象は既存のcoverage付き工程へ分割する。各工程の対象量を既存のモデル別メーターで測り、`max(1, ceil(推定量 / 2))`を努力目標として伝える。段階統合やモデルの応答により最終サイズが厳密50%になる保証はなく、未達だけで停止しない。

生成上限は登録されたモデルの最大出力から始め、完全な要求が文脈に入る範囲へ縮める。推定量−1や50%目標を生成打切り上限にしない。全生成の予約・精算・Unknown・認証/経路・本文検証・1MiB資源上限・head/coverage/CASは維持する。採用後の次要求も既存の文脈gateで検証する。途中終了した応答を切り貼りして採用せず、完了・文脈適合・圧縮品質の成功を保証しない。

旧ジョブのPrepared/送信済み要求は同一IDで変更しない。旧job/stepの小さい枠が凍結済みなら、明示的な整理し直しで新しい計画を作る。元記憶・旧Unknownを保持し、無条件の自動再送はしない。[ADR0016](../adr/0016-summary-targets-and-generation-limits.md)。旧27行目の厳密減少条件と15行目の初期候補を今回の範囲では本節で置換する。


## AODとの関係（設計提案）

正常なSilenceRecordedを本人経験・判断・発話・圧縮sourceへ含める現行仕様を維持し、除外の実装/切替は保留とする。公開行動/情景が採用された場合だけ新kindを既存の在席/本人allowlistへ追加する案で、過去の未観察期間へ経験を補完しない。現在値のsnapshotと過去変更の記憶を区別し、Keep/同一表現のevent重複を作らない。

追加の公開短文による入力増加・圧縮頻度・使用量も比較対象とする。元記憶/coverage/CAS/Unknown/有限上限/50%努力目標を保護し、新しいkindを理由に原記録や沈黙を削除しない。[設計](../design/AMBIENT_OBSERVATION_DESIGN.md)、[比較](../quality/AMBIENT_OBSERVATION_EVALUATION.md)。


## 2026-12-01 公開行動の追加（R27 / IMP-032）

[確定契約・データ・原子境界・情報投影・UI/DEV/ZIPへの影響](../design/CURRENT_ACTIVITY.md)を今回の追加仕様とする。判断はdecision-v3（必須nullable currentActivity）、発話はutterance-v2、公開変更イベントはActivityChanged。旧3key判断/公開行動未採用の記述はこの範囲で置換し、沈黙の保存/経験/入力と既存の安全会計・秘密境界は維持。[受け入れ検証](../verification/current-activity/RUN_RESULTS.md)。


### 記憶整理プロンプトの版

指示・素材の投影、新旧版の継続・再計画、計数と送信の結合は[記憶整理プロンプト契約](../design/MEMORY_SUMMARY_PROMPT.md)を参照する。記憶の有用性と観察の自律継続性は[後続Alpha評価](../quality/SIMULATION_EVALUATION.md#記憶整理プロンプトの比較評価-imp-073)で比較する。
