# 開発ビルドのworktree別保存先（2026-11-29）

対象: NFR02、Q53。依頼により、開発ビルドの保存先分離・通常起動・ローカル検証/レビューをCI代替とするPRマージ・main更新・マージ後確認・専用worktree削除を許可。Actions停止、既存DB/Phase 3 worktree/リリース保存先の保全を条件とする。

## 保存先と寿命

`npm run tauri dev` は追加引数なしで起動する。debug assertionsが有効なビルドだけ、Tauriの `appDirectoriesOverride` に以下のrootを設定する。

```text
$DATA/dev.mederium.development/worktrees/<SHA-256 ID>
```

Windowsでは通常 `%APPDATA%` 配下。IDはビルド時の `CARGO_MANIFEST_DIR` をcanonicalizeした絶対パスのバイト列から計算する。Git/ブランチ名/コミット/実行時cwd/target出力先に依存しない。同じworktreeの再ビルド・再起動・ブランチ切替では再利用し、同名でも異なる場所のworktreeは分離する。移動・別cloneは別データとなる。同一worktree内で非互換の古いブランチへ切り替えた場合は引き続きスキーマ互換性gateが働く。

IDはビルドスクリプトからコンパイル時に埋め込み、実行時にソースcheckoutを必要としない。実行時の環境変数で保存先や内部観測を切り替えない。ビルド時にsourceを正規化できない場合、または開発IDが不正な場合は失敗し、既存DBにfallbackしない。

TauriのContextをBuilderに渡す前に設定するため、DB/OS lockだけでなくconfig/localData/cache/logとWindowsの既定WebView保存先も分離する。DBとlockは同じroot、cache/logはその下の `caches` / `logs`。既存 `dev.mederium.desktop` 以下を開く・コピー・移行・削除する処理は追加しない。app identifierと通常のIPC/CSPは維持する。

release（通常のdebug assertions無効）ではrootを上書きせず、従来のTauri設定と保存先をそのまま使う。`tauri dev --release` もリリース側であり既存DBの互換性gateを維持する。独自Cargo profileでdebug assertionsを変更した場合も、その設定に従う。

開発DBはworktree削除時に自動削除しない。worktreeと無関係なOSアプリデータをGit後片付けで消さず、同じパスを再利用した場合はデータも再利用する。

## 境界・依存

- sha2 0.10.9（MIT OR Apache-2.0）をapp-shellのビルド時・テスト用に直接参照。既存lockに含まれるpackageで、新規package/版変更はなく、lock差分はmederium-desktopの参照追加のみ。標準Hashの実装変更によるID変動を避ける。
- Windows専用パスをRustに固定せずTauriの `$DATA` を使う。Android本体/モバイル入口/安全アダプターの実装や検証は対象外。ビルド元パスを実行端末へ要求しない。
- この開発保存先分離はDEV内部観測の解放ではない。G1〜G6/実LLM/キー保管の製品gateは維持する。
- 現在のOSキーストア名は別系統の固定名。今回キー保管を解放・操作せず、完全なDEV credential namespace分離は引き続きQ45の将来課題。

## 検証と自己レビュー

- Red: 分離ID/保存先を返さないstubで、異なるworktreeの分離とsource不明時の停止の2件が失敗することを確認。
- Green: IDの相違/安定性/パス表記の正規化、source不明、ID不正時の拒否を検証。Tauri mock contextでapp data/config/localData/cache/logの解決先を確認。
- `scripts/test_tauri_startup.py` は実際の保存先policyを `rustc -C debug-assertions=no --test` でコンパイルし、releaseでは有効/無効どちらのIDでもoverrideがないことを検証する。リリース実アプリを既存DBで起動しない。
- 専用worktreeから引数なしの `npm run tauri dev` で実ウィンドウとVite HTTP 200、専用rootのDB/lock・schema6を確認。マージ後はmainでも同じコマンドで起動し、別rootと既存DB保全を再確認する。
- 通常Rust workspace、native IPC/固定モック安全gate、UI、build/format、文書/製品境界、隔離probe安全テストをローカルで確認。実キー/有料API/LLMは使わない。実機・資格情報用の既存ignoredテストは実行しない。
- セキュリティ自己レビュー: root決定前のDB/WebView作成なし、既存へのfallbackなし、IDにパス区切りや任意パスを許さない。権限追加/再送/会計/記憶規則の変更なし。依頼範囲での阻害指摘なし。

既存DB/db-wal/db-shmのSHA-256とPhase 3のHEAD/clean状態/manifest hashを前後比較する。実結果とPR/merge SHA/後片付けは `.workflow-state/dev-storage/state.md` に保存する。新規開発データは保全し、元データと区別する。

## mainの開発サーバー監視範囲

PR #10マージ後のmain実起動で、ウィンドウ/分離DB生成は成功したがHTTP配信がタイムアウトした。Viteが `.workflow-state/product-target` 内のTauri生成HTMLでpage reloadを発生させることを観測。Viteキャッシュの退避・再生成だけでは解消しなかった。

一時設定で `.worktrees` / `.workflow-state` / `target` を監視対象から外し、依存探索の入口を製品の `index.html` に限定するとHTTP 200に回復したため、同設定を後続修正として採用する。別worktree・ビルド生成物を製品frontendの入力にしない。Rustのソース変更監視はTauri CLIが継続する。キャッシュの退避先は作業記録に保持し、既存DB/Phase 3/リリース保存先には触れない。
