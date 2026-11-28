# セキュリティ要求・基本方針

脅威: WebView XSS、悪意ある Markdown/LLM 出力、資格情報漏洩、不正課金、任意URLへのキー送信、ZIP Slip/爆弾、依存関係・配布改ざん、DB破損・多重実行。

- Rust 側のみで API キーを使用。OS キーストア（Windows Credential Manager / macOS Keychain / Linux Secret Service）候補を検証する。利用不可時は明示的メモリ保持のみ。平文への自動フォールバック禁止。
- 登録時の WebView 入力は最短寿命にし、保存後は値を返さない。秘密を SQLite、ログ、エラー、エクスポート、テスト、プロンプトに格納しない。任意入力の本文に利用者が秘密を書いた場合の注意も表示する。
- Tauri capabilities と IPC の最小権限、CSP、外部ナビゲーション禁止、安全な Markdown レンダリング、任意 HTML/JS 禁止。汎用シェル・ファイル・HTTP コマンドを公開しない。
- 接続先はユーザーの明示設定のみ。キーと正規化URLを結び付け、変更時再確認、リダイレクトで資格情報を転送しない。外部HTTPS、ローカルHTTPは明示許可。TLS検証を無効化しない。
- 予算検証、実行ID、原子的予約、プロセス排他。不明課金の再送禁止。エージェントにツール権限を与えない。
- ZIP はパス、シンボリックリンク、重複、件数、展開サイズ、スキーマ、参照整合性を検証。失敗時は既存データを変更しない。秘密を含む任意ファイルの一括コピーをしない。
- 配布物のチェックサム、CI権限最小化、依存監査、署名方針の検証。利用者データ収集はしない案。会話等が選択プロバイダーへ送信されることを明示する。

この資料は脅威モデルの出発点であり監査結果ではない。Codex は信頼境界、攻撃経路、対策、残余リスク、検証ケースを詳細化する。

## 基本設計の脅威モデル（レビュー用提案）

資産: APIキー、利用予算、私的記憶、公開履歴、ローカルファイル、配布経路。信頼境界: 利用者入力/ZIP/LLM→WebView、WebView→IPC→Rust、Rust→DB/OSキーストア、Rust→設定済み接続先、CI→利用者端末。端末管理者・マルウェアによる全メモリ読取りは防げない。選択したproviderへ本人の定義/経験を送ることを初回と接続設定で説明する。

| ID | 攻撃経路 | 対策 | 検証 / 残余リスク |
|---|---|---|---|
| S01 | Markdown/発話→XSS→IPC | raw HTML禁止、link scheme制限、外部画像取得禁止、CSP self中心、外部navigation禁止 | script/iframe/javascript/data URL corpus、WebView実機。悪意文の意味的影響は残る |
| S02 | WebView/ログ/DBからキー取得 | set-only IPC、secret型Debug禁止、header/bodyログ禁止、最短寿命、OS store | synthetic sentinelでIPC/ログ/DB/ZIP/エラー検査。入力時のWebViewメモリは残余 |
| S03 | URL置換/redirectでキー窃取 | 正規化scheme/host/port/pathにcredentialをbind、変更時再確認、redirect追従なし | 別origin/同origin redirectとも拒否、URL parser corpus |
| S04 | 並列推論/再送/補充で不正課金 | 共通gateway、全口座transaction、operation ID、Unknown保持 | barrier並列・crash・時計変更・超過応答。provider側課金上限は保証外 |
| S05 | 私的記憶混入/プロンプト注入 | 本人専用query/型、参照範囲、ツールなし、管理情報を渡さない | 他者・不在・圧縮済みsentinel、全用途capture。本人が公開発話する情報は公開になる |
| S06 | ZIP Slip/爆弾/偽ledger | path allowlist、stream上限、hash/schema/FK検証、staging、一括commit、grant非復元 | 悪性ZIP corpus・fault injection。hashは署名ではない |
| S07 | DB破損/多重起動 | OS排他+DB制約、WAL、backup/migration検証 | 同一保存先2プロセス、disk full、電源断。物理媒体破損は回復保証外 |
| S08 | 依存/CI改ざん | lock/SBOM/監査、Action SHA pin、最小権限、署名検討 | release digest/権限review。未署名配布のリスクは残る |
| S09 | 汎用IPCから任意操作 | 業務command allowlist、Rust側入力/状態検証、任意SQL/HTTP/shell禁止 | 不正command/path/巨大入力、production bundleにtest bridgeなし |

## 資格情報・接続ポリシー

Windows Credential Manager、macOS Keychain、Linux Secret Service を候補とする。keyring の現行公式資料は、storeを選ぶアプリへ keyring-core と具体的storeの利用を案内しているため、古いall-in-one利用を前提にしない。[公式keyring資料](https://docs.rs/keyring/latest/keyring/)（2026-11-28）。Phase 0 で選定・feature・ライセンスとOS実機を検証する。

storeロック/未提供/拒否時は推論を止め、利用者が明示選択した場合だけプロセスメモリに保持。再起動で失効、平文fallbackなし。キー保存とDB設定は跨ストアtransactionにできないため、新キー保存→DB参照切替→旧キー削除。失敗時は旧参照保持、orphanは所有prefixに限定して後で清掃する。削除失敗は成功と偽らず通知。

URLはuserinfo/query/fragmentを拒否し、外部HTTPSを基本とする。HTTPは明示許可したlocalhost/127.0.0.0/8/::1に限定する案。LANのHTTPはMVPでは拒否、必要性はQ21で審議。認証有無を問わず任意転送/リンク先自動取得なし。TLS検証無効化不可、認証headerをリダイレクト・proxyログへ渡さない。DNS/IPv6/OS proxyの挙動もPhase 0で確認する。

capabilitiesはmain windowの必要commandだけ許可、remote URLを許可しない。CSP候補は default-src 'self'、connect-srcはIPCに必要な最小値、object-src 'none'、frame-src 'none'、script inline/eval禁止。Tauri/WebViewの必要schemeは検証して列挙し、`*`で回避しない。独自commandも引数/状態/対象を必ず検証する。[Tauri capabilities](https://v2.tauri.app/security/capabilities/)。

## レビュー結果と残件

ローカルHTTPはloopbackだけを推奨する（Q21）。hostnameだけでなく解決先の全IPを送信前に確認し、loopback以外へ変化した場合は拒否する。IPv4/IPv6、再解決、proxy経由の送信先変化をPhase 0で検証し、環境proxyで秘密が意図しない相手へ送られないよう明示設定とする。認証なしローカル接続にも同じURL検証を適用する。

2026-11-28 文書レビュー: S01〜S09 に対策と検証経路を定義。情報境界、会計、import、秘密の設計上の検査を実施したが、コード・侵入試験・OS実機・依存監査は未実施。APIキーを含む実データは扱っていない。会話本文へ利用者自身が書いた秘密の完全検出は保証せず、export/送信時に説明する。リリース判定には TEST_PLAN の実測記録が必要。

## 将来Web/クラウドで再評価する境界（MVP対象外）

OSキーストア/Rust通信/Tauri権限はデスクトップMVPの要件。将来Webを同等に安全とみなさず、[ADR0009](../adr/0009-platform-independence.md)の分離方針を適用する。

| ID | 将来の脅威 | 方針・未検証事項 |
|---|---|---|
| S10 | browser XSS/拡張/共有端末から秘密を取得 | セッション保持を出発点に永続保管可否を別判断。暗号化だけでXSSを防げるとしない |
| S11 | OAuth callback差替え・リプレイ・キー流出 | PKCE S256、state/redirect検証、code/verifierの短命化、失効を試験。取得したキーの漏洩リスクは残る |
| S12 | cloud認可過大/共有漏洩/改ざん・旧版復元 | 最小scope/失効/暗号化と鍵管理/整合性/rollbackを将来決定。私的記憶・会話の機密も対象 |
| S13 | 2端末が同一checkpointを実行し二重課金 | 実行所有者/競合/会計統合の合否までライブ同期/同時実行を許可しない。MVPへ分散lockを先取りしない |

[OpenRouter公式OAuth PKCE説明](https://openrouter.ai/docs/guides/overview/auth/oauth)は利用者のAPIキーを取得するフローを示す（2026-11-28）。独自アカウント不要とprovider認可は別概念で、キー不要になる仕組みとは扱わない。MVPは手動キー登録を維持。運営proxy/常駐serverを将来方式の暗黙の前提にしない。APIキー・アクセストークン・ストレージ資格情報は世界データ/ログ/ZIP/LLM入力へ含めず、世界データ同期と別ライフサイクルとする。
