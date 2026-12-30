# 依存関係の方針

> 2026-12-01 C0後継契約: [元気・世界トークン予算](../design/ENERGY_WORLD_TOKENS.md)。ADR0020/R29〜32/AC77〜94。C0は依存変更なし。C1〜C5も既存native/runtime/JSON/calendar/writerと標準整数/CSVを優先し、新tokenizer全対応やplugin基盤を先取りしない。必要な追加はlicense/MSRV/必要性を個別確認。 C0時点の製品は未切替であり、旧仕様の対象部分は履歴として区別する。

## Phase 4の直接利用

既存lock内のunicode-segmentation `=1.13.3`をnative adapterだけで直接利用し、本文fragmentの分割位置を可能な範囲で書記素境界に寄せる。単一の巨大書記素はdomainのUnicode scalar分割に戻し、token計測とは区別する。ローカルregistryの同梱manifest/MSRV 1.85.0とLICENSE-MIT/Apacheを確認した（MIT OR Apache-2.0）。新しいpackage/versionは追加しない。domain/engineの依存は増やさない。

sha2 `=0.10.9`は既存のbuild時worktree IDに加え、nativeのimmutable記憶source/入力/設定fingerprintの整合性確認に使用する。通常のIPCへ本文hashを返さない。既存版・MIT OR Apache-2.0を維持する。

## Phase 3の追加feature

WindowsのWebView設定確認に、既存lock内の`webview2-com =0.39.1`をdesktop-shell限定のoptional直接依存として使う。Tauri/Wryのgeneral autofill設定だけではpasswordの新規保存設定を確認できないため、所有UI threadでICoreWebView2Settings4の2設定をfalseにし、両方を読み戻す。手書きCOM vtable/ブラウザー引数へ依存する代替を避ける。既存package/版は変えず、新しい推移依存も追加しない。Rust domain/engine/ReactへCOM型を出さない。

同梱manifestのMIT宣言と、crateのvcs情報が指すcommit `edc2caf886175ccaebe86078c9cfe1ae2a187328` の[公式MIT本文](https://github.com/wravery/webview2-rs/blob/edc2caf886175ccaebe86078c9cfe1ae2a187328/LICENSE)を照合した。[OSV差分照会](../verification/phase-3/webview-advisories.json)は既存のwebview2-com/sys 0.39.1の公開名/版だけ2件、2026-11-29時点で指摘0。Microsoft APIの[Settings4](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2settings4)に従い、新規password保存の抑止と、既に保存されたpasswordの候補表示は区別する。既存browser保存内容を調べたり削除したりせず、実WebView/G1と配布NOTICEの確認は残す。

WindowsのNLM/IP Helper adapterに、既存lock内の`windows =0.62.2`をWindows targetだけで直接使用する。featureはNetworkListManager/IpHelper/Ndis/WinSock/System Comに限定。手動COM vtableやshell経由のnetwork設定照会を避けるための型付きAPIであり、OS設定を書き換えない。取得済みmanifestでMIT OR Apache-2.0・MSRV 1.82を確認した。新package/既存version変更はなく、Windows compile/観測と対象test・Clippyを確認する。domain/engineへWindows型を渡さず、他OS実装は追加しない。

native transportにreqwest `=0.13.5`を直接採用し、default featureを無効化、`rustls`だけを選択する。JSONは既存serde_jsonで作り、reqwestのJSON helper/圧縮/cookie/system-proxy/http2/http3等を要求しない。Tokio `=1.54.1`へnative loopback/HTTPの`net`/`io-util`を追加。reqwestの取得済みmanifest/LICENSEでMIT OR Apache-2.0・MSRV 1.85.0を確認し、Windows toolchain 1.99.1に収まる。HTTP直前の安全制約と長いheaders待ち/本文idle/全体期限の分離が必要なため、汎用Tauri HTTP pluginを公開する代替を採らない。

[追加lock棚卸し](../verification/phase-3/transport-dependencies.json)に45件のTLS/関連packageのlicense/MSRV/同梱LICENSE名を記録。既存versionの削除/更新なし。AWS-LCのISC/Apache/MIT/BSD等の複合条件、webpki rootのCDLA-Permissive-2.0、subtleのBSD-3-Clauseを製品MITと混同しない。Android/JNIや他OS等のlock記載はWindows実行時の到達性・検証合格を意味せず、配布NOTICE全体はPhase 6で確定する。[OSV結果](../verification/phase-3/transport-advisories.json)はreqwestと追加45件の公開名/版のみ46件を照会し、2026-11-29時点の既知指摘0件。既存460件や全OSの無欠陥保証とは区別する。全packageは既存cacheからoffline解決し、Windows compileを確認した。

2026-11-29: native応答解析に既存serde_json `=1.0.154`の`raw_value`を追加。JSONの数値表現と重複keyをtyped検証まで保持し、無関係なchoiceの型不正でusageを失わないために使う。取得済みcrate manifest/LICENSEでMIT OR Apache-2.0、MSRV 1.71、featureの追加依存なしを確認。新package・lock版・native依存は増やさない。通常/GUI構成の検証結果はPhase 3記録へ残す。一般の脆弱性監査やprovider互換性の保証とは区別する。

## Phase 1製品の固定版（2026-11-28）

採用lockはリポジトリ直下のCargo.lock/package-lock.json。probe lockはコピーせず、最小のdirect dependenciesから再解決した。[機械棚卸し](../verification/phase-1/licenses.json)にRust460packageとJS lockのlicense/MSRVを記録。全項目の宣言license取得済み、全NOTICE配布適合の判定はPhase 6に残す。MIT/ApacheのORは許諾可能な枝を選び、MPL2/Unicode等の独立条件を維持する。

| 直接依存 | 固定版 | 必要性・license |
|---|---|---|
| Tauri / tauri-build | 2.12.7 / 2.7.6 | アプリshell/権限生成、MIT OR Apache-2.0。app-shell featureのみ。Tauri CLIは共通設定で自動有効化。desktop-shellは互換alias |
| SQLx / Tokio | 0.9.1 / 1.54.1 | SQLiteのみ（macros/他DBなし）/native async、MIT OR Apache-2.0 / MIT |
| Serde / serde_json | 1.0.229 / 1.0.154 | native DTOのみ、MIT OR Apache-2.0。domain/engineにSerialize依存なし |
| keyring-core / Windows store | 1.1.0 / 1.1.0 | OS storeのみ、MIT OR Apache-2.0。平文fallbackなし |
| uuid / url / zeroize | 1.29.3 / 2.5.9 / 1.9.2 | native ID生成/URL検証/秘密buffer消去、Apache-2.0 OR MIT / MIT OR Apache-2.0 / Apache-2.0 OR MIT。manifestの宣言をローカルregistryで確認 |
| sha2 | 0.10.9 | worktree保存先IDのビルド時計算とそのテスト。MIT OR Apache-2.0、既存lock内。実行時にホストsourceを参照しない |
| React / react-dom | 19.3.1 | UI、MIT |
| TypeScript / Vite | 7.0.2 / 8.4.0 | 型検査/build、Apache-2.0 / MIT |
| Tauri JS API / CLI | 2.12.0 / 2.12.2 | platform adapter/build、Apache-2.0 OR MIT |
| React types / DOM types | 19.2.14 / 19.2.3 | 開発時型、MIT |
| Prettier | 3.10.1 | UI/設定sourceの読みやすさと整形再現性、開発時のみ、MIT。runtimeには含めない |

Zustand、ZIP、汎用agent framework、追加UI test runnerは未導入。node:test+React SSRを初期確認に使用し、実操作/非同期UIの検証とは区別する。UUID/URL/OS storeの型はnativeから外へ出さない。

[OSV監査](../verification/phase-1/advisories.json)はRust460packageの公開名/版だけを照会し、glib0.18.5の既知問題、chrono/proc-macro-error保守停止通知を検出。Phase 0と同じ3packageで、Windows逆依存到達性を別途確認する。Linux native gateは閉じたまま。npm install監査は既知0、[runtime監査](../verification/phase-1/npm-runtime-audit.json)も既知0。監査時点の既知情報であり将来の安全性保証ではない。

## #130 資格情報アダプターの OS 別依存

| 対象 | 直接依存と feature | 用途と主要な推移依存 |
|---|---|---|
| Windows | `keyring-core =1.1.0`、既定 feature | OS ストアの選択を desktop の資格情報アダプター内に限定する。 |
| Windows | `windows-native-keyring-store =1.1.0`、既定 feature（`search` を含む） | 従来の Credential Manager の形式を使用する。対象の指定には明示 target と `Local` を渡す。 |
| macOS | `security-framework =3.7.0`、`security-framework-sys =2.17.0`、`core-foundation =0.10.1`、既定 feature | ユーザードメインの既定 Keychain の単一ハンドルで識別情報の取得と項目操作を行う。 |
| Linux | `secret-service =6.0.0`、既定 feature 無効、`rt-default, crypto-rust` | セッション D-Bus の Secret Service。同じ既定コレクションの検索・作成・不存在確認を公式のコレクション API で行う。 |

初回候補の `zbus-secret-service-keyring-store 2.1.0` は、固定版で既定コレクションへの作成とサービス全体の検索を組み合わせていた。独立レビューを受け、既存の `secret-service 6.0.0` にコレクション操作を統一した。ロックからラッパーを除き、残る依存の版と Windows の対象別 feature グラフは初回候補と一致する。

既定 Keychain を操作ごとに解決する `apple-native-keyring-store 1.0.3` を外し、既にロックにあった macOS 依存3件を直接使う。ストアのパスの取得には、現行のファイルベース Keychain に対応する Apple の `SecKeychainGetPath` を同一ハンドルに対して呼ぶ。これは非推奨 API であり、対象 macOS でのリンクと実機動作は G6 の残件。 [Apple の API 仕様](https://developer.apple.com/documentation/security/seckeychaingetpath(_:_:_:))

macOS の直接依存3件のライセンス表記は MIT OR Apache-2.0。Windows のターゲット依存構成は既存のものを使用する。Linux のストア経路は Rust の D-Bus セッションを使い、OpenSSL や libdbus のネイティブリンクを追加しない。資格情報アダプターが利用する `zbus 6.7.0` は [RUSTSEC-2026-0724](https://rustsec.org/advisories/RUSTSEC-2026-0724.html) と [RUSTSEC-2026-0740](https://api.osv.dev/v1/vulns/RUSTSEC-2026-0740) の修正版を含む `6.10.0` に更新した。Linux の通常シェルには、同じ指摘が出た通知用 `zbus 5.19.0` と、[RUSTSEC-2024-0429](https://rustsec.org/advisories/RUSTSEC-2024-0429.html) の対象となる GTK 系 `glib 0.18.5` が残る。対象別グラフ、ライセンス照合と G6 の残件は [#130 の検証記録](../verification/issue-130/RUN_RESULTS.md) に記録する。

## Phase 2 Windows adapter

Phase 2では既存lock内の`windows-sys = 0.61.2`をnativeの直接依存へ追加する。WindowsのCSPRNG（BCryptGenRandom）とsuspend/resume通知の登録・window subclassだけに使い、agentへOS APIを公開しない。featureはFoundation/Security_Cryptography/System_Power/UI_Shell/UI_WindowsAndMessaging。registry同梱manifestとMIT/Apache-2.0本文を照合済みで、lockのpackage集合/版は増減しない。既存のlicense棚卸しを引き継ぎ、unsafe境界・Windows実機確認をPhase 2で追加する。

一次資料: [Windows bindings 0.61.2](https://docs.rs/windows-sys/0.61.2/windows_sys/)、[suspend/resume登録](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registersuspendresumenotification)、[WM_POWERBROADCAST](https://learn.microsoft.com/en-us/windows/win32/power/wm-powerbroadcast)。通知仕様の参照と、現在の実機で通知を受信する実測は別である。Linux gateは維持する。

## Phase 3 IANA calendar adapter

Phase 3のカレンダー境界変換にはnativeだけで`jiff = 1.0.3`を直接利用する。日/月を固定秒数で扱わず、設定IANA zoneの現地日付からUTC境界へ変換するために必要。domainにはUTC整数境界だけを渡す。既存lock内の同版を使い、package集合・版は変更しない。chronoへの新規直接依存を避ける。Jiffの既定featureはstd/tz-system/tz-fat/tzdb-bundle-platform/tzdb-zoneinfo/tzdb-concatenated/perf-inlineで、Windowsには既存lockのjiff-tzdb 1.0.0が同梱される。OSのtimezone設定は変更しない。

registry同梱manifest/COPYING/LICENSE-MITとruntimeのjiff-core 1.0.2・jiff-tzdb/platform 1.0.0のMIT本文を照合し、Unlicense OR MITのMIT枝を選ぶ。MSRV1.85は製品toolchain1.99.1以内。既存[機械棚卸し](../verification/phase-1/licenses.json)にも各同版がある。公開名/版だけの[差分OSV照会](../verification/phase-3/calendar-advisories.json)は4packageで既知指摘0。これは全依存・全OSの安全保証ではなく、既存Linux gateと配布NOTICEの残件は維持する。一次資料は[Jiff 1.0.3](https://docs.rs/jiff/1.0.3/jiff/)、同版sourceのDate/ZonedDateTime/TimeZone API。UTC境界は保存し、timezone/DBの変更を既存periodへ遡及しない。時計異常・period一意性・設定変更の承認はcalendar adapterだけでは解決しない。

## Windows 観察トレイ

通常シェルのトレイ登録、アイコン、メニューと入力イベントに、固定版 Tauri 2.12.7 の `tray-icon` feature を有効化する。Windows のオフライン依存ツリーと同梱マニフェストで、`tray-icon` 0.25.1 と `muda` 0.20.0 の両方が MIT OR Apache-2.0 であることを確認した。Windows の実行時依存グラフで追加されるのは tray-icon 0.25.1 のみ。既存の `unicode-segmentation` はツールチップの文字境界に、既存の `windows-sys` は所有窓の格納案内に使用する。Cargo.lock・JS 依存・IPC 権限の変更は発生しない。診断ビルドの Rust シェルはトレイアダプターを除外し、メモリ検査版の専用 feature は `app-shell` から独立している。[検証記録](../verification/observation-tray/RUN_RESULTS.md)

## Phase 0 棚卸し

実測版・feature・MSRV/推移licenseは[V07](../verification/phase-0/V07-DEPENDENCIES.md)と[結果表](../verification/phase-0/SUMMARY.md)。OSVでglib0.18.5のunsoundness、chrono/proc-macro-errorの保守停止通知を検出。Linux nativeはADR0012のgateを閉じる。脆弱性と保守停止、lock記載と実targetの到達性を区別し、機械的に全て許容しない。MPL2/Unicode等のlicense/NOTICEを製品のMIT表記から除外しない。

npm公式auditは今回のSSR lockで既知0件。全依存/全OSの安全保証ではない。TS7.0.2/Vite8.4.0/WebdriverIO10.2.0はregistry調査候補のみ、製品組合せ未検証。Zustand/Vitest/ZIP Rust crateは必要性確認まで追加しない。製品toolchain/lockをP1で別に固定し、probe lockを無審査で流用しない。

状態: 候補の必要性・ライセンス確認計画。今回パッケージ追加/lock生成はしていない。版・推移依存・OS互換性は未検証、実装前Phase 0で固定する。MITアプリであることと依存のlicenseを混同しない。

| 候補 | 必要性 / 簡素化判断 | ライセンスの確認対象 |
|---|---|---|
| Tauri v2 / 必要最小plugins | native shell/IPC/package。採用方針、fs/http/shell汎用pluginは公開しない | MIT OR Apache-2.0を想定、採用tagで公式LICENSE再確認 |
| React / TypeScript / Vite | 観察・管理UIと型/開発build | MIT / Apache-2.0 / MIT想定、各tagとbuild依存を確認 |
| Zustand | snapshot cacheが複雑なら採用、不要ならReact state | MIT想定、採用の必要性をP1で再判定 |
| Tokio / reqwest / Serde | 非同期actor/HTTP/typed serialization | MIT / MIT OR Apache-2.0 / MIT OR Apache-2.0想定。reqwestのTLS featureとtransitiveを確認 |
| SQLite / SQLx | transaction/永続化、asyncとmigration。SQLite以外DB driverは無効 | SQLiteはpublic domain、SQLxは公式repoのMIT/Apache系licenseをtagで確認 |
| keyring-core / OS store | 秘密のOS保存。現行APIはstore単位の構成を検証 | 各crateのLICENSE/feature/OS native依存を個別確認 |
| UUID / RNG / timezone / ZIP / SHA / Markdown renderer | ID/決定的抽選/補充境界/可搬形式/破損検知/安全表示 | 具体crate/package未選定。安全性とlicense両方が決まるまで採用しない |
| Vitest / Testing Library / wiremock | UI/adapterの課金なし検証 | 各packageのMIT/Apache等を採用tagで確認 |
| WebdriverIO / @wdio/tauri-service | native E2E候補、productionにtest bridgeを入れない | 採用版・関連plugin/license・追加native依存をP0で調査 |

2026-11-28参照: [SQLiteのpublic domain説明](https://www.sqlite.org/copyright.html)、[SQLx公式リポジトリ](https://github.com/transact-rs/sqlx)、[keyring公式API](https://docs.rs/keyring/latest/keyring/)。上表の「想定」は採用版の法務確認完了を意味しない。SQLxの参照先移転とkeyring構成変更もあるため、古い依存表をそのまま固定しない。

採用PRに名前/厳密version/feature/公式URL/license SPDX/必要性/代替/ネイティブ依存/脆弱性所見を記録。実行時不要なdefault featureを無効化し、SQLiteのみ・TLS検証必須・OS storeのみなどに限定する。Cargo.lockとJS lockをcommitし、CIはlocked/frozenで解決する。フォント/アイコン/サンプル/installer同梱runtimeもlicense対象。

MIT/Apache等の通知義務を満たし、unknown/license不明や配布条件に衝突する依存は保留する。license文字列だけで判断せずLICENSE/NOTICEを確認。cargo audit/denyとJS監査を候補とし、脆弱性の影響・対策・期限を記録。無関係な大量更新を混ぜない。SBOMとTHIRD_PARTY_NOTICESをreleaseへ添付し、CI Actionsもcommit SHAで固定する。採用版の監査が未完了ならリリースしない。

## 今回の一次資料調査と移植性の扱い

2026-11-28に下記公式LICENSE/manifest/API資料を参照した。採用版を固定した依存監査ではなく、採用時は厳密tag/feature/transitiveを再照合する。依存更新を今回インストール/実行してはいない。

| 候補 | 一次資料で確認した範囲 | 残件 |
|---|---|---|
| React | [公式LICENSE](https://github.com/facebook/react/blob/main/LICENSE): MIT | 採用tag/推移依存 |
| TypeScript | [公式LICENSE](https://github.com/microsoft/TypeScript/blob/main/LICENSE.txt): Apache-2.0 | toolchain整合 |
| Vite / Zustand | [Vite LICENSE](https://github.com/vitejs/vite/blob/main/LICENSE) / [Zustand LICENSE](https://github.com/pmndrs/zustand/blob/main/LICENSE): MIT | build/Node互換、Zustand必要性 |
| Tokio / reqwest / Serde | [Tokio manifest](https://github.com/tokio-rs/tokio/blob/master/tokio/Cargo.toml): MIT、[reqwest manifest](https://github.com/seanmonstar/reqwest/blob/master/Cargo.toml)/[Serde manifest](https://github.com/serde-rs/serde/blob/master/serde/Cargo.toml): MIT OR Apache-2.0 | TLS/RNG/native featureを含む採用版の検証 |
| Tauri | [公式crate資料](https://docs.rs/crate/tauri/latest)のlicense節と対応構成を確認 | codeとlogoの条件は別。採用tag/plugin/native runtimeのlicense/最小OS/CPU |
| keyring-core | [公式manifest](https://github.com/open-source-cooperative/keyring-core/blob/main/Cargo.toml): MIT OR Apache-2.0、[公式資料](https://docs.rs/crate/keyring-core/latest)のstore構成 | mock/sampleのファイル保管はproduction不可。OS store別crateを検証 |
| Testing Library / wiremock | [React Testing Library LICENSE](https://github.com/testing-library/react-testing-library/blob/main/LICENSE): MIT、[wiremock manifest](https://github.com/LukeMathWalker/wiremock-rs/blob/main/Cargo.toml): MIT/Apache-2.0 | test用native依存/対象版を確認 |
| Vitest / E2E service / codec等未選定依存 | 一部LICENSE取得失敗または未選定のため未確認を維持 | P0 V07でsource/tag/licenseを確定、推測で採用しない |

Tokio/reqwest/SQLx/OS storeはnative adapter/driverへ閉じ込める。domain/engine公開型とReact featuresへ依存を漏らさない。全依存のWASM互換を要求せず、WASM/Worker/IndexedDB/Fetch/Storage Provider用packageはMVPへ導入しない。将来の再利用判断はNFR01の依存境界とF01〜F06から行う。

文書検証の追加依存はGitHub公式 actions/checkout（MIT）だけ。v6参照をAPIで確認したcommit `d23441a48e516b6c34aea4fa41551a30e30af803` に固定。検証scriptはPython標準ライブラリのみでネットワーク/実APIを使わない。アプリ依存の採用ではない。


## 2026-12-01 ローカル画像の検証

png=0.18.1とbase64=0.22.1をdesktop adapterの直接依存に追加。両版とも既存Cargo.lockの推移依存として固定済みで、新しい版/JS依存は追加しない。pngは画素・容量制限下の実デコードとメタデータを除いた再符号化、base64はdata URLの安全なdecode/encodeのために使用する。独自codec/独自base64解析を避ける。ローカルregistryの各版Cargo.tomlとLICENSE-MITを確認し、いずれもMIT OR Apache-2.0。MIT通知の同梱義務は既存の配布方針に従う。汎用画像編集/ネット画像取得/モデル画像入力は実装しない。PNG/JPEGの入口変換はWebView標準codec/canvas、nativeは小さなPNGだけを受け取る。


2026-12-01 IMP-041: 既存lockのpin-project-lite=0.2.18をdesktopの直接依存として使用。ローカルregistryのCargo.toml（MSRV1.37 / Apache-2.0 OR MIT）とLICENSE-MITを確認。単一Futureの安全なpin射影に必要で、手書きunsafe・disabled時の追加heap allocationを避ける。新package/version/OS依存は追加しない。

2026-12-02 C4: 既存windows-sys=0.61.2のWin32_UI_Controls_Dialogs featureを追加。通常版CSVのOS保存先選択だけに使用し、rendererの任意path受付や新dialog pluginを避ける。固定版registryのAPI宣言・manifestとMIT OR Apache-2.0を確認した。新package/versionなし。集計stream/CSVは標準機能と既存SQLxを用い、futures/CSV packageは追加しない。
