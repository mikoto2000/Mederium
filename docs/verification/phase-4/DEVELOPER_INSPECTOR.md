# DEV専用の読み取り専用記憶検査

Phase 4の最小O03/O04。後続の通常UI改訂では、正常時の記憶運用metadataを通常版から除外し、異常時の通知と費用/予算の承認だけを返す。記憶本文・自己判断・処理段階はこの独立ビルドへ限定する。元気は後続の明示指示により通常版でも表示する。全trace/JSONL/全DEVタブは含めない。

## ビルド

```powershell
npm run build:memory-dev
cargo +1.99.1 build -p mederium-desktop --bin mederium-memory-dev --features memory-dev,custom-protocol --locked
```

最適化版は同じコマンドに `--release` を加える。通常版の `app-shell` / `desktop-shell` と `memory-inspector` / `memory-dev` の同時有効化はcompile error。通常版は `npm run build` と `--bin mederium --features app-shell,custom-protocol` で別にビルドする。Vite出力先も `dist` / `dist-memory-dev` に分かれる。

Tauriのbuild/codegenが既定config名を読むため、DEV featureのbuild scriptだけが固定のDEV JSONを `TAURI_CONFIG` としてbuild/compilerへ渡す。これはコンパイル時の固定設定であり、製品実行時の切替機能ではない。

## 保存先と利用

Windows Debugは `%APPDATA%/dev.mederium.memory-inspector/worktrees/<source-derived-ID>/mederium.db`、ReleaseはDEV identifier `dev.mederium.memory-inspector` のアプリデータを使用する。通常Debugの `dev.mederium.development/worktrees/<ID>`、通常Releaseの `dev.mederium.desktop` へfallbackしない。資格情報namespaceもcompile時固定の `Mederium.MemoryInspector` とし、通常の `Mederium.Desktop` を使用しない。検査画面は資格情報へアクセスしない。

この検査版はDBを作成・migration・変更せず、現在の製品schemaを持つDEV用のコピーだけをread-onlyで開く。開発者が対象アプリを終了して整合したDBのコピーを上記DEV保存先へ準備してから起動する。通常ストアのパス選択や上書き機能はない。DBには個人の本文が含まれ得るため、自分が閲覧を許可されたローカルコピーを使用する。起動時にコピーがなければ、データ準備を確認する固定エラーを表示する。

人格を選び、現在のSOUL/元気/記録上の状態/確定要約/未圧縮の本人経験を確認する。「記憶整理の履歴」では直近100ジョブ、入力・中間要約は100件ずつ、経験も100件ずつ表示する。本文プレビューは16384 scalarまで、切詰め表示を明記する。段階を選ぶと元範囲・実入力・出力/受信済み候補・試行・口座単位付き保留を確認できる。段階は直近128、明細は640口座行までと表示する。これは検査表示の上限で、保存データやモデル入力を切捨てるものではない。

許可するIPCは `dev_memory_agents/detail/step` の3読取のみ。Driver/LLM/乱数/予約/書込みを起動せず、内部queryも `read_only(true)` と `PRAGMA query_only=ON` を併用する。製品の公開snapshotや保存・キー・シミュレーション・復旧コマンドはDEV registryに登録しない。

## 検証

headless read-only接続のUPDATE/DELETE拒否、正常なデータ読取、通常/DEVの実Tauri registry、origin/window ACL、独立bundleとidentifierを検証する。Windows GUIで架空DBの要約/生経験/段階本文/Unknown明細を閲覧し、前後のDB SHA-256一致を確認した。通常版の同じ架空DBでは本文が返らない。Debug/Releaseの4構成をlocal CIでビルドする。最終対象SHAと結果はPR #12と作業記録を参照。

## 通常版UI改訂による移管

記憶整理の未圧縮経験・整理済み範囲・ジョブ/待機/失敗状態・生成段階はこの画面で確認する。各ジョブには生成/深さ/計測のシステム上限を追加し、復旧後は元の上限ではなく承認済みの現在世代の上限を表示する。上限は読み取り専用で、変更・制限解除・再送を提供しない。[横断レビュー](../../ui/PLAYER_UI_REVIEW.md)と[検証](../playable-ui/RUN_RESULTS.md)。
