# Issue #277 同梱ワールドセットの実装と検証

2026-12-28 JST。対象は [Issue #277](https://github.com/mikoto2000/Mederium/issues/277)。基点は `origin/main` の `6b6c9452203c7f7c651f34415ed8c06ac0ff4d52`（PR #263 を含む）。専用ブランチは `codex/issue-277-experience`。最終検証対象は `c7db6d6c3d39663e6d562f75ebfa7c4dfe6e25cf`（tree `452c4726c6557c6088364c4dc11b35cefd7c7dd6`）。Playwright 実行時の HEAD は `d389439d2b580c1e86b1121a74aa81794b7a59ee`。以後の差分は Rust の試験と本記録。Native の関連試験は `41c5dc9415722c9de27d0faf9e01425313551b2c` と同一のコードを検証した。

## 利用手順

1. 初回は「観察をはじめる準備」の「サンプルワールドを選ぶ」を開く。既存の世界がある場合は観察を停止し、「箱庭」の同じボタンを使う。
2. 「雨窓の休憩室」か「灯籠坂の見回り」の概要、初期表示場、各場の住人を確認する。それぞれ2場・3住人。選んだセットの内容を確認し、必要に応じて世界名を入力して「新しい世界として追加する」。
3. 「追加した世界名を開く」ボタンを押してその世界へ切り替える。初回案内から開いた場合は準備画面に戻る。追加確定までなら、一覧へ戻るかダイアログを閉じて取り消せる。同じセットを再選択すると、取り込み済みの世界を開くか「別の世界として追加する」を選べる。
4. 接続先とモデル、世界トークン予算、必要な評価を準備し、住人を招待してから観察を明示的に開始する。取り込んだ住人には初期配置があり、モデル未設定・持続力未評価・記憶容量暫定・未参加から始まる。
5. 自分で本文を編集してから登録する場合は従来の「サンプルを確認」を使う。外部 ZIP は停止中の「ワールドセットを取り込む」から選ぶ。

## 受入条件別の証拠

関係する既存の条件は NFR02／AC15・46・74、R48／AC146〜148。#277の正式な新規要件・受入番号は統合時に確定する。

| #277 の条件 | このブランチの結果 |
|---|---|
| 1. 複数から選択し独立の新世界を追加 | 合格。2つの入口を合成 Chrome で操作し、追加と明示切替を分けることを確認。隔離 SQLite で両セットの新規ID・全配置・初期表示場、取消、応答喪失後の受入記録の再取得、明示複製、再起動後の永続化を照合。二重確定と強制終了は v1 共通試験でも確認。 |
| 2. 配布可能な独自素材 | 合格。世界2・場4・住人6の独自テキストと共通カタログを確認。[素材の来歴とMIT条件](../../../examples/world-sets/README.md) を記録。固定IDのv1検査に両セットが通り、場・住人と本文の対応、画像や評価済み特性の非含有を確認。 |
| 3. 準備と明示開始、既存世界の保持 | 合成環境で合格。設定済みの世界に追加し、元の選択、定義、配置、設定、履歴・記憶・利用量・モデルを照合。新世界の予算と住人のモデルは未設定、住人は未参加。停止中のFakeワイヤ呼出し0、追加精算0。ブラウザーで追加直後に開始せず、明示切替後に初回準備へ戻ること、既存の評価・招待・明示開始の回帰を確認。 |
| 4. 既存取込・初期設定の回帰と利用手順 | 合成環境で合格。Nativeで外部v1 ZIPの書出し・再取込、制限、期限、保存元の保全を確認。Chromeで外部ZIPと住人定義v1、従来の編集可能なサンプル、モデル設定と準備の合成回帰が成功。Windows OS ダイアログと稼働中アプリでの操作は未実施。 |

## 検査結果

- Red は `npm test` でサンプル取込の引数 `sampleId` が欠けることを確認。Green は `npm test` の70件。 `npm run build`、`npm run format:check`、`cargo +1.99.1 fmt --all -- --check`、製品境界・文書・差分検査も成功。
- Native の関連試験は12件成功、専用子プロセス用の1件を既定除外。最初の実行で再起動後のテストに型エラーがあり、ドライバーをローカル変数に受けて修正した。制限付き実行では Windows の一時ファイル公開で既存の2ケースが失敗し、専用F:下の一時保存先を指定した許可済み環境で再検証して成功した。
- Playwright 1.66.1 とヘッドレス Chrome 159.0.8154.113 の合成試験41件が成功（48.8秒）。依存は同じバージョンの既存ローカルコピーから専用worktreeへ配置。初回は制限付き実行でローカルサーバーへのアクセスが拒否され、自動割当の IPv4 ループバックと隔離ブラウザープロファイルを使い、許可済み環境で再検証した。
- Tauri モックの `application::tests` は最終版で8件成功、対話式WebView2の2件を既定除外。固定IDのプレビュー、未知IDの拒否、プレビュー取消を実際のコマンド登録から確認した。全シェル試験の初回は511件成功・37件除外・1件失敗だった。失敗したIPC試験は一時停止で始まるメモリDBを使用しており、明示停止とスナップショット更新を追加して再実行した。Rust 1.99.1 の増分コンパイル内部エラーで再ビルドが停止したため、再実行時だけ `CARGO_INCREMENTAL=0` を使用した。
- 通常の Rust ワークスペース回帰は764件成功、34件は既定除外。Tauri 起動回帰は4件成功。シェル全体は試験修正前の1回と、修正後の対象IPCの再実行を記録した。
- Windows実GUI、他OS、独立レビューと統合後の検証は未実施。#279と#281の統合後に共通導線を合成データで再検証する。

## ローカル証跡

専用worktreeの `target/issue-277-evidence` に実行ログを保持している。

| ログ | SHA-256 |
|---|---|
| `native-world-set-final.log` | `485f5d2ce6e741efc9a32f5641e28f5f97c9c920179642e797aba04eac8a7952` |
| `playwright-loopback.log` | `dc6db93c625c849b49600e8f5adc9d510e42960507043f5a930834c3cb70927f` |
| `tauri-ipc-nonincremental.log` | `0081657bbc5457930331739a826f9b1836e8f175583254981d0bcc649639e54c` |
| `npm-test.log` | `b582b1a11b761ebbdcd61a0f4bd60800935bc8dc9cc4816f305fd46903091c67` |
| `workspace-regression.log` | `9e796e1349887bbfb1b640a9363078cbc61e8e4d7f5c8c252fc3da236c4f7c90` |
| `tauri-startup.log` | `47518c9bf80bd630b9cbc00216b22ad4a7d7ad7d13784a7d9606de894b9395f5` |

## 境界レビュー

Nativeは固定IDをコンパイル済みの本文に対応付け、`encode` と `decode` で検査した定義を既存の受付に渡す。IPCからファイルパス・URL・定義本文を受け取る処理はない。通常の停止・操作世代・プレビュー期限・受入記録の境界を通り、SQLiteで一括確定する。カタログには表示名・配置・紹介文があり、資格情報、利用者データ、接続先、モデル、履歴、記憶は含まれない。追加依存、SQLite移行、Tauriコマンドや権限の追加はない。実LLM、ネットワークAPI、利用者のDB・認証情報の使用は0件。

## 再実行手順

同じ専用worktreeでローカル依存を準備する。ログ、一時SQLite、ビルド成果物とPlaywright補助スクリプトは `target/issue-277-evidence` に保持した。Cargoは4ジョブ、通常試験は2スレッド、Tauriのモック試験は標準ワークフローと同じ1スレッドで実行した。

```powershell
$env:CARGO_BUILD_JOBS = "4"
$env:CARGO_TARGET_DIR = Join-Path $PWD "target"
$env:RUST_MIN_STACK = "33554432"
$env:TEMP = (New-Item -ItemType Directory -Force -Path "target/issue-277-evidence/temp-native").FullName
$env:TMP = $env:TEMP
cargo +1.99.1 test --offline --locked -p mederium-desktop --lib world_set -- --test-threads=2
npm test
npm run build
node target/issue-277-evidence/playwright.ephemeral.mjs world-set-samples.spec.mjs resource-app.spec.mjs
$env:CARGO_INCREMENTAL = "0"
cargo +1.99.1 test --offline --locked -p mederium-desktop --lib --features desktop-shell,custom-protocol,tauri/test application::tests -- --test-threads=1
Remove-Item Env:CARGO_INCREMENTAL
cargo +1.99.1 test --offline --locked --workspace -- --test-threads=2
python scripts/test_tauri_startup.py
```

今回のPlaywright補助スクリプトは、IPv4ループバックの自動割当ポートを使用する。Windows実GUIの追加確認では `cargo +1.99.1 run --locked -p mederium-desktop --features desktop-shell,custom-protocol` で、[worktree専用の保存先](../DEVELOPMENT_STORAGE.md)を用いる。初回追加、明示切替と準備画面への復帰、別サンプルの追加、既存世界への復帰、再起動、外部ZIPと住人v1の回帰を行う。登録済みの接続先・モデルがある場合も、新世界ではモデルが未設定であることを隔離DBで照合する。設定・評価・招待・開始の呼出し境界はFakeで確認する。 [標準製品ワークフロー](../../../.github/workflows/product.yml)
