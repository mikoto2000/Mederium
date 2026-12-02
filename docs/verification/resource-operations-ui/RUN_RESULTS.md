# C4 通常UI・利用量・通知・旧経路整理

専用codex/resource-operations-ui、base main1baae96（C3b-2のPR45/46・main回帰・worktree cleanup完了後）。R29〜R32、IMP-043。C4/C5全体は継続中。実LLM/有料APIなし。

## 断面1: 世界の活気を通常設定へ接続

R31/R32・AC84/90の部分証拠。既存の回復規則を変更せず、世界設定へ「のんびり／ほどほど／にぎやか」を接続した。既定はほどほど。回復率・元気容量・行動kindは通常DTO/設定に出さない。Nativeの単一leaseで処理中の変更を拒否し、idle境界で保存する。設定は元気や世界トークンを直接増減せず、開始意図を作らない。

設定の値・revision・command receiptを同じSQLite transactionで保存する。同commandは元receipt、別の値での再利用/古いrevisionはConflict。同じ値の保存はrevisionを増やさない。公開snapshotは世界ID・3段階の値・revisionだけを返し、Reactは回復計算を行わない。service/adapter・通常registry・build permissions・画面を一緒に接続し、通常コマンドは31種になった。

未実装method/fieldのRedから資源設定試験3件成功。UIの未定義component/adapterで失敗2件を確認後、全UI103 passed/0 failed。実Tauri registry3件、Native全targets Clippy、フロントbuild、Prettier、製品構造check・差分検査が成功した。新worktreeの最初のregistry compileはdist未作成で失敗し、必要な画面build後に同じ試験を再実行して成功した。実submit/狭幅の操作確認と最新全標準CIはC4後続で行う。

新依存・追加LLMリクエスト・実API利用なし。通常の内面/Memory非公開、キーのOS保管、元気と世界予算の独立、未知使用量の保留を変更しない。残量通知/任意期間利用量/CSV/旧内部経路撤去とC5は未完了。
