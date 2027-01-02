# 元気・世界トークン予算の確定契約（IMP-043）

> 世界トークン予算の設定・期間・残量・しきい値と予算連動の休眠は、2026-12-01 C0 当時の契約。後継の [ADR0021](../adr/0021-postpaid-world-token-cap.md) で事後計上に改訂し、#340 の PR #348 統合で通常版の予算設定・期間運用を廃止した。[現行の利用量記録](../product/REQUIREMENTS.md#issue-340-現行の利用量記録) · [旧上限参照の静的所見](../product/OPEN_ISSUES.md#issue-340-予算廃止の方針と現行の動作)

2026-12-01 C0。採用根拠は[依頼正本](../development/PERFORMANCE_ENERGY_TASK.md)と改善台帳の最新IMP-043。ADR0020 / R29〜32 / AC77〜94。[影響分析](../development/ENERGY_WORLD_TOKENS_IMPACT.md)、[実装計画](../development/ENERGY_WORLD_TOKENS_PLAN.md)、[試験計画](../quality/ENERGY_WORLD_TOKENS_TEST_PLAN.md)。本書は後続製品実装の契約であり、C0で製品を変更済みとはしない。内部容量・回復率は採用されたAlpha暫定値、実モデル品質は未評価。

## 2026-12-05 の本人元気の改訂

[ADR0023](../adr/0023-public-speech-energy.md) が、以下の旧契約のうち本人元気の消費対象と元気不足だけを理由とする判断・記憶整理待機を置き換える。新規ターンでは確定した公開発話本文だけで元気を消費する。元気0でも必要な記憶整理・判断を続け、発言権の重みは0となる。世界の上限到達時の休眠と使用量、過去の個人口座の復旧、元の記憶を維持する。容量・回復率・お手入れは同じ値を使う。

## 1. 資源と単位

世界の利用量キャップと住人の元気を独立させる。全製品生成（判断/発話/記憶整理/持続力評価等）は世界へ計上、判断/発話/記憶整理は本人元気にも計上する。持続力評価は本人元気に計上しない。接続確認は独立した有限の確認操作で、世界/元気へ混ぜない。アプリ共通追加キャップ、住人別固定予算、Requests方式、金銭保護/料金表を廃止する。

数量は非負i64トークン、合計/積はchecked i128から検証して戻す。負残量は利用可能量0として表示し、超過の実績を切り捨てない。金額をトークンへ換算しない。請求管理は接続先サービス、キャップは料金保証ではない。

## 2. 使用量正規化と送信上界

`NormalizedUsage`はinput/output各数量と根拠Reported/Tokenizer/ConservativeEstimate/Unknown、正規化契約版、関連executionを持つ。合計=input+output。cache hit/writeはinputの内数、reasoningはoutputの内数として検証し二重加算しない。既知の別枠成分があるadapterは総input/outputへ一度だけ正規化する定義が必要。未知成分/負数/小数/overflow/重複key/total不整合は曖昧なusageとして隔離し、0や既知の一部だけを完全な使用量としない。

優先順はAPI報告値→対応する固定tokenizer→保守的ローカル推定。各成分の根拠を保存し、混合根拠は推定ありと表示する。妥当な部分報告は保持できるが、欠けた成分は別に評価する。不正な報告を黙って推定へ置換しない。完全な応答/対象となる全token列を観測でき、契約が隠れた成分の不在/包含を保証する場合だけtokenizer/推定で精算可能。可視本文だけでreasoningの使用量を推測しない。送信後の応答消失/不完全な本文/包含不明はUnknown。

送信前は実際に送る凍結payloadとadapter/モデルrevisionから `R = inputUpperBound + maxTotalOutput` を計算する。コンテキスト内であることを別に検査する。UTF-8 byte数ベースの推定は、そのadapterのメッセージ/固定envelope分と安全余裕を含む上界契約を確認できる場合だけ採用する。一般的なbytes/token比を安全証明と呼ばない。output上限がreasoning等を含む総量へ適用されることも必要。上界不明なら上限なし世界でも送信しない。新しいtokenizerの網羅対応は先取りせず、現在の差替えテストに必要なEstimator portを置く。

既存の承認付きinput countは凍結payloadの計数証跡として再利用可能。非生成の計数HTTPと生成LLMを別種として記録し、計数HTTPをLLM生成回数へ足さない。無課金/0 tokenを料金上限の根拠にしない。計数のために無許可の推論や無限の再計数を追加しない。計数で得た数字だけでは送信承認にならない。 未claimの計数HTTPの有限期限と、完了済みの同一固定モデル・完全payloadの数量証拠は区別する。後者は現在の定義/記憶/契約/経路/資格情報と時計・新予約・一回claimをNativeで再検証した上で再利用でき、待機時間だけを理由に再計数や生成再送をしない。失敗/未完の計数を成功へ読み替えず、生成・復旧承認の期限やUnknown guardも延長しない。

## 3. 予約・精算・Unknown

要求snapshotはworld/agent/purpose、接続先/モデル/契約/資格情報/送信許可revision、payload fingerprint、予約period、R、起動世代と送信許可を固定する。秘密は含めない。世界と本人元気の必要分を同一短transactionで確保し、送信intent/一回限りclaimの後に通信する。通信待機中にSQLite transactionを保持しない。同一execution IDの再送は常に拒否する。

通信証跡、本文の採否、usage事実、各口座の精算状態は独立する。本文JSONが不正でも有効usageは失わず計上。HTTPエラーも無料/未送信と推測しない。未送信を証明できた場合だけ予約を解放する。送信事実が不明/応答消失ならholdを保持し、Unknown guardを立てる。観測事実は先に耐久保存し、世界/元気の口座別精算は独立した冪等target/deltaで追跡する。一口座の失敗で他の観測事実を消さない。全必要精算が済むまで次の活動を許可しない。

実績A<=RはAを計上して残holdを解放。A>Rは全Aを記録・計上し、世界と元気のraw残量は負になり得る。超過分/上界違反guardを残して新規送信を止める。回復や上限変更でguardを消さない。上界違反guardの解除は、全実績と必要口座の精算済み・他Unknownなし・修正した上界/モデル契約revisionの検証・当該違反を示す明示review承認を条件とし、元の超過実績/負残量は保持する。元気の表示/抽選ではmax(0,raw残量-held)を用いる。現在期間の世界残量も負値を内部保持し、UIでは超過と利用可能0を区別する。

request本体/設定snapshotは不変。usageの推定・報告・手動確認は追記factと精算receiptへ保存し、元の根拠を上書きしない。再精算は差分だけ。Unknownを0と確定するshortcutは設けない。後から利用明細等の数量証拠が得られた場合は、出典/数量を確認する既存review相当の手順で追記factと口座別精算を行う。未知のまま一括で全holdを解放する操作は設けない。復旧は既存のreview→明示承認→新ID/新予約、旧hold/元記憶保全を維持する。終了不明の Unknown を残して復旧する追加試行は旧holdと追加Rを示す有限一回の専用承認を使う。通常観察の完全応答の利用量 Unknown は [R44](../product/REQUIREMENTS.md#r44) に従って扱う。

## 4. 公平なcohort予約と無推論ターン

ターンごとに公開snapshotと対象集合を固定する。記憶整理の各有限wave、判断全員、当選者発話の順にcohortを作る。各cohortで元気を満たす全対象の世界予約を一括で確保する。残量がcohort全体に足りなければ、そのcohortを一件も送信せず休眠する。先着順/ID順の一部だけに予算を配らない。既に終了した前waveの使用量・正常確定した記憶整理headは保持する。

判断の対象は在席・評価済み・設定/安全条件を満たし必要元気のある全員。必要予約Rが本人capacity自体を超える場合はEnergyRequestExceedsCapacityとして準備エラーにし、回復待ちの無料ターンを永久に繰り返さない。既存の有限な記憶整理で入力を縮小できる場合だけその計画を使い、capacityやSOULを暗黙に変えない。確率的参加drawは作らない。順序が必要な記憶jobは既存の有限計画を維持し、各waveのまとめた予約結果で採否を決める。安定ID順は関連付け/実行順のためであり、予算の優先順位にはしない。

全員が本人元気不足の場合だけ、正常な無推論ターンを許す。その時の世界余力判定は、在席・評価済み・設定が有効な住人の次の安全な判断予約量の最小値を下限witnessとする。世界がこの一件分も確保できなければ休眠する。Unknown/時計異常/設定不足/評価保留を元気不足に置換しない。対象者が0、または上界を作れない場合は準備待ちであり無料回復ループを作らない。witness計算で追加LLMを呼ばない。

## 5. 世界予算・期間・時計・休眠

設定はConfirmed(Uncapped | Capped(capacity, Daily/Monthly/Manual))と未確定を区別する。自由=Manualは有限上限であり、Uncappedとは別。初期画面は日次を選択候補、容量は自動承認しない。アラートは初期ON/残量20%を今回の最小初期値とする。上限なしでも全usageを記録し、上界/Unknown/安全guardを維持する。Uncappedにも選択済みcycle（初期候補Daily）を会計期間として保持し、同期間で有限へ変更した際の利用を捨てない。cycle変更は現在期間をresetせず次期間から、Manualからの変更は明示の期間更新から適用する。

期間は開始含む/終了含まない。日次/月次は世界の確認済みIANA timezoneで暦計算し、DSTを24h固定で扱わない。新世界の候補timezoneはOSの解決可能なIANA名、取得不能ならUTCを表示して確認。timezoneは高度設定。途中変更は停止境界・次の重複しない期間から適用し、過去実績を別期間へ付け替えない。Manual更新は新period ID、command IDで一回だけ。未消費量を繰り越さず、欠落した過去期間をまとめて付与しない。

同じperiod内のcap/mode変更は消費/holdを維持して残量を再計算する。Uncapped中の当期利用も有限へ戻す時に含める。旧periodに予約した実行は旧periodへ精算し、新periodを巻き戻して補充しない。旧Unknownがある世界は期間更新後もguard。モデル変更で期間/元気/持続力を初期化しない。

既存ClockMonitorのUTC high-water、単調時計、60秒超の乖離/未観測期間確認を再利用する。逆行/単調逆行/不明時計では期間更新と送信を停止。同期間内で新補充を伴わない再起動anchorの回復だけは既存ルールどおり許容する。人間の時計確認はfinite previewをnativeで保持し、5分の単調期限/actor session/clock epochと設定・期間・保留snapshotに拘束する。現在一期間だけの選択・旧hold保持を伴い、任意の無限付与を許さない。手動更新は前period開始より後のUTC順序を要求し、同時刻の重複期間を作らない。再起動時は高水位とguardを復元し、実行意図を消す。正常停止を保存済みなら `Stopped`、観察中断からの復旧は `Paused` とする。[起動時ライフサイクル](STARTUP_LIFECYCLE.md)

状態はStopped/Running/Pausing/Paused/Stopping/Dormant/Error。Dormantは予算不足の技術的停止で、住人が眠った物語イベントではない。ターン/活動通信/自律回復を止め、現在行動/記憶/保留テーマを保持。テーマとお手入れは受け付ける。予算更新/引上げで必要cohortが確保でき、runIntent=trueかつ全guard解消の場合だけRunningへ。明示停止/一時停止はintent=false、Stepも一回限りで自動再開意図を残さない。restartは自動再開しない。お手入れは予算不足を解除しない。

## 6. 持続力と元気

後継の記憶容量設計では住人の元気と世界のLLM利用トークン予算の契約を維持する。記憶特性評価との統合案および個別評価の境界は [R5の比較設計](memory-capacity/TRAIT_EVALUATION.md) を参照。

`Pending`/`Evaluating(execution)`/`Assessed(level,capacity,reason,sourceSoul,modelSnapshot)`を保存する。初回登録画面で一回の評価送信・世界予算消費を説明し、その登録確定を当該一回の明示承認とする。活動開始承認とは分ける。初回登録時に設定/送信許可/世界予算が揃っている場合だけ、本人LLMに不変SOULのみを一回評価させる。WORLD/PLACE/他者/記憶/元気を評価入力に入れない。登録は評価を待たず可能、Pending住人は活動不可。条件が未達なら送信せずPending、条件が後から揃っても黙って再送せず明示的評価/再試行を使う。

stamina-v1は重複/未知key禁止の2key JSON `{staminaLevel:1..5の整数,reason:非空文字列}`。reasonは500文字/2048bytes以下。社交性/外向性と混同せず身体的/精神的な活動持続力を評価。判断材料なしは3という指示を固定する。空/空白SOULで3以外は不正、非空SOULの材料十分性は意味評価の限界としてAlphaで確認する。通信/契約不正を3成功へ置換しない。

正常確定時の容量はlevel順60000/80000/100000/120000/140000、初期raw元気=容量、hold=0。一度の成功だけをCASで固定。モデル変更/再起動/full復元で再評価/補充しない。失敗は費用・Unknownを保持しPendingへ。明示的再試行は新execution ID/新予約、Unknownがある場合は前節の復旧承認も必要。評価理由・level・capacityはDEV限定、通常版には評価保留と操作だけを出す。

回復後に過去usageの数量訂正でcreditが返る場合も、raw元気の最大値は固定capacityとする。利用量のtarget/deltaは全量を履歴へ保存し、容量を超えて適用しなかったcreditを別項目へ記録する。過去の回復receiptやusageを上書きせず、世界の利用量を元気の上限制限で切り捨てない。

## 7. 行動契約と本人疲労

decision-v4は既存4keyに必須 `activityKind` を加える。currentActivityとactivityKindは共にnullなら旧本文/旧種別をKeep、共に非nullならSet。種別はNORMAL/REST/MAINTENANCEのみ。片方だけnull、未知/欠落/余計key、同じ本文なのに種別だけ変更は不正。同じ本文/同じ種別はKeep相当。未設定をKeepした場合は本文なし・回復上のNORMAL。本文の64文字/256bytes・外面/単一行制約を維持する。自由な行動生成を使い、候補リスト/強制休息/タイマーを追加しない。

utterance-v3には本人の有効なstaged行動と判断精算後の定性的疲労を渡す。他者は開始時の確定公開行動のみ。発話で別の行動へ勝手に確定しない。summaryは通常の本人経験/記憶を使い、数値元気を入れない。接続確認の旧固定probe契約は別用途として保持し、新decisionの代替成功にしない。

疲労はavailable=max(0,raw-held)とcapacityの整数比較で75/50/25%を区切り、元気いっぱい/普段どおり/少し疲れている/かなり疲れているの一語を判断/本人発話へ渡す。capacity/割合/回復率/世界予算/他者元気は送らない。疲労を休息命令や効率最適化の指示にしない。構造検証では行動と種別の意味的一致までは証明しない。

## 8. 抽選・正常確定・回復

通常観察では [R44 の再試行](OBSERVATION_GENERATION_RETRY_DESIGN.md) を適用する。

従来の限定補正を使う Fresh 評価等では、R39 の補正をターン失敗確定より前の判断フェーズに置く。初回の判断全件がHTTP成功・確定usage・精算済みで、有効、`ActivityKindOnlyChange`、またはR40の出力上限到達のいずれかの場合に限り、該当住人に対応する固定指示を添えて再生成する。ターンID、凍結済みの入力、設定、正常な他者判断を継続し、各補正は新実行ID・一度限りの送信。最初の補正前に全対象を一つのトランザクションで紐付け、同一ターンへの二度目の登録を拒否する。中断後の再開時は既存のターン終了処理を使う。補正による追加利用を事後計上し、判断自体による元気消費は発生しない。補正結果を含む有効な判断が揃ってから既存の抽選・確定へ進む。

記憶整理→全対象の独立判断→全判断精算→発言権→当選者のみ発話→精算→正常commit。抽選はwants=true、desire>0、発話元気/設定を満たす候補から最大一人。weightは判断精算後の元気比×desire。容量が違うためraw token残量をそのまま比率と混同しない。`desire * max(0,raw-held) / capacity`を浮動小数点/整数パーセント化せず、有理数を共通の厳密整数スケールへ写してchecked u128で抽選する（暫定容量5種のLCM=8,400,000。容量定数からchecked計算し、調整後に固定値を流用しない）。正の小候補を丸め0にしない。乱数portのunbiased bounded drawを一回の抽選に使い、応答完了順を使わない。

一人でも必要な判断/発話が通信/契約不正で失敗したターンはFailed、停止・取消はInterruptedとする。全員へ自律回復なし、staged公開行動/通常経験の確定なし。既に発生した使用量と成功した記憶整理は保持する。失敗を正常沈黙にしない。R44 の発話再試行は、当選済みの同じ話者で最大3回行う。再抽選は行わない。全員希望なし/適正な元気省略だけの場合は正常沈黙。正常沈黙の保存/本人経験/判断・発話・記憶入力とIMP-047表示集約を維持する。

正常commitの一transactionで公開発話/沈黙/行動変更、本人経験、現在行動とkind、turnの最終化、元気回復receiptを保存する。turn IDで一度だけ、CAS/rollbackで部分的な公開・二重回復を防ぐ。末尾回復は抽選へ戻さない。

回復は本人capacity×basisPoints/10000をi128で計算・切捨て、raw元気はcapacityで上限。NORMAL非発話250/500/1000bp、REST非発話750/1500/3000bp、MAINTENANCE本人非発話500/1000/2000bp（のんびり/ほどほど/にぎやか）。いずれか一つ。不在者は対象外、元気省略者は最後の確定kind、未設定はNORMAL。発話者の本人回復は0。

同じ場の他のMAINTENANCE住人が一人以上いれば、本人capacity×250/500/1000bpの他者効果を一回だけ加算する。自分自身を他者に数えず、提供者が複数でも増やさない。発話者も恩恵を受ける。発話中も確定kindがMAINTENANCEなら周囲効果の提供者になれる。技術エラー時はこれも行わない。

ユーザーのお手入れは世界の登録済み評価済み全住人（不在含む）へcapacity×2500bpを加算する。Pendingはreceiptに対象外として記録し、将来の回復量を貯めない（評価成功時に満タンとなる）。同じcommand IDは同じreceiptを返し二重適用しない。処理中は管理queueへ受理し、正常/失敗ターンの終了・取消後の安全境界で別transactionとして一回適用。停止/休眠中は即時境界で適用可能。世界予算/会話/経験/MEMORYは一切増減しない。

## 9. データ世代と永続化

新仕様は`app_data_dir()/generation-2/mederium.db`を正本にし、旧root `mederium.db`を開いたり移行したりしない。normal/DEV/worktreeの既存identifier分離に加え、世代ごとのlock/OS key-store namespaceを分ける。旧DB/ファイル/資格情報を削除・上書き・自動コピーしない。旧DB存在は存在確認だけで「新仕様は新しいデータから開始します。以前のデータは元の保存先に残っています」と案内する。既存本文/キーを読む必要はない。

G2は新schema世代2・初版logical version1とschema正本照合を持つ。初期作成transaction、lock、再起動整合/未完turn Interrupted、未送信証明以外のhold保持を保証する。不正/未来schemaは拒否し、旧データへのfallbackや無断再初期化をしない。新旧方式の利用者向け選択/互換レイヤーは作らない。C1/C2の隔離実装→C3で安全な実行切替→C4で旧コード/DTO/旧schema/不要試験を撤去するまでの中間工程だけを認める。

新規表群: world_token_settings/periods、resource_executionsとimmutable request snapshot、usage_facts、resource_holdsとaccount別settlement_receipts、resident_stamina/energy、turn_recovery_receipts、care_receipts、budget_alert_receipts。既存のworld/place/agent定義・membership・public event・経験・MemoryHead/job/coverage・route consent・capability revision等の意味と安全制約を再利用する。world/energy同時予約・正常commit/回復のため同一SQLite connection pool内に置く。

将来fullはこの世代の決定済みstamina/energy/kind/元記憶/usage/Unknown/guardを新規復元データへ保持し、Paused開始。definitionsは定義と管理設定だけ、新住人はPending。旧世代archiveの互換実装は今回しない。全秘密をexportしない。

## 10. 通常UI・利用量・通知

> 以下の世界設定の `token cap/cycle`、残量・通知と旧利用量画面は C0 当時の仕様。PR #348 統合後は「利用量を振り返る」で受付 UTC の利用記録を確認する。操作ごとの承認・有限上限、接続先の通知・利用制限はそれぞれの現行要件を参照する。[現行画面仕様](../ui/UI_SPECIFICATION.md#利用量を振り返るissue-340-先行範囲)

既存管理/観察/設定ダイアログを再利用し、世界設定に間隔・活気3段階・token cap/cycle・残量alertを置く。旧住人予算/料金/金額/回数方式と対応するエラー・必須入力を撤去。接続/モデルの能力・出力/文脈・送信先確認とIMP-042/046の具体的修正案内を残す。住人設定は名前/アイコン/固定SOUL閲覧/LLM設定、Pending時の評価/再試行を扱う。

観察は名前/画像/元気ゲージ/公開行動/履歴/簡単なお手入れボタン/休眠案内/控えめな世界残量。元気の通常DTOはゲージ表示に必要な段階/比率と定性的labelのみ、最大容量/絶対量/内部kindなし。DOMのaria-valuenow/max、title、data属性、hidden textにも元気の数値を出さず、色に加え形・日本語labelを使う。worldのtoken残量/割合は表示可。お手入れに確認ダイアログ/LLM感謝を足さない。

案内: 人数・間隔・モデルに合わせ世界予算を調整すること、必要な次の予約を確保できない時点で休眠すること、tokenと料金は異なること、料金は接続先で確認すること。上限なしは利用量を制限しない明示選択。

alertはアプリ内通知のみ。有限cap、enabled、残量比<=閾値で一度、通知で停止しない。key=(world,period,alertRevision)、receiptを永続化してrestart/同snapshotで重複しない。cap/閾値/enabledの実際の明示変更でrevisionを一度進め再arm、同じ値の再保存は再armしない。Uncappedは発火なし。新periodは新key、過去通知を削除しない。

nativeとUIのtoken容量・利用量の受渡しは検証済み十進文字列を用い、JavaScript Numberで大整数を丸めない。利用量は既存管理導線の一画面で世界・半開期間・接続/モデル別のinput/output/生成request数とReported/推定/Unknown件数。接続確認は別scopeとして見分ける。要求時の接続/モデルID・表示名snapshotを使い、後の名称変更で履歴を再ラベルしない。生成request数はdispatch claim済みかつ未送信証明のない要求を一度数え、送信可能性Unknownの件数を別記する。予約だけ/未送信証明ありは生成回数0、計数metadata HTTPは別種とする。現在予算periodのcap/残量/率は別枠、任意検索期間へcapを按分しない。住人別/用途別集計・金額・グラフ・新分析dashboardなし。

CSVはnativeで同じ通常allowlistから生成し、UTF-8 BOM/CRLF/全field引用・二重引用符escape。外部由来textの先頭空白/制御文字を考慮し、=,+,-,@始まり等のformula候補へapostropheを付ける。整数counterは検証済み非負十進数、Unknownは空値+明示statusであり0にしない。秘密/URL認証/個別MEMORY/prompt/reason/kind/agent別用途別内訳を含めない。任意pathをIPCで受けず、ユーザーの保存操作/既存platform adapterへ集約する。

## 11. DEV診断・性能計測

既存memory-dev Inspectorのread-only API/独立保存先を保持する。実行診断用は別のcompile-time `diagnostic-dev` build（独立identifier `dev.mederium.simulation`/世代2保存先）とし、既存UI/Driverを使う。新しい分析画面や通常版のruntime unlockは作らない。通常buildにprivate診断型/writer/入口を含めない。DEVの実通信にも通常のG1〜G6と別途実API許可が必要であり、今回の試験はFake/ローカルfixtureだけ。

DEV JSONL schemaVersion1: run/sequence/turn/agent/execution/world IDs、stamina確定値と検証済みreason、energy開始/終了/raw/hold/消費/回復内訳、kind/疲労label/skip、意思/欲求/抽選重み・既存draw/結果、agent-purpose usage、世界reserve/settle/根拠/Unknown/休眠・再開safe code。元prompt/response/MEMORY全文/資格情報/URLは入力型に持たせない。認証echo検査を通過した限定reasonだけを記録し、provider raw errorを転記しない。

queue256件、record最大16KiB、file8MiB×固定4slotの32MiB上限、nonblocking try_send、sequence/drop counter/開始・終了記録で欠損を明示する。writer失敗/closed stderr/容量/起動失敗は静的警告と欠損へ、製品commit/送信可否を壊さない。ログをcommitの正本にしない。既存profile writerの安全なOS lock/rotation/worker機構を共通化する場合もprivate型のfeature境界とnormal metadata型を別に保つ。

IMP-041は通常版Releaseを含むmetadata-only計測を維持。participationLotteryは廃止経路となり、energyRecovery/worldTokenAdmission/staminaEvaluation等の固定operationを追加できるが内部値は入れない。元のturn/LLM/会計/SQLite span境界も保持し、診断有無でLLM/RNG消費を増やさない。C5でAと同条件のFakeを再測定し、人数増によるcall増と会計/回復/log負荷を分ける。未測定の改善や実LLM品質を主張しない。

## 12. 未決と境界

上記は依頼の採用方針を変えない実装細則として確定する。重大な製品仕様の未決はない。実装時に上界証明不能/既存安全規則との矛盾が新たに判明したらOPEN_ISSUESへ記録し、guardを解放して進めない。意味的な持続力/行動分類、疲労反復、体験品質、暫定容量調整は別途有限許可の実モデルAlpha評価事項。沈黙入力除外/GM/一括判断/強制発話・休息/default共通LLM/Web/同期/旧移行は今回の実装対象外。

持続力評価では通信・契約結果とusageを独立に扱う。有効な完全応答の評価はusageがUnknownでも一度だけ確定し、世界の未解決hold/guardを保持する。元気を初期付与したことは通常活動の許可を意味しない。検証済み候補を事実と同時に保存してから確定するため、確定時の保存失敗・再起動は再送を必要としない。

2026-12-03追記: [ADR0021](../adr/0021-postpaid-world-token-cap.md) が上界・予約・上界違反専用処理を後継仕様で置換する。この文書の該当部分は従来の G2 実装契約の記録である。切替は IMP-048 で追跡する。

## お手入れの適用時点（IMP-064、R30、AC86）

次ターン待機中は操作を受けた時点で適用し、確定したゲージを再取得する。処理中に受理した操作は対象を固定し、正常終了・失敗・中断直後の安全境界で一度だけ適用する。停止・一時停止・世界休眠中も即時に適用する。次回の開始予定と実行意図を保持する。

### 発話判断の出力上限到達（R40）

HTTP 200の本文を完全に受信し、未完了を示す構造と、実送信上限に一致するAPI報告総出力、整合する入力・総計が揃う場合に判定する。推論トークンは総出力の内数として扱う。Responsesの明示理由は `status=incomplete` と `incomplete_details.reason=max_output_tokens` の組み合わせ。終了理由なしの補助判定は既存の公式Responses計数契約で総出力を確認済みの設定に限る。互換Responsesの形式や出力カウンターの一致だけでは補助判定を許可しない。Chat Completionsでは既存の `max_tokens` を使用し、単一のassistant応答で `finish_reason=length`、入力・出力・総計の報告、推論の報告値が0の場合に限る。拒否、ツール要求、別の理由、異常な計数・推定は対象外。

Fresh 評価等では上限に達した初回判断を含め、全件の利用量と必要な口座別精算が完了してから、一度の補正登録で扱う。通常観察では R44 の再試行枠を使う。開始時の凍結入力を使い、固定の修正指示のみを追加するため、コンテキスト不足なら送信しない。予算は補正ごとに確認し、消費は既存の事後計上規則を適用する。追加コストと回復成功は保証されない。R40 の固定修正指示は発話判断にだけ適用する。ターン230の記録には構造化された終了理由が残っておらず、分類を更新しない。
