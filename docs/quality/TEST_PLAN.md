# 基本設計: テスト計画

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

推奨一次対象は Windows 11 x64、macOS Apple Silicon、Linux Ubuntu LTS x64。macOS Intel / Windows ARM64 / Linux ARM64はQ03で別判定。OS最小版・WebView/runtime版・CPU・store実装・installer署名状態を結果に必須記録。Windows Credential Manager、macOS Keychain、Linux Secret Serviceのロック/未提供/拒否と明示メモリ保持、実sleep/wake、2プロセス、disk full、非ASCII保存先を各OSで確認する。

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
