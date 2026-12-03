# 予算会計仕様

> 2026-12-01 C0後継契約: [元気・世界トークン予算](../design/ENERGY_WORLD_TOKENS.md)。ADR0020/R29〜32/AC77〜94。旧金銭/5口座/住人固定Requests予算を世界token capと本人energyへ置換する。予約・通信/結果/usage/口座別精算・Unknown hold・新ID復旧の安全性は維持する。 C0時点の製品は未切替であり、旧仕様の対象部分は履歴として区別する。

状態: 2026-11-28 外部レビュー修正版。確定ルールは活動量の入力+出力トークン/回数と独立した任意の金銭保護（ADR0015）、日次/月次/手動補充、自然回復なし、判断/生成/要約は本人負担。以下の実装細則は設計採用案。関連R05、AC05/AC16〜AC21、H-03/H-05/H-06/H-07/M-03/M-06。

## 元気と補充の正本

確定式の「許容予算」は**基本活動予算容量 B**と定義する。`E=clamp(100*available/B,0,100)`、B=0ならE=0。期間内の付与総量G、実績C、保留予約H、過去期間の未解決保留Dを分離し、`available=G-C-H-D`。超過債務は下記の期間規則でavailableへ反映する。整数/固定小数点で計算、負残高を隠さずEだけ0へ丸める。

手動補充はGへ正量を加え、BとCを変えない。B=100、G=100、C=100→available=0/E=0。100補充→G=200/C=100/available=100/B=100/E=100。更に消費100/補充100でもE=100へ戻る。H=20が残れば100補充後available=80/E=80。過剰補充でavailable>BでもEは100、B=0では補充だけで活動を有効化しない。

| 操作 | 変更 | 変更しないもの |
|---|---|---|
| 本人活動予算補充 | 現期間Gへ増分、commandIdで一回 | B/過去実績/全体上限 |
| 基本容量変更 | 安全境界でBのrevisionを更新 | G/実績/hold（減額時Eと残高をpreview） |
| 日次/月次更新 | 新期間G=B、繰越なし | 旧実績/未解決hold |
| app/world上限増額 | 対象口座の限度設定。現在期間変更は明示差分承認 | 本人B/実績/他口座 |

比較: 旧提案のGと分母同額追加は同じ100補充でもEが50/33…となり補充UXに不利。期間実績を0に戻す案は会計破壊のため不採用。固定B案は予測可能で履歴を保持できるが、GとBの用語分離とE=100超の余剰残量表示が必要。採用理由は[ADR0010](../adr/0010-budget-settlement-and-recovery.md)。従来の分母加算は未確定提案だったため、確定式の変更ではなく用語/補充細則の具体化。合意変更が必要と判明したらQ31で承認待ちとし、実装へ進めない。

## 予約と課金特性

全製品推論は同一gateway。Protectedではagent活動に加え、appとworldの日次/月次金銭口座を一括予約する。明示承認済みUncappedではagent活動口座だけを予約する。Unconfiguredは送信不可。無課金確認済み接続は金銭予約0を根拠付きで記録し、価格不明の有料接続と区別する。必要能力と手動設定は[LLM_INTEGRATION](../design/LLM_INTEGRATION.md)。見積りは最大課金出力、入力上界、課金条件を含め切上げ、cache割引を先取りしない。Protectedでは回数方式でも金銭制約を省略しない。Uncappedでも過去の未解決金銭会計とguardは保持する。

予約不足は全口座rollback、送信0。durableな送信意図を保存してから送信し、送信前取消だけ全解放できる。送信済み/送信有無不明は予約を無条件解放しない。再送は行わず、新しい承認実行の条件は後述。アプリ側の見積り上限はproviderの実請求停止保証ではなく、専用キー/外部上限を併用する。

## 部分精算（H-05）

Executionのtransport_status、result_status、usage_statusと、各reservations.stateを独立させる。**精算の正本は口座ごとの状態**で、実行全体のSettled/Unknownを書込み判定に使わない。[STATE_TRANSITIONS](STATE_TRANSITIONS.md)が状態表、[DATA_MODEL](../design/DATA_MODEL.md)が保存境界。

| 得られた根拠 | 精算可能な口座 | 未解決の口座 |
|---|---|---|
| durable送信意図のみ（crash） | なし | 回数も含めUnknown、送信証明待ち |
| HTTP送信/応答の確証、usage欠落 | agent回数=1 | token、app/world金銭はUnknown（無課金確認なら金銭0確定） |
| 入出力usage、価格計算不能 | token/回数 | app/world金銭Unknown |
| 安全なtoken上界のみ | 許可済みtoken方式は上界を推定消費として精算 | 有料金銭は必要なusage/料金根拠が揃うまでUnknown |
| 後日usage/価格が判明 | 該当Unknownを独立に精算 | 他の未解決口座は保持 |

各口座の累積実績targetと前回accounted_totalの差分だけを追加し、Hから当該予約の残holdだけを解放する。同じevidence ID/revisionは冪等、古いrevisionは無視/Conflict、新根拠の訂正は追記。既精算口座を再度加算・再解放しない。未知から一部だけ確定するtransactionも口座projection/entry/予約状態を一緒にcommit。結果本文が失われてもusageだけ精算でき、結果失敗でも課金を消さない。

## 期間・訂正・復旧の不変条件

日/月境界は設定IANA timezoneの現地0時/月初、UTC境界を保存し期間一意キーで一回生成。時計巻戻りで旧期間へ戻さず、大幅前進/timezone変更は停止確認、次境界から適用。単位変更は停止中の新account、旧口座を削除/移動しない。

補充timezoneの設定主体はAPPLICATION一つとし、人格ごとの独立設定を増やさない。変更前の当期は旧境界まで保ち、同じ暦日/月を再付与しない下限を使って次期を選ぶ。UTCの11月末でNYへ切り替える例では12月1日00:00Zから1月1日05:00Zまでを12月枠一回とし、5時間後に再付与しない。移行期が新zoneの通常開始より先に始まっても、その終了までは一つの期間として扱う。予定の上書き・手動口座のzone変更でG/C/Hを変えず、旧IANA snapshotを保持する。

1. 各予約は一つのexecution/account/origin periodに属し、同一keyは一件。予約時に全scopeを原子的に検証する。
2. 旧UnknownのHは旧期間へ残し、新期間のDで同額を控除（現期間Hとの二重控除なし）。回数精算済みならその口座にはDなし。旧H=3/新G=10→available7。旧実績2判明→旧C=2/H=0、新D=0/available10。
3. 旧期間実績が予約3を超え5なら差2を現在以降へ**一回だけ**超過債務として控除する。元期間の実績5は集計用、現在への債務振替2は残量計算用で請求総額に二重計上しない。既存のperiod控除先とentry種別で追跡、未吸収債務は補充でも消さず将来期間へcarryする。訂正差額も同じkeyで増減し、不正なマイナス実績を拒否する。
4. 精算済みC、UnknownのH、現在/横断債務のprojectionを追記台帳から再構成できる。部分精算後crashでも既精算行を保持し、未解決口座だけUnknown。二重消費/解放/精算、過去ZIPによる巻戻しは禁止。
5. 実績超過/負残高は新規推論停止、Eは0。全体口座の残量が不足すれば本人補充だけでは解除しない。

## 候補評価と当選者予約（M-06）

単一actorは製品の接続テスト/照会精算/補充も同じ会計入口へ直列化する。全判断精算後に候補全員の予算period/revision/価格/見積りrevisionを固定し、当選者だけ同じ条件で原子予約。HTTP待ち中のDB transaction保持はしない。

期間境界、別ConnectionTestの消費、根拠付き訂正、価格更新など正当なrevision変化はStaleBudgetSnapshotとしてそのturnを中断/保留、再抽選なし。管理変更は原則次境界であり、変更がないのに同じsnapshotで予約不足ならInvariantViolationで世界Error。disk/commit失敗もStorageFatalでError。通常の事前残量不足は候補除外、予算0をシステム障害と混同しない。

## 全体予算の通常導線（M-03）

MVPでは通常UIに一つの「全体予算」日/月入力を表示し、app口座を正本とする。world口座は初期作成時に同額の明示上限を設定し、通常操作ではapp/world同額更新を一括commitする（合計枠の二倍ではなく両制約）。高度設定でworldを独立させた後はリンク解除し、通常画面へ両値と実効制約の小さい方を表示。独立値を勝手に上書き/無制限化しない。本人活動予算は別。

## 不明のまま新規実行する復旧（H-07）

同じexecution IDの自動再送は禁止。管理者が失われた段階を明示選択し、旧hold/追加最大費用/新ID/対象範囲を確認した場合のみ、新しい予約とexecutionを作れる。旧Unknownは維持し、新規予約も全scopeへ適用する。holdで残量不足なら先に根拠付き精算/本人補充/全体上限変更が必要で、確認だけでholdを解除しない。圧縮結果の採用制御は[MEMORY_MANAGEMENT](MEMORY_MANAGEMENT.md)。

## 第2回レビュー: 債務の吸収・繰越・訂正（M-08）

請求実績はoriginで一回だけ集計。期間後に初めて確定する旧Unknownは債務target=max(0,origin実績-元予約額)、debt ID=(execution,account)。期間内に賄った超過がある場合は下記coverageを除き、target=max(0,origin実績-元予約額-origin_overage_coverage)とする。追記台帳のDebtIssued/Assigned/Absorbed/Reversed/Refundedで、target=net_absorbed+unabsorbedを維持する。各期のavailable=G-C-H-D-debt_absorption+debt_refund。債務控除を請求総額へ合算しない。

期間開始/根拠確定/補充時に古いdebt順で未吸収分を現在の非負残量の範囲だけ割当/吸収し、一transactionで一意keyを記録する。H/未確定Dを原資にせず、吸収済みを再控除しない。残りだけ次期carry、未吸収ありの有料新規送信は禁止。

ケースA: 旧予約3/実績5でtarget2、新G10から2吸収しavailable8、次G10では再控除0/available10。ケースB: target25/各G10→吸収10/10/5/0、未吸収15/5/0/0、available0/0/5/10。ケースC: 実績5→4ならtarget2→1、差1は先に未吸収を減らし、足りない部分だけ最新吸収allocationから逆順に減額して現在期間へrefundする。過去periodを開き直さず、同証拠revisionの二重refundなし。増額訂正は差額を未吸収へ追加。

過去だけ訂正する案は過大控除が残り、全額現在還元は未吸収までcreditするため不採用。未吸収優先減額+吸収済み分のみ現在還元を採用。refundは実吸収額以下、請求総額はorigin訂正のみでrefundをマイナス請求にしない。既存usage_entriesへdebt/period/evidence keyを追加し汎用会計を作らない。

### Phase 3: 期間内の実績とorigin coverage

2026-11-28の利用者確認で[Q06補足](../product/OPEN_ISSUES.md)を採用。originが現期間なら実績全額をCに計上し、同じ超過をdebt_absorptionへ重ねない。元予約を超えた部分のうちその期間の原資で賄えた額をorigin_overage_coverageとして追記し、次期にも再控除しない。不足分は負残量として表示・停止し、未払いだけを次期へ移す。補充で期間内に賄えた場合もcoverageを追記し、Cを消したり同額を再控除したりしない。保留H/Dを原資としない。

G10/予約3/期間内実績5ならC5・残5で、次G10から追加2を控除しない。G3/同実績なら残-2、次G10で不足2を吸収して残8。旧Unknown3が次期G10で実績5と判明する従来例はcoverage0のため債務2・残8のまま。期間内に5を賄い、期間後6へ増額訂正した場合は追加1だけを横断調整する。

coverageと将来期のabsorptionを台帳で区別する。coverageの減額はorigin Cの差分訂正に対応し、未消費残の繰越を作らず現在refundを追加しない。将来期に実際に吸収した債務の減額は既存の未吸収優先・逆順allocation/current refundを維持する。訂正に合わせcoverageは確定した超過額以下へ調整し、同じ根拠revisionで二度返金しない。実装・並行/跨期間回帰の完了までは実LLMゲートを開かない。

## 第2回レビュー: 0 USDと無課金（M-09）

app/world金銭cap0・残量0・予約0かつVerifiedNoChargeなら、本人回数/token予算とEが正で活動条件成立時に実行可能。0は無制限でなく有料予約>0を拒否する上限。local/無認証/価格欠落だけでは無料にしない。本人予算0、guard有効なら実行不可。

全体金銭口座が負残高/未吸収債務ありの場合は、MVPでは無料も停止する案を採用。無料だけ許可は自由度に利点があるが、既存の負残高安全停止・照合との一貫性を優先し、補充/照合を案内する。これは0残量の正当利用とは別。全送信のguardはSTATE_TRANSITIONSの状態横断規則に従う。

## 接続能力確認と作成用default（R17/R18、設計候補）

方式の利用可否は[LLM_INTEGRATION](../design/LLM_INTEGRATION.md)の表で判定する。観測できること・事前予約できること・事後確定できること・金銭上限を守れることを別にする。金額は固定小数点、tokenのcache/reasoning内数を二重加算しない。

ConnectionTestは専用の有限回数/token活動口座と既存app日/月・world日/月制約で予約する。agent口座/元気は消費しない。送信先/model/回数/出力限度/最大費用/専用口座をpreviewし明示承認→全scope guard→reserve→durable intent→単発claim→invoke→結果とusage別保存→口座別精算。1回の既定testで判断JSON契約を検証する案。発話/要約まで試すなら追加回数/費用を別承認し、1回で全用途合格としない。

有料で安全な最大費用を構成できなければtest自体を拒否し、metadata/手動価格/課金項目/上界補完を案内。無料metadataの読取もendpoint/認証/経路制約を守り、推論成功と表示しない。送信後timeoutでは証明できる口座だけ精算し残りUnknown。test結果不採用でも課金消去なし。同execution ID自動再送なし、旧holdを保持した承認新ID/追加予約だけを復旧として区別する。

default活動予算は容量・補充設定の作成templateで、残高・会計の継承ではない。保存変更で既存B/付与/実績/hold/Unknown/元気を変えない。元気式 `E = clamp(100 × available / B, 0, 100)` とavailableの既存算式を維持。無課金確認済みの全体金銭0は許可できるが、金額を活動消費の指標にすることは対象外とする推奨案（Q43）。

## 再起動時の不要な時計確認の除去（2026-11-30）

再起動で単調時計の基準が失われても、nativeが全有効口座について現在時刻が保存済みの同一期間内（手動補充は期間なし）と証明でき、時刻がhigh-water以降である場合は、付与・期間・残量を変えず基準を自動設定する。起動中に検出した逆戻り/前進/単調時計異常、期間飛越しは自動解除しない。

旧版のUnobserved保留も、保存済み提案が空（補充なし）で、上記の同一期間条件を満たす場合だけ自動整理する。補充を提案済みの旧保留を時計の差戻しで自動解除しない。budget-calendar guardの当該revisionだけを同一transactionで除去し、別guard/Unknown/債務/実績/予約/上限/期間/付与を保持する。書込失敗はguardとclock sessionを含めrollback。自動基準化で会話を開始・再開しない。

予算の追加付与を伴う未観測の期間移動、実際の時計異常の確認は従来の明示承認を維持する。OS時刻や外部時刻を無条件に信用して追加予算を作らない。


## 活動と金銭方針の独立（R22/ADR0015）

新規ActivityはRequests/Tokensだけ。旧Money Activityは読取り互換を残し、新方式と容量を明示するまで停止する。旧履歴/Unknown/負債は残す。金銭不足だけで元気を0へ投影しない。

方針はworldごと、上限なし同意はworld/profile/connection/contract revisionごと。未選択は上限なしではない。既存4金銭制約はProtectedへ移行。上限なしRequestsの正常応答はusageなしでも1精算し、feeはUnknown/null。Tokensの精算不能は旧保留規則を継続する。

上限を有効に戻す際は現行app/world日次/月次の各期間に属する上限なしの利用を調べる。既知額を原executionへ金銭制約として取り込み、同一execution/accountのcatchupを一度だけ行う。元のsettle/origin/debt処理に従うため遅延訂正も反映する。当期に不明額、推定額、送信後まだ料金事実のない実行があれば拒否する。提供元明細を確認して明示記録するか、各対象期間が終わってから再設定する。移行/切替でUnknownを0としない。

料金履歴の正本は予約口座4件の合計ではなくexecutionごとのfee事実。APIReported/Calculated/Estimated/VerifiedNoCharge/Unknownを区別し、元の契約revision/証跡を保持。確認済み合計・不明件数・推定件数は別々に表示する。過去の料金を現行単価で再評価しない。

2026-12-03追記: [ADR0021](../adr/0021-postpaid-world-token-cap.md) が上界・予約・上界違反専用処理を後継仕様で置換する。この文書の該当部分は従来の G2 実装契約の記録である。切替は IMP-048 で追跡する。
