# Phase C2 持続力・元気・回復

base main06488ee、専用codex/energy-system。[実装PR39](https://github.com/mikoto2000/Mederium/pull/39)を通常merge5063764。A/B/C0/C1は通常merge/main回帰/cleanup済み。R30/AC83〜87/ADR0020/IMP-043。C2は隔離domain/native実装であり、製品turn/G2の切替はC3、UIはC4。実LLM/有料APIなし。

## 短いTDD

- resources::energy未定義Red→5件Green。5段階の固定容量、R>capacityの準備エラーと単なる残量不足を区別、Unknown hold保持、超過の負raw、数量訂正のtarget/delta、回復でholdを解放しないこと、i64最小値付近、75/50/25%の厳密境界と定性的labelを確認した。
- 元気の正creditはcapacityで上限を設け、過去の回復後に届いた数量訂正では全target/deltaと適用しなかったcreditを区別する。世界会計とは独立し、世界usageをclipしない。
- domain all-targets Clippy、製品境界、差分空白検査成功。新依存なし。既存の旧元気/engine/実行入口/UIは未変更。

activity/recovery未定義Red→純domain6件Green。行動本文とkindのnullable pair/Keep/同本文kindだけ変更拒否、単一行・64文字/256bytesを検証。活気3種の排他的本人回復、他者MAINTENANCE一回、発話者の恩恵・提供、不在/失敗/中断の0回復、5容量の上限・hold維持を確認した。旧engineの検証・実行経路は変更せず、新domainはC3の凍結scene/正常commitへ結合する。

stamina-v1未定義Red→厳密な2key parserとSOULだけを受けるpromptを追加。未知/欠落/重複key、整数以外、level範囲、reasonの非空/500文字/2048bytes、空SOULの3以外を拒否し5件Green。JSON unicode escapeで隠された資格情報のechoも、decoded reasonで拒否して永続化可能なassessmentへ渡さない。private assessment/promptはDebug/Serializeを持たない。身体的・精神的持続力を評価し、社交性/外向性と区別、容量/回復率/世界情報を入力へ渡さない。LLMの意味的評価品質は未検証。通常のstartup/設定保存/turn/gatewayへは未接続。

decision-v4未定義Red→必須5key/両nullable必須/同本文kind-only変更拒否を4件Green。余計/重複key・小数・reason/欲求範囲を拒否。reason/公開行動のdecoded秘密echoを拒否し、validated updateは確定前の元行動を変更しない。decision/utterance templateはFatigue labelだけを受け、本人発話には有効staged行動本文だけを渡す。capacity/回復率/世界予算/他者元気は引数に持たない。旧decision-v3/固定connection probe/gatewayは未切替。

## 現在位置

純domain元気6件・行動回復6件、Native stamina契約5件・decision契約4件、持続力/元気/care保存12件と会計実行42件・world保存27件が局所Green。C2の隔離保存portを実装済み。最新headの全標準CI48項目とPR39通常merge/main回帰は完了。記録追補と専用worktree/branch cleanupを進める。C3の正常commit/回復・care境界と製品入口への結合、C4のUI、実モデル品質は未検証。IMP-043は採用/実装中を維持する。

保存済みcapacityの復元は現在の既定値から再計算せず、75000の保存値とi64最大値付近も検証した。Native持続力保存6件Green。予算設定前Pending登録、固定SOUL digest/owner、世界予約とEvaluatingの同時commit、検証済み候補と通信/結果/usageの保存、一回の初期満タン確定を検証。保存失敗は候補を残してrollback、再起動後は再送なしで確定し、再登録/再確定で補充しない。利用量Unknownは有効評価を破棄せず世界holdを保持する。汎用Stamina予約のsend intent迂回を実際の失敗から遮断した。

局所回帰はdomain12、Native80（resource実行38/world27/stamina保存6/parser5/decision4）成功。Native lib+stamina保存Clippy成功。通常実行/HTTP/IPC/UIには未接続。世界+元気同時予約/独立精算、有限復旧の元気snapshot、careの保存は引き続き未完了。新依存なし。秘密/元応答/SOUL本文を新保存表へ渡さず、検証済みreasonだけを限定保存する。

世界+元気の同一transaction予約、評価必須、未送信取消で両H解放、口座別の数量revision/target/delta/credit廃棄保存を追加。世界精算後も元気精算前のHは保持し、失敗した元気receiptはraw/H更新もrollback。復旧は両口座を個別に試行する。有限復旧quote/dispatch snapshotは各元気容量/raw/H/revisionとhold全履歴を含み、元気変更後の承認を実際のRedから拒否した。既存C1 fixtureは正式なPending→Fake評価0cost→確定ポートで準備し、必要な試験では両口座を明示精算した。resource実行40件、stamina保存8件とNative Clippyが局所Green。care/活気保存と追加境界検証は未完了。


## care・活気と復旧

care未定義Red→受理時に評価済み/対象外を固定し、queue/command receiptを同時保存。後の評価成功へ遡って付与せず、適用時の現在rawへ固定capacityの25%を加える。対象の在席・不在に依存せず、回復率をrenderer引数に持たない。safe-boundary portは回復/個別receipt/完了を一transactionにし、完了保存失敗で全rollback、同IDは同receiptで再補充しない。活気3値の既定はModerateで、変更だけでは元気を付与しない。C3の排他actorから正常/失敗/中断/停止境界へ結合する。

Unknown評価再試行未定義Red→有限の新ID/新予約承認をPending住人へ結び付け、一回評価の同時実行を防ぐ。元のUnknown holdは残し、追加予約や同ID再送を行わない。元気不足の復旧quoteが成功してしまう実際のRedも確認し、quote時と承認時の両方で元気残量を確認する。

会計42件では同一住人へのcohort予約不足で全ID/世界H/元気Hをrollback、Unknown後のcareでもH/guard維持、全量超過による負raw、お手入れ後の数量訂正でcapを超えたcreditの限定廃棄と世界会計の独立、元のusage履歴/超過guard保持を確認した。保存12件は失敗/reopen/候補/固定容量/二重防止を含む。Native Clippy、製品境界、docs/backlog12件、差分空白検査成功。

## セキュリティ自己レビュー

新しいIPC/HTTP/任意実行入口は追加していない。SOULはdigest/空判定だけ、持続力は閉じた契約とdecoded資格情報echo検査を通過した限定候補だけを保存する。元応答・prompt・秘密は新しい台帳に渡さない。resource claimと実transport/資格/route権限を区別し、C3前の製品混在は禁止。新依存なし、既存sha2/sqlx/serdeの範囲。自己レビューは第三者レビュー・実モデル意味品質の合格ではない。

自己レビューで有限Stamina再試行の住人revision必須検査の不足を発見し、stamina-revisionの実際のRedから追加した。初回と同じnative agent revisionを要求し、欠落ではPendingのまま結合を拒否、未送信取消でも元Unknown holdを保持する。head948406aの標準CIはRust597/UI80と観察/予算/モデルUIまで成功後、自ら中断したもので全CI成功ではない。修正後の最新HEADで標準48項目を最初から再実行する。


## 最終検証とmain回帰

最新headad202b2で標準local CI48/48が成功し、過去headの成功項目の流用は0。Rust598件/失敗0/ignore15、UI80件/失敗0、通常版・既存DEVのDebug/Release・registry/profile・Clippy、全ブラウザ回帰、ローカルTLS/Native安全試験、文書・台帳を確認した。[CI manifest](CI_RESULTS.json)に48ログのSHA-256を記録。head948406aの中断は最終合格に含めない。

[PR39](https://github.com/mikoto2000/Mederium/pull/39)はhead条件付き通常merge50637646b7255ad67bc4a8f610435e545a7b5b93。mainのtree91b5fd82c7f141074eccb42bead487806185f5e4が検証済みheadと一致し、mainでもRust598/UI80/境界/docs/台帳12件が成功した。merge前reviews/threads/commentsは空。第三者レビューは未実施。hosted Documentation/Product Foundationはdisabled_manually/checkなしで、READMEの既存承認に基づくlocal CI・自己レビュー代替を使用し、強制mergeしていない。

| AC | C2で確認した隔離範囲 | 後続に残る範囲 |
|---|---|---|
| AC83 | strict stamina-v1/一回CAS/5容量/固定値復元/失敗保留/再起動候補 | 実catalog・登録/再試行の明示導線とHTTPはC3、実モデル品質は別許可 |
| AC84 | input+output元気口座/独立精算/負raw/5容量/75・50・25%の定性的fatigue | 実payloadの情報境界はC3、通常DOMはC4 |
| AC85 | 全3活気の排他的本人回復・他者MAINTENANCE一回/不在・失敗・中断0 | 正常turn commitとの原子結合と無推論turnはC3 |
| AC86 | care対象受理時固定/25%/現在raw/上限/H維持/receipt rollback・冪等 | 排他actorの正常/失敗/中断/停止境界へのqueue結合はC3、buttonはC4 |
| AC87 | decision-v4行動pair/Keep/種別変更制約/本人staging/秘密echo排除 | 実turn staging/公開行動・経験の原子保存はC3、意味品質は未評価 |

C2の隔離実装・標準CI・通常merge・main回帰を完了。記録追補/cleanupの実結果は追補PRとroot作業記録で確認する。IMP-043全体は採用/実装中、IMP-032の既存採用/検証中を維持し、C3〜C5や実モデル評価を完了扱いにしない。実LLM/有料API・他OSは未検証。G1〜G6の未検証経路を解放していない。

2026-12-01 C3開始時の記録訂正: 上表のAC84〜87の説明対応を正本の受入試験計画へ一致させた。以前の記録では回復/care/行動の番号対応が一行ずれていた。実装・試験・AC83〜87という総範囲は変更しない。C2 cleanupはPR40通常mergef04e72e/main文書回帰後に通常worktree remove・所有2branch -dまで完了し、directory/登録/refの不在を確認。別作業model-catalogは維持した。
