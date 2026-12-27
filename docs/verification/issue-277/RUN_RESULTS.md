# Issue #277 同梱ワールドセットの実装と検証

2026-12-28 JST。対象は [Issue #277](https://github.com/mikoto2000/Mederium/issues/277)。基点は `origin/main` の `6b6c9452203c7f7c651f34415ed8c06ac0ff4d52`（PR #263 を含む）。専用ブランチは `codex/issue-277-experience`。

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
| 1. 複数から選択し独立の新世界を追加 | UIの静的描画とIPC引数を検証済み。追加前にIPCを送らず、選択した固定IDだけを既存の取込コマンドへ渡す。空の保存先、既存世界からの追加、取消、受入応答の再取得、明示複製、再起動後の配置を検査するNative試験を追加した。初回案内・既存箱庭からの明示切替を検査するPlaywright試験を追加した。両試験の実行は保留。 |
| 2. 配布可能な独自素材 | 新規の架空テキスト2セット、10定義、画像なし。来歴とMIT条件を[素材の説明](../../../examples/world-sets/README.md)に記載。共通カタログをUIとNativeに組み込み、Nativeでv1パッケージを作成する。各定義の対応、評価情報と画像の非含有を検査するNative試験を追加した。実行は保留。 |
| 3. 準備と明示開始、既存世界の保持 | 停止中の定義専用プレビュー・受入を利用し、明示切替まで現在のスコープを保つ。Native試験は既存世界の状態と切替を照合し、合成DBの予算・モデル・推論・送信・精算・記憶・参加の空状態を検査する。実行は保留。履歴・利用量・モデルが登録済みの既存世界と、評価・招待・開始の導線は統合回帰で確認する。 |
| 4. 既存取込・初期設定の回帰と利用手順 | READMEと本手順を更新。UI単体で従来の編集可能なサンプルと外部ZIPの入口を確認済み。外部ZIPのIPC契約は既存試験で回帰済み。外部ZIPの取消・実ファイル出入、住人v1、初回モデル設定、複数世界・場のWindows GUI回帰は保留。 |

## 検査結果

- Red は `npm test` でサンプル取込の引数 `sampleId` が欠けることを確認。Green は `npm test` の70件が成功。ローカルの既存依存を専用worktree内へコピーし、オフラインで実施した。
- `npm run build`、`npm run format:check`、`cargo +1.99.1 fmt --all -- --check`、`python scripts/check_product.py`、`git diff --check` が成功。PlaywrightのspecとFake IPCのJavaScriptは構文検査に成功した。
- Playwrightは専用worktreeの依存に実行ファイルがなく、一覧取得まで進まなかった。起動回帰スクリプトは内部のCargo検査で停止した。Nativeのコンパイル・テスト、Playwright実行、Windows実機操作、他OS、独立レビュー、PR・統合は保留。

## 境界レビュー

Nativeは固定IDをコンパイル済みの本文に対応付け、`encode` と `decode` で検査した定義を既存の受付に渡す。IPCからファイルパス・URL・定義本文を受け取る処理はない。通常の停止・操作世代・プレビュー期限・受入記録の境界を通り、SQLiteで一括確定する。カタログには表示名・配置・紹介文があり、資格情報、利用者データ、接続先、モデル、履歴、記憶は含まれない。追加依存、SQLite移行、Tauriコマンドや権限の追加はない。実LLM、ネットワークAPI、利用者のDB・認証情報の使用は0件。

## 統合前の実行順

同じ専用worktreeで、必要な依存を準備して次を実行する。時間・容量は未実測の目安。依存がある状態からのPlaywright対象specは1〜3分、Windowsのゲーム画面での確認は10〜20分、RustとTauriの初回ビルドは合計15〜35分と作業用空き容量20〜35 GiBを見込む。

```powershell
cargo +1.99.1 test --locked -p mederium-desktop world_set
npm test
npm run build
$env:MEDERIUM_PLAYWRIGHT_CHANNEL = "chrome"
npm run test:resources-e2e -- world-set-samples.spec.mjs resource-app.spec.mjs
$env:RUST_MIN_STACK = "33554432"
cargo +1.99.1 test -p mederium-desktop --lib --features desktop-shell,custom-protocol,tauri/test --locked -- --test-threads=1
python scripts/test_tauri_startup.py
cargo +1.99.1 test --workspace --locked
```

Playwrightの既定ポートは4175。実機は `cargo +1.99.1 run --locked -p mederium-desktop --features desktop-shell,custom-protocol` で、[worktree専用の保存先](../DEVELOPMENT_STORAGE.md)を用いる。初回追加、明示切替と準備画面への復帰、別サンプルの追加、既存世界への復帰、再起動、外部ZIPと住人v1の回帰を行う。登録済みの接続先・モデルがある場合も、新世界ではモデルが未設定であることを隔離DBで照合する。設定・評価・招待・開始の呼出し境界はFakeで確認する。 [標準製品ワークフロー](../../../.github/workflows/product.yml)
