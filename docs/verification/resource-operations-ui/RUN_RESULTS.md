# C4 通常UI・利用量・通知・旧経路整理

専用codex/resource-operations-ui、base main1baae96（C3b-2のPR45/46・main回帰・worktree cleanup完了後）。R29〜R32、IMP-043。C4/C5全体は継続中。実LLM/有料APIなし。

## 断面1: 世界の活気を通常設定へ接続

R31/R32・AC84/90の部分証拠。既存の回復規則を変更せず、世界設定へ「のんびり／ほどほど／にぎやか」を接続した。既定はほどほど。回復率・元気容量・行動kindは通常DTO/設定に出さない。Nativeの単一leaseで処理中の変更を拒否し、idle境界で保存する。設定は元気や世界トークンを直接増減せず、開始意図を作らない。

設定の値・revision・command receiptを同じSQLite transactionで保存する。同commandは元receipt、別の値での再利用/古いrevisionはConflict。同じ値の保存はrevisionを増やさない。公開snapshotは世界ID・3段階の値・revisionだけを返し、Reactは回復計算を行わない。service/adapter・通常registry・build permissions・画面を一緒に接続し、通常コマンドは31種になった。

未実装method/fieldのRedから資源設定試験3件成功。UIの未定義component/adapterで失敗2件を確認後、全UI103 passed/0 failed。実Tauri registry3件、Native全targets Clippy、フロントbuild、Prettier、製品構造check・差分検査が成功した。新worktreeの最初のregistry compileはdist未作成で失敗し、必要な画面build後に同じ試験を再実行して成功した。実submit/狭幅の操作確認と最新全標準CIはC4後続で行う。

新依存・追加LLMリクエスト・実API利用なし。通常の内面/Memory非公開、キーのOS保管、元気と世界予算の独立、未知使用量の保留を変更しない。残量通知/任意期間利用量/CSV/旧内部経路撤去とC5は未完了。

## 断面2: 世界予算の永続残量アラート

R29/R32・AC90/91の部分証拠。有限の世界予算だけを対象に、NativeでC/H控除後の残量比を整数計算し、閾値以下になった通知を(world,period,alertRevision)で一回だけ記録する。上限・閾値・有効設定の実際の変更だけがalertRevisionを増やし、同値保存・周期/時刻帯の編集は現在期間の通知を再armしない。新期間は新key、上限なし/無効では通知しない。確認済みも含む履歴を保全する。G2 schema26を追加し、旧Alpha DBの読込/互換/移行は追加していない。

通知の記録はNative待機ループの副次処理で行い、時計/LLMを追加利用しない。書込みに失敗しても実行意図・会計を変更せず、未保存の無料通知記録だけを後で試みる。snapshotは引き続きread-only。通常UIは世界の閾値・通知時の残量/上限を正確な十進文字列で表示し、予算設定への導線と確認操作を設けた。通知で会話を停止せず、大きなモーダルも追加しない。確認は通知receiptだけを変更し、Native処理中も開始/停止/保留へ触れない。通常registry/permissions/service/画面の32コマンドを一致させた。

未実装APIと、Native待機ループへ未接続で通知が発生しないRedから、重複防止・実変更/同値/周期編集・無効/上限なし・期間更新・再起動・履歴保護を確認した。通知書込み障害を注入してもrun intent/lastErrorと会計を保ち、障害解消後に一回だけ記録する。

大きな保留が複数期間へ残る場合、従来のSQL SUM(held)がStorageで失敗するRedを追加した。保存済み会計を変えず、公開projectionの保留合計と負の残量をi128で計算して文字列化するよう修正した。2×i64::MAXの保留合計とi64範囲を超える負の残量を、切捨て/丸め/0への置換なく表示できる。

Native全lib272 passed/0 failed/28 ignored、通知6件・scheduler4件（全libに含む）、実registry3件、readonly Inspector2件、全UI106件とfrontend build、Native/検証binary全targets Clippy、製品構造/資料・差分検査が成功した。実submit/狭幅・最新全標準CIはC4全体の後続。新依存・実LLM/有料APIなし。元気の内側の数値・Memory・キーを通知へ投影しない。
