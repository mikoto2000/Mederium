# Phase 0 の隔離検証

2026-11-28 の依頼で許可された使い捨て probe。製品実装、製品用 Cargo/npm workspace、migration ではない。製品へのコピー採用は禁止し、必要な契約を各フェーズの TDD で再実装する。

| 場所 | 用途 | 通信・副作用 |
|---|---|---|
| logic | 会計・状態・記憶・ZIP の小さなモデル | 一時 SQLite、テスト終了時削除 |
| native | SQLx/reqwest/Windows keyring の実ライブラリ | loopback のみ、専用ダミー資格情報を登録・削除 |
| tauri-security | 非表示の最小 WebView と自己検査 | IPC/CSP、専用プロファイル。25秒 watchdog。配布不可 |
| boundaries | 3 Crate の最小契約 | I/O なし。製品 workspace と独立 |
| ui-contract | React service/Markdown renderer | SSR、実ブラウザー/E2E とは別 |
| measure.py | 合成日本語入力のサイズ | token 数や品質の実測ではない |
| inventory.py / licenses.json | lock 依存の license/MSRV 棚卸し | 読取のみ、他 OS 分を含む |
| audit_osv.py / advisories.json | 公開依存名と版の明示監査 | OSV へ通信。通常テストから呼ばない |
| model-profiles.json | 同梱候補 | Mock/Doc の区別、全て製品利用は無効 |

再現手順（リポジトリ root、PowerShell または同等 shell）:

```text
python -m unittest discover -s verification/phase-0/logic -v
cargo test --manifest-path verification/phase-0/boundaries/Cargo.toml --locked
cargo test --manifest-path verification/phase-0/native/Cargo.toml --locked
cargo build --manifest-path verification/phase-0/tauri-security/Cargo.toml --locked
verification/phase-0/tauri-security/target/debug/mederium-phase0-webview-probe.exe
npm ci --ignore-scripts --prefix verification/phase-0/ui-contract --registry https://registry.npmjs.org
npm test --prefix verification/phase-0/ui-contract
python verification/phase-0/measure.py
python scripts/check_docs.py
git diff --check
```

native の実 OS/loopback 試験には権限が必要。失敗時に実サービスへ切り替えない。Windows のみ Credential Manager を実行する。Linux/macOS の資格情報動作はこの probe に実装していない。

Rust/JS の lock を保持。target/node_modules/gen/cache、DB、OS 固有ログは除外する。ダミー値は本物のキーではない。登録内容をログ出力しない。現在のプロジェクトに製品ビルドは存在せず、report 等の検証 bridge はこの階層だけに置く。将来の製品へ組み込まない。

結果・制限は [検証索引](../../docs/verification/phase-0/README.md) を参照。
