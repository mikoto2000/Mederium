# セキュリティ要求・基本方針

> 2026-12-01 C0後継契約: [元気・世界トークン予算](ENERGY_WORLD_TOKENS.md)。ADR0020/R29〜32/AC77〜94。金銭機能廃止を送信安全guardの撤去と混同しない。G1〜G6/秘密/SSRF/一回claim/Unknown/元記憶を維持。新store世代/CSV/DEV型の隔離を検証する。 C0時点の製品は未切替であり、旧仕様の対象部分は履歴として区別する。

## Phase 0 実測と未解放範囲

Windows dummy keystore CRUD、Tauri custom command権限/不正引数/IPC拒否/CSP/外部遷移の12項目を確認した。Windows storeの既定Enterpriseを暗黙使用せず、明示target・Local保存・同一entry直列化を候補にする。Tauri AppManifest::commandsで生成したpermissionのうち業務allowlistだけをcapabilityへ許可し、fs/http/shell pluginは追加しない。script/img/connectの遮断はCSPイベントを観測した。raw HTML無効と外部画像/リンクrenderer制限を別に保つ。

Phase 0 時点では、製品の実キー再取得/漏洩全行列・release bridge不存在、TLS/DNS race/LAN、sleep/排他、Linux依存の解消は未検証だった。[V01/V04/V07/V10](../verification/phase-0/README.md)と[ADR0012](../adr/0012-phase-zero-evidence-and-gates.md)のgateを満たすまで該当操作は無効。Phase 0 で候補に挙げた明示セッション保持は、後述の現行の資格情報ポリシーで置き換えた。probeのreport/forbiddenコマンドを製品へ組み込まない。

脅威: WebView XSS、悪意ある Markdown/LLM 出力、資格情報漏洩、不正課金、任意URLへのキー送信、ZIP Slip/爆弾、依存関係・配布改ざん、DB破損・多重実行。

- Rust 側のみで API キーを使用する。永続化は OS キーストアに限定し、利用不可時は操作を失敗として扱い、送信を止める。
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

製品の資格情報操作は `Generation2CredentialVault` を経由する。Windows Credential Manager の Generic Credential は従来の明示 target と `Local`、UTF-16LE のパスワード形式を引き継ぐ。#130 の macOS アダプターはユーザードメインの既定ログイン Keychain、Linux アダプターはセッション D-Bus 上の Secret Service の既定コレクションを使う。両者の service にビルド固有の名前空間、account/username に接続 ID と資格情報世代を設定する。OS のアクセス制御と認証プロンプトに従う。対象 OS の製品提供は [G6](../adr/0012-phase-zero-evidence-and-gates.md) の証拠で判定する。 [#130 の検証記録](../verification/issue-130/RUN_RESULTS.md)

Linux は各操作の開始時に `default` を実コレクションのオブジェクトパスへ解決する。同じハンドルで検索・作成・削除後の確認を行い、取得・更新・削除の対象はそのコレクション直下の項目に限定する。検索の前後にコレクションが利用可能でロックされていないことを確認する。対象内の不存在を確認できた場合に限り削除を成功とする。ロック時は OS の解除手順を案内し、項目操作に OS が要求する認証・許可は OS に委ねる。 [Secret Service のコレクション API](https://specifications.freedesktop.org/secret-service/latest/org.freedesktop.Secret.Collection.html)

macOS と Linux では、操作意図を確定してから、個々の既定ストア内にビルドの名前空間ごとの非秘密マーカーを確認または作成する。OS のストアパスとマーカーから得た識別値を、新しい資格情報世代への書込み前に SQLite に保存する。SQLite にはストアの生パス、マーカー本体、API キーを記録しない。再起動後は現在の既定ストアを同じ識別値と照合し、一致したハンドルだけを取得・削除に使う。既定先が変わった場合、別のストアが空でも対象世代の不存在とは扱わない。識別値がない旧 macOS／Linux 世代、マーカーの消失、照合不能は操作を失敗として扱い、OS ストアの横断検索は行わない。

削除済みと確認できた世代はローカルに記録し、途中で別ストアの清掃に失敗しても再操作で確定済み世代を繰り返し処理しない。照合できない世代があれば `Empty` や清掃完了を確定しない。Windows は従来の固定ストアと明示 target を使い、世代のストア識別値は不要とする。 [#130 の検証記録](../verification/issue-130/RUN_RESULTS.md)

更新時は操作意図と `Indeterminate` を DB に確定し、新世代の書込み後に参照を切り替えて旧世代を削除する。新世代の書込みに失敗した場合は送信を閉じる。旧世代の削除だけが失敗した場合は新世代と `CleanupPending` を保持する。明示再試行は別コマンド ID で行い、書き込むキーには新世代を割り当てる。削除は記録済みの所有世代を対象とし、対象の不存在を確認できた場合だけ冪等成功とする。ロック、拒否、利用不可、判別不能なエラーでは操作を失敗として扱う。

送信時だけ承認済み経路と各リビジョンを照合して対象世代を Rust 内で取得する。取得失敗時に送信せず、保存済みの状態を未登録へ書き換えない。IPC 応答、ログ、DB、ZIP にはキー本体や生の OS エラーを含めない。WebView の秘密入力保護と通常シェルの OS ゲートは既存の判定を適用する。

接続先は人間がM06で明示登録する。HTTPSを標準、loopback/LAN HTTPの許可条件は下表。URLのuserinfo/query/fragment、外部リンク自動取得、LLM出力からのURL登録/変更は拒否する。TLS検証無効化/HTTP redirect追従は禁止。

capabilitiesはmain windowの必要commandだけ許可、remote URLを許可しない。CSP候補は default-src 'self'、connect-srcはIPCに必要な最小値、object-src 'none'、frame-src 'none'、script inline/eval禁止。Tauri/WebViewの必要schemeは検証して列挙し、`*`で回避しない。独自commandも引数/状態/対象を必ず検証する。[Tauri capabilities](https://v2.tauri.app/security/capabilities/)。

## レビュー結果と残件

ネットワーク許可判定は下記の接続先分類・解決結果・実接続を一体で検証する。LANを安全な経路とみなさず、本文やキーが平文になる残余リスクを示す。V10/C16で実測するまでmDNS/OS resolverの互換性を保証しない。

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

## 接続先の信頼境界（H-01）

| 接続方式 | 許可条件 |
|---|---|
| HTTPS | 明示登録したURLへ標準許可、証明書/hostname検証必須 |
| Loopback HTTP | localhost/127.0.0.0/8/::1の実解決先を確認し明示許可 |
| LAN HTTP・認証なし | URL/解決IP/利用networkを示し、SOUL/記憶/会話の盗聴・改ざんリスクを承認した接続だけ許可 |
| LAN HTTP・キーあり | HTTPS推奨。例外は上記に加え対象ローカルserver専用の制限キー、平文キー送信の別確認、URL+IP集合へのcredential bindingを必須にする。provider用汎用キーを流用しない |
| 公衆HTTP | 原則拒否、全体で許可するoverrideなし |
| TLS検証無効/redirect | 禁止、例外承認で解除しない |

LAN候補はIPv4 RFC1918、IPv6 ULA、明示interfaceに限定したIPv6 link-local（zoneはOSで選択したinterfaceと照合）。IPv4-mapped IPv6はIPv4へ正規化し、loopback/LAN/globalを分類。multicast/unspecified/broadcast/metadata等の特殊宛先は拒否。IPv4 link-local/CGNAT等を勝手にLANへ拡大しない。private address自体は相手の信頼/暗号化を保証しない。

`.local`はOS mDNS解決候補とし、gx10-707e.local:11434/v1等をV10で検証する。hostname文字列だけで許可せず、解決全候補が許可classか確認する。global混在/未解決/別interfaceは送信前拒否。利用者が確認した正規化scheme/host/port/base path、解決IP集合、network context、auth mode、consent revisionを保存する。

許可済みIP集合を実接続へpinし、検証後に別resolverへ再問合せして接続しない。実peer IPを確認、再接続/新解決で集合やnetworkが変われば再許可。DNS rebinding、同じ.local名の別端末、IPv6 scope変更を検出して停止する。HTTPSのTLS hostname検証はIP pinでも元hostnameで維持する。native APIでこの保証ができない場合はV10不合格として接続機能を保留する。

LAN HTTPはproxyを使用せず、MVPは環境proxyの暗黙利用を禁止。HTTPSでproxyを必要とする場合もアプリの明示設定と経路/資格情報の再レビューを要し、実装未検証。redirectは同originでも追従せずcredentialsを転送しない。

URLのpathだけの変更でも既存の送信許可を失効し、キーの送信先再確認前は使用しない。旧secretをUIへ返さず、再bind/新キー入力を明示する。データ取込でもHTTP許可/credential bindingを持込まず再登録する。LLM自身には接続設定権限なし。

LAN例外を採る理由は自己管理serverの利用自由度、残余リスクはLAN盗聴/悪意端末/誤設定・キー用途を技術的に証明できない点。承認UIで秘密だけでなく人格/記憶/会話の平文送信を説明し、信頼できないnetworkではHTTPSを使う。

## 資格情報に関する追加根拠（2026-11-28参照）

- [OWASP Secrets Management](https://cheatsheetseries.owasp.org/cheatsheets/Secrets_Management_Cheat_Sheet.html): secretの最小権限、寿命、ローテーション/失効を重視。専用probeキーもログ/fixture/CI/ZIPへ保存せず、終了後メモリ破棄とprovider側失効を計画する。
- [OWASP HTML5 Security](https://cheatsheetseries.owasp.org/cheatsheets/HTML5_Security_Cheat_Sheet.html): Web Storageに機密を置くリスクとXSS境界を考慮する。将来Webの平文APIキー永続保存を標準にしない。
- [OWASP Session Management](https://cheatsheetseries.owasp.org/cheatsheets/Session_Management_Cheat_Sheet.html): tokenの露出/寿命/終了時の扱いを参考にする。MVPへ独自ログイン/session serverを導入する根拠ではない。

TauriはRust/OS store/set-onlyのまま。運営serverへ秘密を送信/保存しない。Web資格情報方式は将来、provider公式ガイド/利用規約の確認とsecurity review後に決める。PKCEは取得後キーの漏洩を解消しない。

将来候補の「セッション保持」は短命なprocess/Workerメモリ等を評価する意味で、localStorage/sessionStorageへの平文キー保存を標準としない。OWASPのWeb Storage/XSS注意を踏まえ、静的Web完結とBFF等の代替が両立しない場合も独断で運営serverを追加せず別設計判断とする。

アドレス/名前の分類根拠は[RFC1918](https://www.rfc-editor.org/rfc/rfc1918)（IPv4私用）、[RFC4193](https://www.rfc-editor.org/rfc/rfc4193)（IPv6 ULA）、[RFC4291](https://www.rfc-editor.org/rfc/rfc4291)（IPv6/loopback/link-local）、[RFC6762](https://www.rfc-editor.org/rfc/rfc6762)（mDNS）を参照（2026-11-28）。分類規格の存在とOS/HTTPライブラリが安全に経路固定できることは別で、V10は未実施。

第2回レビュー補足: AccountingReviewRequiredは状態横断の永続scope guard。ライフサイクル変更/再起動/補充/別接続テスト/要約新IDで迂回不可、全gateway送信前にrevision検査。非推論無課金照会だけを区別し、guard中の課金付き結果照会はMVP禁止。詳細はSTATE_TRANSITIONS。

## v0.6 診断・観察・defaults脅威

通常UIの非公開化はCSS隠蔽でなくquery/IPC/eventのallowlistで強制。debug command/権限/JS import/trace writerが通常配布物に存在しないことを検査し、runtime解除なし。DB外部調査を禁止する暗号化基盤は追加しない。DEVも資格情報/Authorization/認証URL/provider error原文を表示・保存しない。trace allowlistとsecret echo隔離、ローカル容量/削除を検証する。

default変更/metadata取得/取込/サンプル選択を送信承認と誤認しない。接続testも専用口座/全体上限/永続guard/intent/単発claimを通す。古い観測/価格・改変model ID・同IDのreplayでgateを迂回しない。新依存/素材なし、OS font/CSS/自作文字モチーフでモックを構成する。


## 2026-11-30: 任意上限の承認境界

未設定を同意としない。world+profile/connection/contract revisionをnativeで結びつけ、rendererが口座/費用/本文を注入できない従来gatewayを維持。切替でguard/Unknown/負債を消さない。料金parserは生JSON数値を固定小数点へ検証し、float/欠落0補完を禁止。無課金は証拠付き区分でありUnknownとは別。診断は固定allowlist・独立read-only、キー/生レスポンス/秘密参照を追加しない。

今回の正本: [ADR0015](../adr/0015-activity-and-money-separation.md) / R22 / IMP-028。旧3方式・料金必須の記述に優先する。


## R28: 確認時刻と変更項目別の再確認

料金・能力の資料期限による失効は[ADR0017](../adr/0017-fact-scoped-model-confirmation.md)で置換する。確認時刻をnativeで記録し、旧期限は互換読込だけ。変更factsに応じた能力/料金の確認と固定codeによる具体的修正案内を追加し、旧spec/receiptを保持する。予算時計/短い承認TTL/Unknown/会計ガードは変更しない。[検証](../verification/model-confirmation/RUN_RESULTS.md)。


IMP-041 / ADR0018: [性能ログ](PERFORMANCE_PROFILE.md)の入力を固定enum・整数・UUIDに限定し、renderer payload・本文・秘密・生エラー・URLを受け取らない。有限queueのtry_send・4MiB固定リング・OS排他lockにより、容量/二重writer/書込失敗を業務処理から隔離する。実行時にDEV情報を解放しない。[自己レビューと検証](../verification/performance-profile/RUN_RESULTS.md)。


## IMP-044 登録定義の整合性レビュー

[契約](IMMUTABLE_DEFINITIONS.md)。rendererのreadonlyを信頼せず、queue/共通保存/SQLiteで拒否する。エラーは静的DefinitionImmutable。サンプルpreviewは静的本文の読取りだけ、確定DTOは固定構造/文字数・byte数検証、空データへのatomic保存。秘密/外部パス/任意実行は追加しない。triggerを消す外部DB改変を防ぐ暗号学的保護とは主張しない。新依存/追加LLMなし。
