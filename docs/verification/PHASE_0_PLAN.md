# Phase 0 技術検証計画

実施結果: [Phase0索引](phase-0/README.md)、[総合報告](phase-0/SUMMARY.md)。全Vを評価しPARTIAL、内訳に実測PASS/未検証/DOCを記録。以下は計画の正本で、計画に列挙した全試験を実施済みという意味ではない。製品機能はADR0012のgateに従う。

状態: 第2回レビュー修正後、2026-11-28の明示依頼でPhase 0を実施。製品ひな形/実装/WASM buildは対象外、有料APIは別許可なし。目的はTauri MVPの実現性と依存境界を判定し、Webを実装することではない。

## 実施条件と成果物

専用worktree `codex/phase-0-feasibility` で隔離した最小probeを作り、結果は `docs/verification/phase-0/` に記録する。製品Tauriひな形はP1タスクで、probeを無審査で本実装へ昇格しない。通常はfake/loopback mock/認証なしローカル、実APIは後述の別ゲート。対象OS・CPU・toolchain・依存tag/feature/license・試行条件・期待/実測・証拠・未検証を必ず記す。

| ID | 対象・依存 | 検証手順 | 合格条件 / 不合格時 |
|---|---|---|---|
| V01 | 資格情報、R09 | Windows Credential Manager/macOS Keychain/Linux Secret Serviceへ非秘密sentinel登録/取得/削除、lock/拒否/未提供、URL変更、保存失敗注入 | 再表示なし、ログ/DB漏洩なし、平文fallbackなし。不可なら明示メモリ保持導線を実測し制約記録 |
| V02 | モデル能力、R08 | mock/localと、別ゲート承認時だけ隔離実APIでJSON/日本語判断/usage/価格/文脈/出力/reasoning/エラー/能力欠落/手動profile/長時間を試験 | 料金特性×予算方式ごとの必須能力、手動補完、無課金と価格不明を区別。実API未実施は互換成功と呼ばない |
| V03 | 会計・復旧、R05/R10 | 一時SQLite、同時予約、sent直前/直後crash、口座別部分精算/訂正/Unknown、補充跨ぎ、固定容量補充、重複operation/当選後予約revision | 部分予約なし、二重精算/再送なし、旧hold維持。整合性違反はP1移行阻害 |
| V04 | IPC/WebView、R09/NFR01 | capability allowlist/CSP、不正引数/任意path、raw HTML/JS/URL、sentinel、devtools/log、test bridge検査 | 許可外拒否、キー再取得不可、productionにtest bridgeなし。CSPをwildcardへ緩めて通さない |
| V05 | scheduler/実sleep、R02 | 3OSで待機中/推論中/commit中sleep、復帰、時計変更、終了、多重起動 | 新規送信停止、Paused復元、埋合せなし、同じ保存先で2実行不能。通知取りこぼしを記録 |
| V06 | package/E2E、R12/R13 | 各OS/CPU候補で最小probeをbuild/install/uninstall、WebView依存、WebdriverIO候補のnative操作、署名/公証要件・費用確認 | 対象環境と操作証拠、未署名警告/必要資格明示。単にbuildしただけで出荷可としない |
| V07 | 依存・license、全技術 | 採用tagとfeatureごとにCargo/JS/native推移依存、MSRV/Node/OS要件、LICENSE/NOTICEと脆弱性を調査 | lock候補/必要性/除外feature/notice。未確認依存を採用済みにしない |
| V08 | portable境界、NFR01 | domain/native driverの依存graph、公開型にTauri/Tokio/SQL/OS型がないか、fakeサービスUI試験、同じrecordを別in-memory Storeで検証 | native buildとfakeテストで同じ不変条件。WASM buildは要求しない。境界を満たせなければADR再評価 |
| V09 | 文脈・初期導線、R06/NFR02 | 3/20人格、長い日本語/小文脈をmockで計測、全定義入力/サンプル選択、費用未承認、keyboard | 固定部分+出力を超えず開始拒否理由を表示、全Markdown手書き不要、費用認識前呼出し0。人数/サイズ値域の根拠を記録 |

## 有料検証ゲート（H-02、計画のみ）

P0は製品と分離した単発/直列の最小LLM probeを計画する。製品P1/P3の完全会計完成を前提にしない。実行前に利用者の明示許可（provider/モデル/用途/最大リクエスト回数/最大出力token/最大想定USD費用/期限/停止条件）を記録し、専用キーを使う。各送信前にローカルの回数/出力/想定費用の残上限を確認、想定額が計算できない呼出しは禁止。自動retry/fallback/Unknown再送なし、並列送信しない。

製品DBや本実装へprobeを埋め込まず、専用一時領域で実行記録（実行ID、用途、想定/実usage/実費用、根拠、結果status、provider request IDの安全部分）を保存する。本文には架空のサンプルだけ、ログはallowlistでheader/秘密/生エラーを保存しない。実キーはリポジトリ/CI/fixture/世界/ZIPへ置かず、OS storeまたは短命メモリから取得、終了時に保管/メモリを破棄しprovider側でも失効する。失効不可は未完了と記録する。

provider側の上限も設定可能なら併用し、実績と請求画面/照会の数値を照合する。遅延/未知費用は不明として記録して停止し、残枠を無条件再利用しない。probeの想定費用は実請求の厳密上限保証でない。許可/専用キーが得られなければmock/無課金localでV02を行い、有料互換性は未検証とする。今回は隔離probeを作成/実行するが、有料API呼出しは別許可なしで行わない。

製品の有料推論は従来どおりP1/P3の秘密/原子予約/部分精算/永続復旧基盤が完成してから。P0 probeの許可は製品稼働への許可に流用しない。

## 将来候補の調査と別ゲート

ここは机上の制約整理のみ。P0でWebアプリやWASM/IndexedDB/OAuth/cloudの実装・全互換試験を必須にしない。将来の試作許可時に次の合否を具体化する。

| ID | 論点 | 将来試験の判定観点 |
|---|---|---|
| F01 | Rust/WASM/Worker | domain依存、乱数/時計/整数・JSON、UI応答、キャンセル/寿命、nativeとのcontract同値。engine全体移植を前提にしない |
| F02 | Fetch | CORS/preflight/auth/usage、redirect/abort、HTTPS→local/混在content/到達性。proxy必須ならbrowser完結方針と再審議 |
| F03 | IndexedDB/File API | transaction原子性、容量/消去/永続許可、upgrade失敗、tab競合、ZIP stream。SQLiteと同じdurabilityと仮定しない |
| F04 | OpenRouter PKCE/browser秘密 | S256/state/redirect、取得キーの寿命/失効、XSS/再読込/共有端末。独自アカウントを新設しない |
| F05 | 任意Storage Provider | Drive/OneDrive/S3/R2/S3互換/WebDAVの認可/CORS/scope/費用/版/整合性/暗号化、利用者の準備負担 |
| F06 | 複数端末共有 | 確定checkpoint/不明推論/会計/実行所有者/競合/退行復元。二重送信を防ぐ方式が決まるまでライブ同期を提供しない |

## 公式資料で確認した範囲（2026-11-28）

- [Rust target資料](https://doc.rust-lang.org/rustc/platform-support/wasm32-unknown-unknown.html): OSに依存する標準機能には制約がある。domainからI/Oを外す根拠。古いRust/WASM bookは保守終了表示があるため採用版の保証には使わない。
- [Fetch標準](https://fetch.spec.whatwg.org/): CORS/redirect等を規定。候補LLM endpointのCORS対応を確認したという意味ではない。
- [IndexedDB仕様](https://www.w3.org/TR/IndexedDB/): record/index/transactionの候補。参照版はWorking Draftで、browser互換/容量を保証しない。
- [Worker仕様](https://html.spec.whatwg.org/multipage/workers.html): UIとは独立した処理環境の候補。常時実行・sleep継続を保証しない。
- [OpenRouter PKCE](https://openrouter.ai/docs/guides/overview/auth/oauth): ユーザーのAPIキー取得フローがある。Mederiumからの利用・認可/費用/秘密保持は未検証。
- [Tauri capabilities](https://v2.tauri.app/security/capabilities/)、[Tauri E2E](https://v2.tauri.app/develop/tests/webdriver/)、[keyring-core](https://docs.rs/keyring-core/latest/keyring_core/): 機能/構成の候補を確認。後続のWindows部分実測は[結果索引](phase-0/README.md)、license調査は[DEPENDENCY_POLICY](../development/DEPENDENCY_POLICY.md)。

## P0完了判定

V01〜V12それぞれに合否/未実施理由/後続phaseのblocking有無を記録し、Q03/05/08/14/15/17/23〜30へ反映する。秘密/予約/復旧/最小権限に重大な不成立があればP1着手を保留し、代替案と必要仕様変更をレビューする。有料/将来Webの未実施だけを失敗扱いしないが、未検証として残す。PR/レビュー/CI/merge後検査と清掃は[実装計画](../development/IMPLEMENTATION_PLAN.md)に従う。

## 外部レビュー追加検証（実施範囲・未実施は結果記録を参照）

| ID | 対象・方法 | 合格 / Phase 1移行阻害 |
|---|---|---|
| V10 | H-01/M-07: LAN無認証/キー例外、mDNS .local、IPv4/IPv6/ULA/link-local interface、混在DNS/rebinding/resolve後IP変化/proxy/redirect、低速local/長文/並列でtimer分解 | 許可範囲外に本文/キーが一byteも出ない、TLS/redirect制約、180秒超でターン重複なし。経路固定不能/意図しない資格送信はblocking。timer600/1800/上限7200は候補で実測後決定 |
| V11 | H-04/H-07/M-01: 巨大一turn/一event/UTF-8結合文字/既存summaryをfragment化、途中予算不足/crash/結果Missing、新ID復旧、遅延旧応答、縮小失敗 | 原文/active head保持、完全coverage、有限上限、旧holdと新予約両方保持、技術sentinel不在。復旧不能/二重head/無限loopはblocking |
| V12 | H-05/M-02/M-04/M-05: 回数のみ/usageのみ/価格遅延の部分精算、対象別pending FIFO/失敗依存、Unknown full復元、独立Markdown/revision/hash | 台帳非巻戻し、閲覧復元と開始guard、二重精算/保留重複なし、full改変拒否と定義新規取込の分離。データ損失/課金迂回はblocking |

有料互換性未検証でも、無課金local/mock経路と安全境界が成立すればP1のnative基盤へ進める。未確認のproviderを製品対応済みにせず、そのprovider有料利用のgateを閉じる。検証未実施OS/低速モデルの値も成功扱いしない。具体的な結果と残件をレビューしてphase移行を判断する。

H-08管理境界/run_intent、H-09全経路guard、M-08債務A/B/C、M-09ゼロ枠、M-10profile選択をV03/V05/V09/V12へ追加。設計修正を先にcommitしてからprobe開始。
