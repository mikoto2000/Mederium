# 基本設計: テスト計画

> 2026-12-01 C0後継契約: [元気・世界トークン予算](../design/ENERGY_WORLD_TOKENS.md)。ADR0020/R29〜32/AC77〜94。AC77〜94の正本試験表を使用し、旧廃止試験を安全条件へ置換。通常はFake/ローカル、長時間500正常turnとA比較、実品質は別許可。 C0時点の製品は未切替であり、旧仕様の対象部分は履歴として区別する。

## Phase 1〜4で追加する製品試験

既存T/Cを維持し、製品のテスト実測は各phaseのverificationへ記録する。AC32はT02/03/06/09、AC33はT02〜07/09、AC34はT01〜06/09を通す。実API不許可でもmock実装は続行する。phaseごとにRedを先に確認し、小さいGreenと回帰を行う。

| ケース | 対応 | 期待 |
|---|---|---|
| C36 | M-12/T03/AC18 | 別接続の並行部分精算、同revision冪等/別内容衝突、古revision、遅延usage、訂正、transaction途中rollbackで二重消費/解放なし |
| C37 | M-13/T01/02/AC20 | 保存bytes/Unicode scalar/model tokensを分離。日本語/絵文字/結合文字/長いMarkdown/codeで容量と進捗を確認。未保証推定は厳密予算に不使用 |
| C38 | M-14/T01/02/AC06 | floorで99/100/101/104/105、1/100%と上限/割合変更、大幅超過と小モデルへの変更を確認 |

## Phase 0 実測の扱い

R02/AC02の開始間隔はARCHITECTURE/SIMULATION_RULESの`max(前開始+180,前完了)`。V05/C02では短い100秒完了→180秒開始、長い600秒完了→600秒開始、重複/埋合せなしを確認する。初版probeの完了+180という誤期待は後続PRで訂正した。

[結果索引](../verification/phase-0/README.md)の18 Python/4 native/1 boundary/2 SSRとWebView12項目は隔離probeの実測。C16〜34の製品統合合格ではない。テストIDを維持し、各phaseで製品のRed→Green→Refactorを行う。実sleep/電源断/全provider/他OSは未検証、通常CIは有料APIを呼ばない。

| ID | 要件/受入 | 追加テスト |
|---|---|---|
| C35 | NFR01/R09 AC14/09 | G1〜G6の解放判定、製品bridge不存在、Linux依存問題の解消根拠、未確認経路の無効化。probe成功だけで製品featureを解放しない |

状態: レビュー用提案。通常回帰は課金APIへのネットワークを遮断する。今回実施するのは文書整合検査であり、以下のアプリテストは未実施。

## 層と実行方針

| ID | 層 | 環境・判定 |
|---|---|---|
| T01 | domain unit/property | fake clock/ID/RNG、元気0/100、重み0、抽選端点、固定乱数で最大一発話、設定範囲 |
| T02 | engine scenario | script型LLM、in-memory Store、180秒/長時間turn/停止/テーマ/沈黙/部分失敗。呼出し順と回数を検証 |
| T03 | SQLite integration | 一時DB、実transaction、barrier並列予約、FK/unique、migration/rollback/再起動 |
| T04 | adapter contract | loopback mock HTTP（wiremock候補）、認証なし/JSON/usage/切断/429/価格不明/redirect/timeout |
| T05 | prompt isolation | 全用途の入力capture、他者SOUL/reason/summary、不在/圧縮済み/時刻/金銭/キーsentinelが不在 |
| T06 | React component | Vitest/Testing Library候補、26画面/ダイアログ、empty/loading/error/conflict/戻る/活性/keyboard |
| T07 | native IPC/security | Rust境界の不正引数・秘密取得不能・CSP/Markdown、試験bridgeのproduction不在 |
| T08 | package/recovery | full/definitions往復、ZIP corpus、二重import/旧archive、容量/書込失敗/backup、会計非復元 |
| T09 | desktop E2E / OS | 実WebView/OSキーストア/スリープ/二重起動/保存先権限/長文/拡大/installer |
| T10 | release | lock/ライセンス/SBOM/依存監査、3OS build/起動、digest、署名検証 |
| T11 | simulation evaluation | 別途明示許可・予算・モデル/プロンプト版/seed/turn/実績を記録。会話を強制しない |

実装許可後は各振舞いを小さく Red（期待理由で失敗を確認）→Green→Refactoring。失敗出力と成功結果をPRに記録し、小さくcommitする。CIの通常回帰に実キーを渡さず、mock以外の推論hostへ接続できないようにする。

## 必須境界ケース

| ケース | 手順・期待結果 |
|---|---|
| C01 ターン排他 | 180秒経過時に前turn未完了→新規0件。完了後1件、sleepで10間隔経過しても補完0件 |
| C02 停止競合 | Preparing/判断並列/当選後/送信直後/Committingでpause/stop。新規送信なし、確定発話最大1、二重要求冪等 |
| C03 会計並列 | 残10に予約6を2件同時要求→1件だけ成功。agent余裕ありapp不足でも全rollback |
| C04 不明・超過 | 送信直後crash→Unknown/hold保持、同execution再送0。実績12/予約10→負残量表示、新規拒否 |
| C05 補充境界 | 旧期間hold3、新期間grant10→available7。旧実績2で精算→新期間10、旧期間消費2。二重補充0、DST/時計巻戻り/timezone変更を検証 |
| C06 記憶 | 100経験turn→古20を累積要約/生80。失敗でhead/元範囲不変。小文脈は分割、モデル変更でも記憶保持 |
| C07 圧縮滞留 | 予算待ち在席者も経験増加、当人入力は禁止。他者継続、補充後段階圧縮、未知段階を再送しない |
| C08 情報境界 | 同じ公開snapshot+本人だけ。加入前/退出中/圧縮済み生イベント、他者重み・理由が全用途に混入しない |
| C09 永続化 | 各transaction直前/直後に終了。既commitのみ復元、公開event/経験の二重配布なし、Sent不明化 |
| C10 Import | 旧ZIP/同ZIP二回/別端末/definitions→app実績とholdが減らずgrant自動増加なし、失敗時既存DB同一 |
| C11 秘密 | mock用非秘密sentinel登録→IPC/DB/log/ZIP/error/promptに不在、URL変更/redirectに送信しない |
| C12 UI | 15画面+11dialogのIDを列挙し全遷移・空/失敗/未保存/二重submit/戻るfocusを検証 |

## OS 検証と E2E 選定

2026-11-28 の [Tauri公式WebDriver資料](https://v2.tauri.app/develop/tests/webdriver/) は WebdriverIO / @wdio/tauri-service を案内し、embedded方式で3OS、native tauri-driver方式はWindows/Linuxを対象としている。Phase 0でembeddedのsecurity/production除外と実行安定性を比較検証する。Playwright等のブラウザcomponentテストだけでnative E2E達成としない。

推奨一次対象は Windows 11 x64、macOS Apple Silicon、Linux Ubuntu LTS x64。macOS Intel / Windows ARM64 / Linux ARM64はQ03で別判定。OS最小版・WebView/runtime版・CPU・store実装・installer署名状態を結果に必須記録。Windows Credential Manager、macOS Keychain、Linux Secret Service のロック・未提供・拒否・正常な未登録、実sleep/wake、2プロセス、disk full、非ASCII保存先を各OSで確認する。資格情報の試験には隔離した OS ユーザーまたはデスクトップセッション、試験専用 DB・WebView プロファイルと所有ダミーだけを使う。 [#130 の受入・検証記録](../verification/issue-130/RUN_RESULTS.md)

結果の保存先は `docs/verification/phase-N/` を実装時に作る。各結果に要件/AC/ケースID、commit、OS/版、コマンド、期待/実測、Red/Green、未検証、セキュリティ所見を付ける。実APIはプロバイダー/モデル/用途/最大金額/最大回数/期限が明示承認されるまで実施しない。

## 改訂追加: 依存境界と利用開始

| ID | 層 | 判定 |
|---|---|---|
| T12 | architecture/contract | domain/engineの公開型・依存graphとfeaturesのimportを検査。native型に依存せずfake ports/serviceでも同じ規則を利用。WASM buildはMVP条件にしない |

| ケース | 手順・期待結果 |
|---|---|
| C13 | componentからTauri moduleの直接importを禁止。native driverにTokio/reqwest/SQLx/OS型を限定、fakeで予算/抽選/記憶の同じdomain関数を評価（AC14） |
| C14 | サンプル選択→接続/モデル/予算確認→O01開始。全Markdown手書き/cloud/account/高度設定不要、費用承認前推論0、180/100/20を維持（AC15） |
| C15 | portable recordをDB dumpなしでcodec往復し、未知版拒否、全種のAPI/OAuth/storage秘密sentinel/credential_ref/pathを出力しない（AC14） |

Phase 0の方法/合否/安全ゲートは[専用計画](../verification/PHASE_0_PLAN.md)。F01〜F06/S10〜S13は将来候補でMVPの実装試験ではない。PNG全26枚は配置の資料確認を実施し、利用者指示で再生成しない。HTMLとPNGの版差はwireframes/READMEへ記録する。文書変更はリンク/ID/表/図/正本参照を検証し、アプリのRed/Green実績へ換算しない。

文書CIは `python scripts/check_docs.py` を課金API/アプリ依存なしで実行し、PRとmainの対象SHAに対する結果を確認する。checkout Actionは固定SHA、contents:read、secrets不要。アプリCI/OS検証の代替にしない。

## 外部レビュー追加ケース（アプリ/技術検証は全件未実施）

既存T01〜T12/C01〜C15を維持。以下を各層のテストリストへ追加し、実装時に小さいRed→Green→Refactoringで確認する。今回の実行結果は文書検査だけ。

| ケース | 指摘 | 要件 | AC | 期待・異常/境界 |
|---|---|---|---|---|
| C16 | H-01 | R08/R09 | AC16 | LAN無認証/キー別承認、.local mDNS、RFC1918/ULA/link-local interface/IPv4-mapped IPv6、混在DNS/rebinding/pin後変化/proxy/redirect/TLS拒否。許可外へ本文/秘密送信0 |
| C17 | H-02 | R08/R13 | AC13 | P0隔離probeの明示許可/専用キー/回数・出力・想定費用/期限/実usage請求/失効を点検。不許可はmock/localだけ、製品gateは別。今回は計画検査のみ |
| C18 | H-03 | R05/R08 | AC17 | metadata欠落→手動context/output/見積り/price/free/output形式/params。無課金回数はusage不要、価格不明有料は拒否、plain JSONもRust検証、未保証推定の用途制限 |
| C19 | H-04 | R06 | AC20 | 一turn/一event/一本文/既存summary超過、小モデル変更、結合文字/絵文字のscalar境界、coverage一致、中間保存/予算中断/crash、depth/step上限/no-progressで有限停止、失敗head不変 |
| C20 | H-05 | R05/R10 | AC18 | 回数のみ確定/usage確定価格不明/後日usage-price/既精算重複/差分訂正/期間跨ぎ/部分commit後crash。C/H/Dと台帳再構成一致、二重加算/解放なし |
| C21 | H-06 | R05 | AC19 | B100全消費→100補充=E100、繰返し同じ、hold20で80、余剰clamp/B0、B変更とG別、日/月更新、全体残量0は本人補充でも送信不可 |
| C22 | H-07 | R05/R06 | AC21 | 本文Missing/料金だけ解決/結果照会ありなし、新ID承認/追加予約/旧hold保持/成功step再利用、旧遅延応答/同承認重複/crash。head CAS一回、予算不足なら拒否、元記憶保持 |
| C23 | M-01 | R07 | AC22 | Budget/Memory/Connection/timeout/usage/ID sentinelをSelf/Managementへ格納、Decision/Utterance/Summary/fragment入力不在。他者/不在sentinelも維持。技術失敗から感情捏造なし |
| C24 | M-02 | R01/R04 | AC24 | 同turn4種保留、同target新旧pending revision、無関係操作、multi-target atomic、先行失敗と依存/独立後続、commandId hash衝突、適用commit直前直後crash復旧 |
| C25 | M-03 | R05/R11 | AC25 | 通常1組でapp/world日月同額commit、片側失敗rollback、リンク解除後差表示、予算確認前送信0、両scope並列制約、本人補充の全体解除なし |
| C26 | M-04 | R10 | AC23 | Unknown full→Paused公開閲覧/DEV記憶表示、会計guard前推論0、同/別installationの実績/hold/receipt/新account grant0、過去archive再取込/訂正競合/旧実行再送0 |
| C27 | M-05 | R01/R10/NFR01 | AC23 | Markdown本文とmetadataの一意性、過去revision/active MEMORY/staging参照/hash件数、full編集拒否/definitions新ID再取込/単独.md preview/MEMORY取込拒否、ZIP悪性path/entry上限/秘密不在 |
| C28 | M-06 | R05 | AC26 | 候補snapshotと予約の間にperiod切替/別ConnectionTest/価格・見積りrevision/補充を注入→Stale中断。同条件不足→InvariantViolation、disk→StorageFatal、予算事前不足候補外、全件再抽選0 |
| C29 | M-07 | R02/R08 | AC17 | connect/headers待ち/body idle/totalをfakeで分離、180/600秒超の低速local/長文/並列、timer調整/取消/終了待ちと打切り、未確定口座hold維持/turn重複0 |

C16/18/29はT04/T07/T09、C19/22はT02/T03/T05、C20/21/28はT01/T02/T03、C23はT05、C24/25はT02/T03/T06、C26/27はT03/T06/T08へ割当。C17は計画/承認ゲート検査、P0実API試験と通常CIを分ける。製品UIの実動作合格を文書検査で主張しない。

## 第2回レビューのテストリスト

| ケース | 振舞い |
|---|---|
| C30 | BudgetWaiting/turn間の管理安全境界でFIFOと対象revisionを適用し、run_intent/guard条件付きで再評価、架空turnなし/人間pause後自動再開なし |
| C31 | 永続scope guardが全state/restart/全推論入口で強制され、stop/start/接続test/新ID要約で迂回せず、無料非推論照会/閲覧だけ許可 |
| C32 | 債務ケースA/B/Cで吸収済みを再控除せず未吸収だけcarry、訂正は未吸収優先・吸収済み差分だけ現在還元、請求総額と二重計上なし |
| C33 | VerifiedNoCharge/金銭cap0/予約0は本人活動余力で実行可、有料/料金不明/本人予算0/負残高/guardは拒否 |
| C34 | 出典/日時/検証区分/revision付き同梱profile選択で既知能力を補完し、不足だけ手動入力、古い価格と未検証を区別し過去実績不変 |

Phase0はverification/phase-0の隔離テストでRed→Greenを確認し、製品の受け入れ試験と区別する。

## v0.6 テストリスト（計画、未実装試験は未実施）

| ケース | AC/層 | 検証対象 |
|---|---|---|
| C39 | AC39、T03/06/07 | 通常snapshot/history/query/subscriptionにprivate sentinelなし。O03/O04リンク・debug IPC/permission/JS import/trace writer不在。直接IPC拒否、runtime解除不能 |
| C40 | AC40、T01/02/03 | default継承/個別、旧データcustom、複数agent影響、境界revision/実行中変更、未知/未設定/非互換、予算templateのcopy/個別/既存不変/二重作成/rollback |
| C41 | AC41、T01/04 | resolver全判定行。usage正常/なし/部分/負値/小数/overflow/合計矛盾、cache/reasoning内数、cost報告/計算/不明、固定契約、上限なし、課金Unknown/VerifiedNoCharge、未保証推定、未知model |
| C42 | AC41、T03/04/07 | test専用口座+app/world予算、最大費用/明示承認、intent/claim、guard/残高不足送信0、送信後timeoutでUnknown、同ID再送0/旧hold+新予約、価格/model/認証変更と観測失効、本番欠落で再評価 |
| C43 | AC42、T01/02/09 | 待機/実行/停止/再開/スリープ/時計/予算/障害と一時倍率、最大処理中排他、deadline過去でも1回だけ、base不変、agent入力に速度なし |
| C44 | AC43、T02/03/05 | WORLD文化/現実差/秘密/擬似命令sentinel、seed lock前後/途中参加/再参加/再起動/ZIP、STATE候補schema/旧値保全/commit、日常記憶比較 |
| C45 | AC44、T02/03/07 | 同一決定論入力を通常/DEVで比較、trace遅延/失敗/容量/queue overflow/部分末尾/sequence gap、保存時committed一致、secret echo/header/URL不在 |
| C46 | AC39、T06/09 | モック/製品を別判定。全導線、封筒dialogのTab/Escape/focus復帰、受付/公開、default/custom、sample/file、reason表示、長い日英名、200%/390px、high contrast/reduced motion、外部素材通信なし |

今回の静的文書検査とmock interactionは`scripts/check_docs.py`と`scripts/test_wireframes.cjs`。有料API/local LLMへ送らない。将来C39〜46の製品合格をこれらのmock合格で代用しない。既存T01〜12/C01〜38と回帰を維持。C26の通常記憶表示は改訂AC39に従いDEVのみ、通常は復旧metadata。


## 2026-11-30: C47 活動・金銭分離の回帰

AC48–54。pure domain予約行列、native方針/CAS/凍結送信/独立精算、料金不明/既知混在と遅延訂正、schema35 legacyMoney/Unknown/保護維持、probe形式/usage/安全上界、通常/DEV UI/境界をfixtureで検証する。実API・全OSは別の未検証事項。GUIは架空データで標準/低い/狭いviewportを確認し、clean HEAD全ローカルCIと対象SHAを記録する。

今回の正本: [ADR0015](../adr/0015-activity-and-money-separation.md) / R22 / IMP-028。旧3方式・料金必須の記述に優先する。


## R23とPlaywright

通常画面の Playwright（[IMP-037](../product/IMPROVEMENT_BACKLOG.md#imp-037)、採用・検証中）は、実 React コンポーネントを合成データで起動し、プラットフォームアダプターの IPC 呼び出しを Fake に差し替える。観察・箱庭・住人・初期準備・接続とモデル・観察仲間・利用量・復旧・設定の主要導線を、対象画面に応じた通常幅・狭幅で確認する。画面ごとの spec、ブラウザー・OS、実行 SHA と結果は [#406 検証記録](../verification/issue-406/RUN_RESULTS.md#1-対象画面環境結果)に記載する。要件との対応は R08／R15／NFR02 と AC46／AC55 の対象導線。

オフライン回帰の実行前にロック済み依存を用意する。同梱 Chromium を使う場合はブラウザーも事前に用意する。

```powershell
npm ci
npx playwright install chromium
```

ネットワークを隔離した合成環境で回帰を実行する。Vite の待受はループバック。Playwright 設定は Service Worker と trace・スクリーンショット・動画を無効にする。外部オリジン要求の拒否は、対象 spec のルーティングと実行時の隔離条件を確認する。

```powershell
npm run test:resources-e2e
```

Windows の既存 Chrome／Edge を使う場合は、それぞれ `MEDERIUM_PLAYWRIGHT_CHANNEL=chrome`／`msedge` を指定する。Windows の製品ワークフローには既存 Chrome での実行手順がある。棚卸し時点の Product Foundation と Documentation は手動無効で、公開 CI は **NOT RUN**。 [Playwright のブラウザー設定](https://playwright.dev/docs/browsers) · [公開 CI の確認](../verification/issue-406/RUN_RESULTS.md#3-検証層ごとの保証範囲)

| 検証 | 現在の判定 |
|---|---|
| Playwright 合成回帰 | #181 の導入時18件、#391／PR #399 の旧13件置換、PR #401 マージ版の全322/322件、PR #396 マージ版の関連121/121件を固定版ごとに確認済み。31 spec の定義を照合した PR #408 マージ版 `7c88620871fee5e4ccda024cc345bfdf425c9f27` では関連4 spec 106件成功の報告がある。PR #409 で `auto-evaluation-start.spec.mjs` が加わり、PR #411 までを含む作業基点 `c89d8a0` の定義は32 spec。PR #408 固定版と PR #409 以降の全件実行は未確認。 [#408 のマージ後報告](https://github.com/mikoto2000/Mederium/issues/378#issuecomment-8308060629) · [固定版と作業基点の定義](../verification/issue-406/RUN_RESULTS.md#1-対象画面環境結果) |
| 標準 Chrome 合成レイアウト `npm run test:resources-ui` | #401 の標準20/20では観察の実効500×555pxが成功。500×499px は既存の会話欄高さ35%基準に未達。同じ fixture で再確認する場合は、ウィンドウ指定と実効寸法、計測値、Fake IPC 件数を記録する。 [寸法別の証拠](../verification/issue-406/RUN_RESULTS.md#2-旧13件の修正と狭幅観察の判定) |
| Native と製品実機 | Tauri IPC、永続化、精算・記憶保全は Native の対象試験で判定する。実 WebView2・データは実機の対象版とデータ種別を記録して判定する。実 OS 資格情報は [#130](https://github.com/mikoto2000/Mederium/issues/130)、Windows 正式配布版の通知は [#195](https://github.com/mikoto2000/Mederium/issues/195) で追跡する。 |

追加実行が必要な場合は対象を特定し、実行 SHA、spec／場面、ブラウザー・版、OS、合否、時間切れ・再試・除外、証拠を記録する。 [追加検証の範囲](../verification/issue-406/RUN_RESULTS.md#4-台帳テスト計画と追加検証)

## R24〜R26 観察体験の改善

テーマの観察者通知と本人公開を分け、受け付け直後・管理境界後・実ターン後・同一command再適用・拒否を一時DBとUIで検証する。発話判断はversion/指示とdriver/native整合を検査し、抽選・全員希望なし・失敗時非再抽選の既存回帰を維持する。画像はnativeで不正/巨大/URL拒否・metadata除去・保存CAS/再起動、UIで3表示箇所、既存headless layoutでPNG/JPEG変換/寸法/偽装SVG拒否/スクロールを検証する。依頼者指定により実機Computer Useは省略し、実APIは別許可なしに呼ばない。発話率・実機ファイル選択・全OSは未検証とする。


## AOD設計・比較の計画

[候補テスト](../development/AMBIENT_OBSERVATION_PLAN.md)と[比較計画](AMBIENT_OBSERVATION_EVALUATION.md)。今回は静的mock/schemaの構造検査をRed→Greenで追加し、文書/台帳整合を確認するだけで、新版parse/公開行動/Sceneの製品合格を主張しない。実API・Computer Useは実施せず、過去の許可/GUI結果を新機能へ転用しない。将来の意味/外面性/自然さの評価は実施条件と承認を別に必要とする。


## 2026-12-01 公開行動の追加（R27 / IMP-032）

[確定契約・データ・原子境界・情報投影・UI/DEV/ZIPへの影響](../design/CURRENT_ACTIVITY.md)を今回の追加仕様とする。判断はdecision-v3（必須nullable currentActivity）、発話はutterance-v2、公開変更イベントはActivityChanged。旧3key判断/公開行動未採用の記述はこの範囲で置換し、沈黙の保存/経験/入力と既存の安全会計・秘密境界は維持。[受け入れ検証](../verification/current-activity/RUN_RESULTS.md)。


## R28: 確認時刻と変更項目別の再確認

料金・能力の資料期限による失効は[ADR0017](../adr/0017-fact-scoped-model-confirmation.md)で置換する。確認時刻をnativeで記録し、旧期限は互換読込だけ。変更factsに応じた能力/料金の確認と固定codeによる具体的修正案内を追加し、旧spec/receiptを保持する。予算時計/短い承認TTL/Unknown/会計ガードは変更しない。[検証](../verification/model-confirmation/RUN_RESULTS.md)。


IMP-041 / AC70〜72: profile単体、環境変数を分離したsubprocess、Fakeターンの結果・会計・乱数列同一性、容量/rotation/書込失敗を検証する。通常/DEV×Debug/Releaseの共通起動処理を試験し、有限Fake baselineを記録する。実LLMを通常テストへ追加しない。[検証記録](../verification/performance-profile/RUN_RESULTS.md)。


## IMP-044 / AC73〜76

[検証記録](../verification/immutable-definitions/RUN_RESULTS.md)。domain Red/Green、native直接DTO/queue/SQLite/再起動/履歴保持、Tauri実registryからの拒否、UI staticと実Chromiumでdraft/readonly/元本文維持/サンプル確認・修正/狭幅を検証する。標準local_ciへimmutable-definition-uiを追加（計48工程）。ファイル取込/ZIPランタイムと実LLMは対象外。
