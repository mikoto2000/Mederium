# Phase 0 技術検証計画

状態: 計画のみ、2026-11-28。**技術試作・ひな形作成・実API・WASM buildは今回未実施**。P0開始は次の明示依頼後。目的はTauri MVPの実現性と依存境界を判定し、Webを実装することではない。

## 実施条件と成果物

専用worktree `codex/phase-0-feasibility` で隔離した最小probeを作り、結果は `docs/verification/phase-0/` に記録する。製品Tauriひな形はP1タスクで、probeを無審査で本実装へ昇格しない。通常はfake/loopback mock/認証なしローカル、実APIは後述の別ゲート。対象OS・CPU・toolchain・依存tag/feature/license・試行条件・期待/実測・証拠・未検証を必ず記す。

| ID | 対象・依存 | 検証手順 | 合格条件 / 不合格時 |
|---|---|---|---|
| V01 | 資格情報、R09 | Windows Credential Manager/macOS Keychain/Linux Secret Serviceへ非秘密sentinel登録/取得/削除、lock/拒否/未提供、URL変更、保存失敗注入 | 再表示なし、ログ/DB漏洩なし、平文fallbackなし。不可なら明示メモリ保持導線を実測し制約記録 |
| V02 | モデル能力、R08 | mockでOpenAI/OpenRouter/互換のrequest/JSON/usage/価格/認証なし/timeout/切断/429/未知モデルを試験 | 推論用途/usageの区別、非互換拒否、価格不明拒否、上限見積り根拠。実モデル対応の成功とは呼ばない |
| V03 | 会計・復旧、R05/R10 | 一時SQLite、同時予約、sent直前/直後crash、Unknown精算、補充跨ぎ、重複operation | 部分予約なし、二重精算/再送なし、旧hold維持。整合性違反はP1移行阻害 |
| V04 | IPC/WebView、R09/NFR01 | capability allowlist/CSP、不正引数/任意path、raw HTML/JS/URL、sentinel、devtools/log、test bridge検査 | 許可外拒否、キー再取得不可、productionにtest bridgeなし。CSPをwildcardへ緩めて通さない |
| V05 | scheduler/実sleep、R02 | 3OSで待機中/推論中/commit中sleep、復帰、時計変更、終了、多重起動 | 新規送信停止、Paused復元、埋合せなし、同じ保存先で2実行不能。通知取りこぼしを記録 |
| V06 | package/E2E、R12/R13 | 各OS/CPU候補で最小probeをbuild/install/uninstall、WebView依存、WebdriverIO候補のnative操作、署名/公証要件・費用確認 | 対象環境と操作証拠、未署名警告/必要資格明示。単にbuildしただけで出荷可としない |
| V07 | 依存・license、全技術 | 採用tagとfeatureごとにCargo/JS/native推移依存、MSRV/Node/OS要件、LICENSE/NOTICEと脆弱性を調査 | lock候補/必要性/除外feature/notice。未確認依存を採用済みにしない |
| V08 | portable境界、NFR01 | domain/native driverの依存graph、公開型にTauri/Tokio/SQL/OS型がないか、fakeサービスUI試験、同じrecordを別in-memory Storeで検証 | native buildとfakeテストで同じ不変条件。WASM buildは要求しない。境界を満たせなければADR再評価 |
| V09 | 文脈・初期導線、R06/NFR02 | 3/20人格、長い日本語/小文脈をmockで計測、全定義入力/サンプル選択、費用未承認、keyboard | 固定部分+出力を超えず開始拒否理由を表示、全Markdown手書き不要、費用認識前呼出し0。人数/サイズ値域の根拠を記録 |

## 有料検証ゲート

V02の実provider試験はP1/P3で秘密・全体/本人予約・不明保持・永続化を検証した後の追加P0結果として扱う。明示許可にprovider/モデル/用途/最大USD額/最大回数/期限/停止条件を含め、未承認なら実施しない。専用キーと外部providerの上限を推奨し、アプリ内見積りと請求を分けて記録する。予算確認前に「接続テスト」名目で推論しない。実キーをfixture/CI/logへ置かない。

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
- [Tauri capabilities](https://v2.tauri.app/security/capabilities/)、[Tauri E2E](https://v2.tauri.app/develop/tests/webdriver/)、[keyring-core](https://docs.rs/keyring-core/latest/keyring_core/): 機能/構成の候補を確認。native動作の実測は未実施。license調査は[DEPENDENCY_POLICY](../development/DEPENDENCY_POLICY.md)。

## P0完了判定

V01〜V09それぞれに合否/未実施理由/後続phaseのblocking有無を記録し、Q03/05/08/14/15/17/23〜30へ反映する。秘密/予約/復旧/最小権限に重大な不成立があればP1着手を保留し、代替案と必要仕様変更をレビューする。有料/将来Webの未実施だけを失敗扱いしないが、未検証として残す。PR/レビュー/CI/merge後検査と清掃は[実装計画](../development/IMPLEMENTATION_PLAN.md)に従う。
