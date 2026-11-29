# 未決事項

## Phase 1〜4依頼と第3回レビュー

製品実装は2026-11-28の追加依頼で許可された。過去の設計/Phase 0記録にある「未許可」は当時の範囲。実API利用許可は別で未取得。M-11〜14の方針/試験/残件は[第3回追跡](../quality/reviews/2026-11-28-third-review.md)。M-11はPhase 5へ、M-12はPhase 1/3へ、M-13/14はPhase 4へ引継ぐ。現行圧縮規則は100到達後の次判断前であり、floorの明示化はこの閾値を変えない。未解決gateの迂回によってAlpha完了を宣言しない。

### Q06補足: 期間内に精算できた超過と横断債務（Phase 3・採用）

会計正本は`available=G-C-H-D-debt_absorption+debt_refund`と、横断債務の`target=max(0,origin実績-元予約額)`を定める。旧Unknownが期間後に確定する例は明確だが、期間内に実績全額をCへ計上・支払い済みの場合のcoverageは未記載。予約3/期間内実績5をC=5とし、同じ超過2を別途吸収すると二重控除する。期間内に精算済みの超過を次期に再発行する場合も、消費済み予算を再び減らす。

2026-11-28に利用者が「期間内で賄えた分は再控除せず、不足分だけ繰り越す」を明示採用した。期間内Cで賄えた超過をorigin coverageとして台帳に記録し、同額の横断控除を発行しない。負残量を隠さず、その不足分だけを未払いとして次期へ移す。旧Unknownの元予約を超える遅延実績は従来どおり横断債務へ一回だけ振り替える。origin coverageと将来期のabsorptionを区別し、前者の減額は旧Cだけ、後者の減額は既存規則の未吸収優先・現在refundとする。請求集計は一貫してorigin実績だけ。

### Q06実装整合: 補充timezoneの設定主体（Phase 3・実装整合を解決）

CONFIGURATION/M08ではtimezoneの設定主体はAPPLICATIONである。初期実装の活動フォームの独立入力を取り除き、共通設定とnativeの受付条件へ統一した。口座の当期zoneとperiodのIANA snapshotを維持し、停止中の明示保存・次境界適用・同じ暦日/月の二重付与防止を実装した。予定上書き/Unknown/遅延精算/保存失敗の全rollback、UI/実IPCでの制約を検証した。[Phase 3の記録](../verification/phase-3/RUN_RESULTS.md)に合否と範囲を残す。実用口座を作る製品送信経路は未解放で、実アプリDBの実用口座も0件のため既存利用者の口座移動は発生していない。実WebViewでの条件付きフォーム操作・実LLM接続の合格とは区別する。

| 条件 | 採用した残量・次期の扱い |
|---|---|
| G10/予約3/期間内実績5 | C5、残5。次期G10から超過2を再控除しない |
| G3/予約3/期間内実績5 | C5、残-2で停止。不足2だけ次期G10から吸収し残8 |
| 旧予約3がUnknown、次期G10で実績5判明 | 判明前D3で残7、判明後D0/債務2吸収で残8（従来例を維持） |
| 期間内に5を賄った後、期間後に実績6へ訂正 | 旧Cは6。既に賄った超過2を再控除せず、追加の1だけ横断調整 |

既存の旧期間専用`CarriedDebt`計算は遅延確定の例だけを対象とし、同一originへの適用を拒否する。期間内coverageとの台帳統合と境界テストは後続実装で行う。これは会計方針の採用であり、実LLM試験や有料利用の許可ではない。

## Phase 0 結果に基づく残件（2026-11-28）

以前の「未実施」は当時の記録。現在の結果は[Phase0](../verification/phase-0/SUMMARY.md)を優先する。全Qを解決済みにはしない。Q29の「未承認0」は予算承認がない状態を指し、M-09の確認済無課金・金銭0の正当な利用と区別する。Q31の債務/容量算術は一部実測、Q32/33/34/35は部分検証のまま。

| ID | 論点 | 推奨案・判断根拠 | 解消条件 |
|---|---|---|---|
| Q36 | Linux glib依存問題 | Tauri/GTKの上流修正または検証済patch。glib0.20をGTK3へ強制置換しない。Windowsの成立性と分離 | V07、G6。影響解析/緩和の審査と実機確認までLinux native無効 |
| Q37 | 製品秘密/会計/guard統合 | P0の小さなモデルを製品合格に流用せずP1/P3で全経路試験 | G1/G3。実キー/有料送信をそれまで無効 |
| Q38 | OS sleep/排他/配布 | 専用実機で3OSの実sleep/同一保存先多重起動/installerを評価 | G2/G6。未確認の自動連続実行・OS配布を解放しない |
| Q39 | tokenizer/実品質/時間・容量 | byte測定だけではモデルtoken上界や品質を確定しない。候補のまま実tokenizer/許可済モデルで評価 | V02/09/10/11、G3/G4。実LLMは別許可 |
| Q40 | 推移license/NOTICE/保守停止 | 全lock inventoryに基づき到達性/OR選択/MPL等を個別整理、chronoを直接新規採用しない | G6。release前に通知物・advisory再確認 |

確定仕様を変更せず、基本設計で推奨案・根拠・検証方法を提示する。

| ID | 論点 | 暫定案 / 状態 |
|---|---|---|
| Q01 | 名称重複・商標 | Mederium 採用済み、調査未実施 |
| Q02 | リポジトリ・識別子・著作権表示 | Mederium / dev.mikoto2000.mederium / mikoto2000（確認要） |
| Q03 | OS・CPU・署名・公証 | デスクトップ3 OS、詳細未決。モバイル対象外の提案 |
| Q04 | UI言語・外観 | 日英、ライト/ダーク、ミニマル＋箱庭、未確定 |
| Q05 | 人数・間隔の値域・Markdownサイズ | 検証で決定。180秒は確定 |
| Q06 | 予算通貨・補充境界・繰越・変更 | USD、OS timezone、繰越なしを提案 |
| Q07 | 予算不明実績・無料料金・推定精度 | 安全側で予約維持、精算手順要設計 |
| Q08 | 記憶トークン上限・圧縮失敗 | 100/20%は確定、モデル依存上限と段階圧縮の詳細要設計 |
| Q09 | 一人の独り言、テーマなし開始、ゼロ人 | 許容、許容、停止を提案 |
| Q10 | 人格/モデル編集、退出、予算枯渇中の経験 | 次ターン適用、記憶維持、在席中の経験蓄積を提案 |
| Q11 | 初回ウィザード・サンプル・世界初期化 | サンプル同梱、既存世界バックアップ後初期化を提案 |
| Q12 | 停止・一時停止・キャンセル・復旧 | 安全境界停止を提案、課金不明は再送しない |
| Q13 | UI固定アルゴリズム・設定の所有者 | WORLD管理、MVPでアルゴリズム選択なしを提案 |
| Q14 | Crate分割・依存ライブラリ・IPC | 基本設計で検証 |
| Q15 | 接続テストの費用・料金不明モデル | 無料メタデータ優先、有料テストは明示同意・予算管理 |
| Q16 | インポートによる予算復元・重複 | 実績の巻き戻しや二重課金を防止する方式要設計 |
| Q17 | 発話長・構造化出力・タイムアウト | モデル検証で決定 |
| Q18 | 世界全体とアプリ全体の予算重複 | 両方の制約を適用する案。単一世界ではUI簡素化可 |
| Q19 | 記憶要約待ちの全員停止・再開 | 予算補充後再開を提案、無限エラー再試行禁止 |

## 基本設計レビューの推奨案（2026-11-28）

以下は合意済み仕様の変更ではなく、承認/検証待ちの設計提案。Q01/Q02を含め、未実施の調査を完了としない。

| ID | 推奨案・判断根拠 | 決定/検証ゲート |
|---|---|---|
| Q01 | 名称は維持、公開前に主要地域/OSS/ドメインの重複調査。名称変更コストを公開前に抑える | P6公開前、人による権利判断。調査未実施 |
| Q02 | 識別子案は仮置き、著作権/同梱素材確認。利用者指定のGitHubリポジトリは mikoto2000/Mederium | リポジトリ確認済み、識別子/素材権利はP0/P6 |
| Q03 | Windows11 x64/macOS ARM64/Ubuntu LTS x64を一次候補、追加CPUは別評価。3OS方針を守り検証負荷を限定 | P0で最小OS/runner/署名費用、P6実機。無署名の警告/固定費ゼロとの緊張を評価 |
| Q04 | 日英、system/light/dark、ミニマル観察UI。言語差を初期構造に織込むが範囲は未承認 | P5 UIレビュー、翻訳/contrast/拡大 |
| Q05 | UI_SPECIFICATIONの値域/ZIP上限を初期候補。既定180/100/20は維持 | P0 token/人数性能、P5大規模データ。数値は暫定 |
| Q06 | USD整数、IANA timezone、繰越なし、旧Unknownは新期間にもhold。手動補充はgrantのみ追加、基本容量を分母に維持（ADR0010で旧案置換） | P3 DST/時計変更/跨期間、DATA_MODELの会計例レビュー |
| Q07 | 不明を0実績にせずhold、根拠付き追記精算。無料0価格と価格欠落を分離 | P1/P3/P0能力検証。上限推定はprovider課金保証ではない |
| Q08 | 文脈全体算定、100到達時20圧縮、段階staging、全成功でhead更新。元経験無断削除なし | P4小文脈/失敗/滞留、LLM_INTEGRATION |
| Q09 | 一人独り言/テーマなし許容、ゼロ人は開始拒否/境界停止。発話強制を避ける | P2 C01/02、UXレビュー |
| Q10 | 編集/退出は次境界、人格/モデル変更でも記憶維持、在席予算枯渇中も経験記録 | P2/P4 snapshot/所属/文脈の検証 |
| Q11 | 同梱3人格と2背景は選択式、接続/予算は明示。世界初期化前backup必須、app会計維持 | P5初回導線/復元/失敗時非破壊 |
| Q12 | 新規送信即停止、送信済みだけ安全完了、再起動Paused、同IDのUnknown自動再送なし | P0 sleep、P2停止競合、STATE_TRANSITIONS |
| Q13 | WORLD所有、参加E/100・重みDesire×E/100固定、判断精算後E。設定階層なし | P2固定RNG、UI固定表示 |
| Q14 | 3Crate、I/Oはdesktop内modules、Commands+Channel、Eventsはinvalidateのみ。過剰分割を避ける | P0依存/IPC検証、ARCHITECTURE |
| Q15 | 無料metadata優先、製品有料テストはgateway予約、P0隔離probeは専用の回数/出力/費用上限と許可。価格不明有料は拒否 | P0/P1接続contract、P3有料ゲート |
| Q16 | allowlist ZIP/staging、receiptで重複拒否、app台帳維持、別installation grant=0 | P5 C10、EXPORT_FORMAT |
| Q17 | 判断厳格JSON、発話text、接続/応答開始/読取/全体timerを分離、低速localの候補値はP0後確定、補修LLM/自動retryなし。非互換を曖昧に隠さない | P0 model能力/usage/出力上限、P2 mock |
| Q18 | agent方式にかかわらずapp/worldの日次/月次金銭上限を一括予約。通常UIは全体予算1組でapp/world同額リンク、高度設定で独立 | P3並列/全scope rollback |
| Q19 | 当人だけ活動停止、他者継続、全員予算不足ならBudgetWaiting、補充後再開。非予算エラーは手動確認 | P4 C07、無限retryなし |

## 設計で明確化した不整合・追加判断

| ID | 原資料の緊張/未定義 | 推奨解決・根拠・検証 |
|---|---|---|
| Q20 | D08の履歴選択と、記憶参照/会計を含む完全復元の整合。D09の「すべて初期化」と会計巻戻し防止 | fullとdefinitionsを分離、履歴なしは記憶/旧残高なし。初期化でもapp台帳保持。文言はUI仕様で明記、wireframeは例のまま。P5 round-tripと旧archive試験 |
| Q21 | ローカルHTTPの範囲がloopbackかLANか未定義。LANは盗聴と送信先誤認の危険 | H-01対応: HTTPS標準、loopback/LAN HTTPはscope限定の明示許可、キー例外は別確認。mDNS/IPv4/IPv6/peer固定/proxy/redirectはV10検証、TLS検証無効化不可 |
| Q22 | 100到達時80保持と、圧縮をturn先頭で行う順序の解釈。予算待ちで100超過を保存できるか | 100到達後に要約必要を記録、次判断前に古20圧縮。予算不足なら生経験は保持し入力停止。「保存上限」と解釈しない。前回レビュー対応で設計採用、今回依頼で承認済み。V11/P4 AC06/C06/07の製品統合・品質は未検証 |

設計案の採否は本表の追記で記録し、確定要件を変える場合は担当仕様とADRを同時更新する。方式採用と実機検証完了を区別する。Q06/15/17/18/21/30の従来案は外部レビュー修正で下記の正本へ更新し、数値/互換性の検証待ちは維持する。

## 改訂方針に関する技術上の未決事項

実行環境分離/容易な開始/Tauri MVP維持は今回の依頼で採用。下記具体方式は未検証で、将来機能の採用決定ではない。検証IDは[Phase 0](../verification/PHASE_0_PLAN.md)。

| ID | 未決事項 | 推奨案・判断根拠 | 検証/決定時期 |
|---|---|---|---|
| Q23 | engine/runtime境界とport粒度 | command/result/effectの小さな調停、native driverにTokio限定。fakeテストに必要なportのみで汎用frameworkなし | V08、P0/P1。分離方針は採用、具体形はレビュー待ち |
| Q24 | Rust/WASM再利用範囲 | まずdomainを候補、全crateのWASM対応を要求しない。OS/RNG/数値制約を将来検証 | F01、Web版前。MVPでWASM buildなし |
| Q25 | Fetch/IndexedDB/Worker/File APIの差 | 原子的業務Store/serviceを共有し、CORS/容量/寿命/停止は別合否。native同等保証を主張しない | F01〜03、Web版前。proxy追加は別判断 |
| Q26 | PKCE/browser資格情報 | S256/state/redirectを検証、セッション保持から評価。永続保管/失効/XSSを別審査 | F04、Web版前。MVPは手動BYOK |
| Q27 | 任意cloud/BYOSのprovider・暗号化・認可・費用 | local標準、cloud不要で開始。Drive/OneDriveの容易さとS3/R2/WebDAV等の準備負担/CORS/権限を比較。registryなし | F05、同期前。provider未選定 |
| Q28 | 共有状態・端末間排他/競合/会計 | ZIPはPaused復元、同時稼働/合算上限を保証しない。所有者/Unknownを解決するまでライブ同期なし | F06、同期前。MVPに分散lockなし |
| Q29 | 通常/高度設定と料金既定 | サンプル/180秒/100/20を使用、通常全体予算1組は未承認0で開始不可、見積り承認後に同額app/worldリンク設定。費用認識を省略しない | V09、P5 AC15/UX評価 |
| Q30 | portable形式とDB互換・復元範囲 | 独立WORLD/PLACE/SOUL.mdとJSON/JSONL metadata、UUID参照、独立version（ADR0011）。全種の認証秘密/OS参照を除きcheckpointを再送命令にしない | V08/P5、F03/F06は将来。未知版/旧版変換試験 |

文書整合の解決: 予算業務規則をBUDGET_ACCOUNTING、圧縮/文脈規則をMEMORY_MANAGEMENTへ集約し、DATA_MODEL/LLM_INTEGRATIONは参照する。HTML/PNGの旧導線と改訂UI仕様を区別する。将来技術の未検証をMVPの重大未解決バグと混同しない。

今回の会話でキャッチコピーを「壁になって推しを愛でる。」へ改訂。PNGは利用者の明示指示で変更しない。名称Mederiumや観察主体のルールは不変。

## 外部レビュー修正の採用・残判断（2026-11-28）

H-01〜M-07の全14件は[対応記録](../quality/reviews/2026-11-28-basic-design-review.md)でAccepted。設計不足を修正し、技術の成功とは報告しない。

| ID | 論点 | 採用案・根拠・残条件 |
|---|---|---|
| Q31 | 容量と補充（H-06） | ADR0010採用: 許容予算=基本容量B、Gだけ補充。旧分母同額加算は未確定案で確定式変更なし。別の合意が提示された場合のみ人間承認へ戻す。C21/V03未実施 |
| Q32 | LAN HTTPキー例外/ネットワーク互換 | SECURITYの専用localキー・別承認・IP/URL/network固定を採用。盗聴リスクは残る。mDNS/interface/DNS pinが実現できなければ当該経路は未対応としV10で再判断、TLS制約を緩めない |
| Q33 | 方式別能力・token推定/長時間timer | 手動profileを採用、無課金回数方式は厳密usage不要。安全上界が証明できない推定はtoken厳格/有料予約に不使用。600/1800/7200等は候補、V02/V10で値とprovider対応を決定 |
| Q34 | 有限圧縮と復旧 | 本文scalar分割/summary再圧縮/staging/CAS、新ID承認を採用。深さ16/128段階は候補、V11で品質/費用/終端を評価。予算不足と固定context過大は設定修正で回復 |
| Q35 | Markdown/full復元とentry上限 | ADR0011採用、Unknownでも閲覧復元/会計guard、別installation grant=0。未配布形式案なので旧実データ移行なし。4096entry等の数値と大規模容量はP5/V12で検証 |

Q01〜30の他の未決事項は維持。設計修正時点の新たなプロダクト仕様の人間判断待ちは0件。Phase 3で発見したQ06の期間内coverageは上記の利用者確認により採用し、domain/SQLiteの期間内不足・期間後訂正・差分refundまで実装/検証した。LANの例外/補充は今回許可された設計比較・採用の範囲で理由を記録し、既存確定方針と矛盾する判断を無断確定しない。

## Q33補足: OpenAIの事前入力計数を使う実装候補（2026-11-29、未実装）

利用者はOpenAI接続情報と接続承認の提供で足りるか質問した。現時点では入力上界の実装不足であり、接続許可だけでは解決しないと説明した。元のPhase 3から厳密token/従量token方式を削除する合意はしていない。実API/実キー/有料利用の追加許可もまだない。

候補はOpenAI Responsesの同じinput/model/instructionsをnativeの不変payloadとして保持し、公式`POST /v1/responses/input_tokens`の結果と`max_output_tokens`で予約を作る方式。公式資料は計数が構造tokenを含む正確な入力数を返し、計数自体が無料・通常推論quota外とする。出力は非表示tokenも上限内に含める。Chat Completionsに対するUTF8推定へこの保証を転用しない。

- [入力計数の公式ガイド](https://developers.openai.com/api/docs/guides/token-counting)
- [計数API仕様](https://developers.openai.com/api/reference/resources/responses/subresources/input_tokens/methods/count)
- [無料/通常quota外の説明](https://help.openai.com/en/articles/4936856-understanding-and-counting-tokens)

実装条件案: API自身の無料/通常quota外と、アプリの回数枠は別とする。追加の計数HTTPにも既存のworld/profile所有の有限な接続確認回数枠1と全体4口座の金銭0を原子予約し、guard/負残高/旧Unknownを迂回しない。情報主体は元の本人/turn、予算主体は共通の接続確認口座と明記する。計数だけでは人格の推論活動枠を消費しない。設定保存だけで通信せず、計数先・追加通信・無料根拠を明示してNative開始/接続確認の操作に同意を結び付ける。

正確数をIPCから受理せず、nativeが承認済みTLS宛先/キー/単一claimから得た計数結果を、同じ不変payload・profile/料金/経路/credential revision・power/network世代に結ぶ。原子精算と数値根拠だけを保存し、本文やキー/hashをproofへ保存しない。失敗/失効/crash後の自動再送・古い数値の新本文への再利用をしない。未確定は保持する。

actor mutexを保持したまま計数HTTPを待たない。判断後の発話候補の計数も全員分が終わってから予算を固定し、抽選後は当選者の同じpayloadだけを予約する。通常pauseは新規送信を止め、power/network失効は計数と生成の両方へ効く。計数枠不足を正常な沈黙として反復しない。追加通信の会計と新adapterはモック/localhostで先に検証する。
