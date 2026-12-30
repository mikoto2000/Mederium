# #130 OS 資格情報アダプターの実装・検証

基点は公開 main `67877adfd1f2ebe38054b60f57ea46167054dd9e`。対象は [Issue #130](https://github.com/mikoto2000/Mederium/issues/130)、[IMP-077](../../product/IMPROVEMENT_BACKLOG.md#imp-077)、R09／AC09、NFR01／AC14。通常シェルの macOS・Linux 対応は G6 未達。

初回候補は `7b37e3492b5b70de2b1c6f3ca8ee0207bb6252f7`。修正候補のブランチは `codex/issue-130-os-credential-adapters`。初回候補の独立レビューでは Linux の書き込み先と検索範囲の不一致が必須修正だった。候補 `14340de5ebc71ac3d1edba44cc1fd351dc211b40` の独立再レビューでは一操作内の範囲が確認され、再起動をまたぐ既定ストア変更時の削除確認が必須修正になった。世代別ストア識別情報を追加した `0669dee90d9e8b997683511a2fe1e74d0e74b488` は、アダプターの限定先行統合について独立レビューで GO 判定を得た。

利用者はアダプター部分の先行 PR・マージと、Issue #130 を開いたままにする方針を承認した。この差分は push・PR 前の再確認に渡すためのローカル候補。公開 `main` は上記基点と一致し、公開側の移行は `0073` まで。#130 の `0074` を維持する。#301 も別候補で `0074` を使用するため、両候補の統合では先に `main` に入った番号を維持し、後続だけ改番する。公開側の版と番号が確定した時点で合成 DB の `0073 → 0075` と公開済み `0074 → 0075` をそれぞれ検証する。

先行統合準備の差分はこの検証記録と改善台帳の2文書。再検証では Windows 資格情報合成 34 件（実ストア試験 2 件は ignored）、WSL Linux 合成 39 件、既存の移行回帰 2 件、Windows 起動構成 4 件、UI 76 件、台帳 12 件が合格した。合成 `0073 → 0074`、Windows 通常入口と macOS アダプターの型検査、UI ビルド、文書・製品構成検査、書式検査も合格した。ローカル証跡は `.workflow-state/issue-130-evidence/integration-prep-*.txt`。実ユーザーのデータ・資格情報、実 OS ストア、実 LLM は使用していない。

## 差分

- `Generation2CredentialVault` の内部で OS ごとにストアを選び、エントリーの所属先を引数で明示する。Windows は従来と同じ `Store::new`、Generic Credential の明示 target、`Local`、`set_password`／`get_password` の UTF-16LE を使用する。実験・評価 CLI の接尾辞と各ビルドの名前空間定義は従来のものを使用する。
- macOS はユーザードメインの既定ログイン Keychain、Linux はセッションの Secret Service の既定コレクションを使う。service はビルドの名前空間、account／username は `<接続ID>.<世代>`。Linux は操作ごとに一度だけ既定コレクションを解決し、そのコレクションに検索と作成を限定する。検索結果の項目パスがコレクション直下にあることを確認してから取得・更新・削除する。検索の前後にロックを確認し、削除後も同じコレクションの検索で不存在を確認する。
- macOS と Linux の世代は、保存前に既定ストアのパスと、そのストア内のアプリ所有の非秘密マーカーから計算した識別値に結び付ける。`resources_0074.sql` はこの識別値と削除確認を操作台帳に関連付ける。既定先を切り替えた後の別ストアの空検索で、元ストアにあるキーの削除を確定しない。
- OS のロック、拒否、未提供、失敗や重複候補は固定の `CredentialUnavailable` に変換する。既存の画面に OS ストアとアクセス許可の確認先を追加した。既存の未登録判定、世代付き更新と明示再試行、送信承認、set-only IPC を使用する。
- 通常シェルの非 Windows `compile_error!` と Windows x64／WebView2 の秘密入力保護の読戻し条件を適用する。

対象外は既存の資格情報の読出し・列挙・移行、実 LLM、有料 API、Tauri プラグイン、メモリ保持モード、Web／同期、実験ワーカーや評価 CLI の移植、#301。実行した試験は合成データまたは Fake を使用した。実ユーザーの資格情報、DB、キーにアクセスした試験は 0 件。実 LLM 送信は 0 件。

## 受入結果

| 条件 | 合否と残りの確認 |
|---|---|
| OS 固有の依存・初期化・エラーを資格情報アダプター内に隔離 | 合格。3 対象のロック済み feature グラフと資格情報アダプターの型検査で確認。上位の操作と送信は共通インターフェースを使用する。 |
| Windows 互換・回帰 | 合成検証合格。ストアの in-memory descriptor で明示 target と `Local` を確認。名前空間と更新・削除の失敗／明示再試行を既存の Fake で確認。隔離した実 Credential Manager で基準版が保存した値の別プロセスからの取得・削除は未確認。 |
| macOS・Linux で接続先別 CRUD・再起動後の永続性 | 実機未確認。macOS Apple Silicon の Keychain、Ubuntu LTS x64 のデスクトップ Secret Service で、所有する 2 接続のダミー登録、再起動後の取得、新世代への更新、削除、再起動後の不存在を確認する。Linux ではデスクトップ再ログイン後も確認する。 |
| コレクション分離と、正常な未登録／ロック／拒否／未提供の区別 | 修正候補は合成検証で確認。同属性の別コレクションの項目に触れず、同じ既定コレクションの確定した不存在だけを削除成功とする。対象外の項目パス、重複、アクセス・検索・確認エラーは失敗。正規 OS プロンプトとロック／拒否時の応答および永続状態は実機未確認。 |
| 再起動後の世代と保存先の照合 | 合成検証合格。専用の合成 DB と Fake で、既定先変更時の取得・削除失敗、元キーの保全、更新後の `CleanupPending`、確認済み世代を再削除せずに残りの清掃が完了することを確認した。実 OS 上での既定先変更と再起動は未確認。 |
| 送信承認、set-only、SQLite・ログ・ZIP・UI 返却値への混入防止 | 合成回帰と差分レビューに合格。未承認、資格情報のリビジョン不一致、取得失敗では送信を閉じる。実 WebView／実 OS の全経路は未確認。 |
| 依存の版・feature・ライセンス、Linux の既知問題、G6 | 固定版・対象グラフ・対象依存のライセンスの照合は合格。Linux 通常シェルの依存指摘と、各 OS の実ストア、実 WebView、署名・配布・sleep/wake の証拠が残り、G6 は未達。 |

## セキュリティと依存関係

- OS 標準の利用者セッションと認証プロンプトを使う。アクセス失敗を返して送信を閉じる。秘密・生 OS エラーの再表示経路、平文保存、メモリ保存への代替経路の追加がないことを差分レビューで確認した。SQLite には移行 `0074` で `credential_store_bindings` を追加し、操作 ID、非秘密のストア識別値、世代の削除確認だけを保持する。API キー、ストアの生パス、マーカー本体は格納しない。ZIP 形式、Tauri の権限・IPC、上位の送信サービスは既存の契約を適用する。
- 依存の採用理由、固定版と feature は [依存方針](../../development/DEPENDENCY_POLICY.md#130-資格情報アダプターの-os-別依存)。公開基点からのロック追加は 22 版、置換した旧版は 3 件。初回候補から `zbus-secret-service-keyring-store 2.1.0` と `apple-native-keyring-store 1.0.3` を除いた。既存の `secret-service 6.0.0` と macOS の既存の Security.framework バインディングを直接使い、今回の修正で新しい解決版は加えていない。配布時の全体 SBOM と NOTICE は G6 の残件。
- 初回候補の 2026-12-31 の対象限定 OSV 照会は新規・関連版 31 件（比較用の旧版と、修正時に削除したラッパーを含む）。資格情報の `zbus` は `6.7.0` から `6.10.0` に更新し、対象の 2 件を再照会した。修正候補も同じ解決版を使う。`tauri-plugin-notification` が Linux 通常シェルで使う `zbus 5.19.0` は別経路で同じ 2 件の指摘が残る。 [RUSTSEC-2026-0724](https://rustsec.org/advisories/RUSTSEC-2026-0724.html) · [RUSTSEC-2026-0740](https://api.osv.dev/v1/vulns/RUSTSEC-2026-0740)
- Linux 通常シェルの `cargo tree -i glib@0.18.5 --features app-shell` で、`glib 0.18.5` への GTK／WebKitGTK／トレイ経路を確認した。資格情報アダプターだけの依存グラフには現れない。RustSec の修正版は 0.20 以上。既存の GTK 系スタックに対して上流の修正または検証済みの対処が必要で、製品の Linux ゲートは閉じたまま。 [RUSTSEC-2024-0429](https://rustsec.org/advisories/RUSTSEC-2024-0429.html)

## 初回候補の実行結果とローカル証跡

証跡は専用 worktree 内の `.workflow-state/issue-130-evidence/` に保存した。実鍵、キーのハッシュ、生の OS ストア応答は含めていない。

| 実行 | 結果 | 証跡 |
|---|---|---|
| Windows `cargo test --offline --locked -p mederium-desktop --lib credential -- --test-threads=1` | 30 合格、失敗 0、実ストア用 2 ignored | `windows-credential-tests.txt` |
| Windows 通常入口 `cargo check --offline --locked -p mederium-desktop --bin mederium --features app-shell,custom-protocol` | 合格 | `windows-product-check.txt` |
| Windows `python -B scripts/test_tauri_startup.py` | 起動構成とビルドスクリプトの回帰 4 件合格 | `windows-startup-contract.txt` |
| Linux x64（WSL Ubuntu 24.04）`cargo test --locked -p mederium-desktop --lib credential -- --test-threads=1` | 30 合格、失敗 0。通常のライブラリを Rust 1.99.1 でビルドして合成データで検証。既存の `runtime.rs` のテスト用 import 警告 2 件 | `linux-credential-tests.txt` |
| macOS Apple Silicon、Linux x64 のアダプター `cargo check --tests` | 合格。Windows 上の小さな確認用 crate から実際の `credentials.rs` と domain をビルドし、ロック済みの対象依存で型検査 | `check-aarch64-apple-darwin.txt`、`check-x86_64-unknown-linux-gnu.txt` |
| `npm test`、`npm run build` | 76 合格、失敗 0、通常フロントエンドのビルド合格 | `ui-tests.txt`、`ui-build.txt` |
| 対象別 `cargo tree --locked --offline -e features` と逆依存 | 3 対象で解決。Windows では zbus 更新前後で feature グラフの差分なし | `tree-*.txt`、`linux-glib-inverse.txt`、`linux-notification-zbus.txt` |
| 対象版のライセンスと OSV | 上記の既知の指摘を記録 | `added-rust-licenses.json`、`osv-targeted.json` |
| 文書検査、製品構成検査、台帳の回帰、変更行の書式検査 | 合格。台帳の回帰 12 件 | `python scripts/check_docs.py`、`python scripts/check_product.py`、`python -B -m unittest discover -s scripts -p test_backlog_contract.py -v`、`cargo fmt --all --check`、変更した UI の Prettier 検査、`git diff --check` |

追加の削除テストが存在しない処理を呼ぶ段階で Red を確認した。実装後は確定した欠落、確認失敗および OS エラーを別々に検証した。Windows の初回ビルドで起きた MSVC のサンドボックス内ファイルアクセス失敗は、承認済みの隔離出力先で再実行して解消した。

## 一操作内のコレクション分離を修正した候補の再検証

初回候補 `7b37e349` の独立レビューでは Windows アダプター合成 6 件、起動構成 3 件、台帳 12 件、文書・製品構成検査、macOS／Linux のアダプター型検査に合格した。独立環境での Windows ライブラリ全体と起動構成の残り 1 件は MSVC のアクセスエラー、Linux の再実行は WSL のアクセス拒否、UI の再実行は npm の `EPERM` で止まった。独立レビューは初回候補の実装側の証跡を照合した。

修正候補では、既定コレクションを操作ごとに一度解決し、`Collection.SearchItems` と `Collection.CreateItem` を使用する。別コレクションの項目パスが返った場合も項目操作を始める前に拒否する。同属性の項目が別コレクションだけにある場合、対象コレクションで確認した不存在に基づいて再削除を成功とする。ロックや許可の取得は OS の手順に従う。 [Collection API](https://specifications.freedesktop.org/secret-service/latest/org.freedesktop.Secret.Collection.html) · [オブジェクトパス](https://specifications.freedesktop.org/secret-service/latest/object-paths.html)

| 修正候補の実行 | 結果 | ローカル証跡 |
|---|---|---|
| Linux 合成回帰の Red | Linux 対象で新しいコレクション操作の実装が存在しないことによるコンパイル失敗を確認 | `collection-review-red.txt` |
| 初回 Linux 合成回帰 | 34 件合格、1 件失敗。削除後の再検索で対象内に項目が残る場合に項目のロック状態まで照会していたため、再検索は存在の確認に限定した | `collection-review-linux-first-test.txt` |
| Linux x64（WSL Ubuntu 24.04）`cargo test --offline --locked -p mederium-desktop --lib credential -- --test-threads=1` | 35 件合格（追加 8 件）、失敗 0。実コレクションの代わりに Fake で検証。既存の `runtime.rs` のテスト用 import 警告 2 件 | `collection-review-linux-tests.txt` |
| Windows `cargo test --offline --locked -p mederium-desktop --lib credential -- --test-threads=1` | 30 件合格、失敗 0、実ストア用 2 ignored | `collection-review-windows-tests.txt` |
| Windows 通常入口の `cargo check` と起動構成回帰 | 通常入口の型検査と起動構成 4 件に合格。通常シェル・WebView の製品ゲートに差分なし | `collection-review-windows-product.txt`、`collection-review-windows-startup.txt` |
| macOS Apple Silicon と Linux x64 のアダプター `cargo check --tests` | 両対象が合格。Linux の依存は `secret-service 6.0.0` と `zbus 6.10.0` を使用 | `collection-review-aarch64-apple-darwin.txt`、`collection-review-x86_64-unknown-linux-gnu.txt`、`collection-review-zbus.txt` |
| `npm test` と `npm run build` | 76 件合格、失敗 0、通常フロントエンドのビルド合格 | `collection-review-ui-tests.txt`、`collection-review-ui-build.txt` |
| ロック済みの対象別 feature グラフ | 3 対象で解決。Windows は初回候補のグラフと一致。ロックから外した依存は Linux 用のラッパー 1 件 | `collection-review-tree-*.txt` |
| 文書・製品構成・台帳検査 | 文書と製品構成に合格、台帳の回帰 12 件合格 | `check_docs.py`、`check_product.py`、`test_backlog_contract.py` |

上の再実行は候補 `14340de5` の実装側の検証結果。実 OS ストア、実ユーザーの資格情報・DB・キー、実 LLM へのアクセスは 0 件。

## 世代別ストアの永続照合

保存に先立って、世代の操作意図と未書込み状態をローカル DB に確定する。既定ストアで名前空間専用の非秘密 UUID マーカーを確認または作成し、OS が返す実ストアパスとマーカーの識別値を世代に記録してからキーを書く。マーカーは同じストアの後続世代や欠落確認に使う。SQLite は識別値と削除確認だけを保持する。Windows ではこのマーカーも識別値も作成しない。

読出しと削除では、現在の既定ストアを保存済み識別値と照合する。異なる既定先、マーカーの消失、照合不能、ストア識別情報を持たない旧 macOS／Linux 世代で失敗したとき、ストアを横断探索せず、旧世代を清掃済みとして扱わない。正常な削除は同一ストアで不存在を確認して記録する。別の世代で失敗したときも確認済みの世代は再試行で飛ばす。事前に書込みが始まらなかった世代だけは OS 操作不要として扱う。

macOS ではユーザードメインの既定 Keychain の同じハンドルを検査と操作に使う。使用するパス取得 API は既存の legacy Keychain に対応する非推奨 API であり、Windows ホストからの型検査は実機リンクや認証を代替しない。識別情報は正規 OS が報告するストアと、アプリのマーカーを前提とする。 [Apple の API 仕様](https://developer.apple.com/documentation/security/seckeychaingetpath(_:_:_:))

### 永続照合の合成検証

| 実行 | 結果 | ローカル証跡 |
|---|---|---|
| Windows `cargo test --offline --locked -p mederium-desktop --lib credential -- --test-threads=1` | 34 件合格、失敗 0、実ストア用 2 ignored | `store-binding-windows-tests.txt` |
| Linux x64（WSL Ubuntu 24.04）で同じ合成回帰 | 39 件合格、失敗 0。Linux の既存テスト用 import 警告 2 件 | `store-binding-linux-tests.txt` |
| 資格情報の保存先変更・再起動・旧データの合成テスト | 両環境で合格。アプリと同じローカル DB を専用ディレクトリで閉じて再度開き、OS ストアの代わりに Fake を使った | 上記の Rust ログ |
| スキーマ 73 の合成 Windows 状態への 74 適用と、既存の移行回帰 | 73 からの適用で既存の世代・状態・操作票を保持し、ストアの照合情報を捏造しないことを確認。既存の移行回帰 2 件合格 | `store-binding-schema-73.txt`、`store-binding-migration-tests.txt` |
| Windows 通常入口の型検査、起動構成回帰、対象別依存 | 通常入口合格、起動構成 4 件合格。Windows の feature グラフは `14340de5` と一致。非 Windows の通常シェル、WebView、UI に差分なし | `store-binding-windows-product.txt`、`store-binding-windows-startup.txt`、`store-binding-tree-*.txt` |
| macOS Apple Silicon と Linux x64 のアダプター型検査 | 両対象で合格。通常シェルや実ストアは起動していない | `store-binding-aarch64-apple-darwin.txt`、`store-binding-x86_64-unknown-linux-gnu.txt` |
| 文書・製品構成・台帳検査 | 文書と製品構成に合格。台帳回帰 12 件合格 | `check_docs.py`、`check_product.py`、`test_backlog_contract.py` |

再起動テストの追加時に、保存先照合を扱うトレイトが未実装だったため Windows コンパイルで Red を確認した。実行はすべて合成データ・Fake を使い、実ユーザーのストア、資格情報、DB、キー、実 LLM にアクセスしていない。先行統合の範囲はアダプター部分。実 OS ストアでの認証・永続性、Windows の実ストア互換、macOS の実機リンク、実 WebView の秘密入力保護は未確認。Linux 通常シェルの `glib 0.18.5` と通知経路の `zbus 5.19.0` の指摘は G6 の残件。通常シェルの OS 制限と WebView の秘密入力ゲートを適用し、G6 は未達とする。

G6 の実機検証では、専用 OS ユーザーまたは隔離デスクトップセッション、所有ダミー、専用 DB と WebView プロファイルを用いる。OS／CPU／WebView／ストアの版、成果物の digest、署名・更新状態、合否・cleanup を記録する。試験では初回の未登録、正常な削除、OS のロック・拒否・未提供、異なるビルドと接続世代、承認と経路不一致、WebView の自動入力と保存、IPC・DB／WAL・ZIP・ログの漏洩境界を判定する。 [G6 と配布条件](../../adr/0012-phase-zero-evidence-and-gates.md) · [Windows の隔離検証入口](../../../verification/product-secret-boundary/README.md)
