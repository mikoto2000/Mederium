# 依存関係の方針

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
