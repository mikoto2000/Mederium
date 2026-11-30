# 記憶整理の努力目標・原因案内・モデル情報

R23 / AC55 / IMP-036、ADR0016。専用branch codex/memory-failure-guidance、調査基点main de8dbcc。実装・個別検証中。PR/最終CI/main統合・回帰・清掃は未完了として追跡する。

## Red → Green

- native通常通知にreasonがないRed（Null対OutputTruncated）→固定理由/current job generationを投影。未知値・旧未記録は推測しない。対象5件合格。
- UIの理由/次操作/無効復旧の説明がないRed→導線/文言。モデル情報の目的/全入力の説明の関連付けがないRed→名称/aria-describedby。UI64件合格。
- 目標32に対し生成枠512を使う期待で旧32のRed→モデル枠/文脈から決める。元より長い完成要約400を1要求で採用し、513の不完了応答は採用しない。元記憶/履歴/80経験保持と処理回数1の有限性を確認。memory_storage26件合格。
- Domainの同量要約を許す期待で旧厳密減少がRed→有限深さ/回数/出力枠を維持し、短縮率による採用拒否を除去。50%目標は切上げ・最小1の整数で求め、生成前に凍結する。

## 検証範囲

架空データの通常React/CSS通知3例・モデル情報dialogを3サイズでCI試験する。Computer Use/実機操作は依頼者指定で省略する。Playwrightは採用/未着手のIMP-037へ記録しただけで今回の試験をPlaywrightと呼ばない。

実API・ユーザーのDB/キーの書込み・LLMの記憶品質・他OS実機は未実施。新しい依存なし。旧記録は元の診断粒度を維持し、カウンターだけでTruncatedと断定しない。旧凍結済み工程の上限は自動変更しない。

## セキュリティ自己レビュー

通常通知は保存済み固定code/HTTP分類だけ。任意provider文字列・本文・鍵・内部メーターを返さない。生成前目標は対象hash/計測key/step状態に束縛し、Prepared/送信済み要求を上書きしない。精算・Unknown・元記憶・coverage・head CAS・有限上限・同一ID再送禁止の回帰を確認する。独立した第三者レビューは未実施。最終全CIと差分レビューは追記する。


## PRと全CI

[PR #23](https://github.com/mikoto2000/Mederium/pull/23)。初回clean HEAD 9c69898の全39項目CIはRust製品全試験とUI64件が成功後、試験fixture HTMLのPrettier検査で停止した。書式を修正し、最新HEADで再実行する。nativeの追加試験で50%目標を改変した要求の拒否、Preparedの元目標保持、旧None要求の互換を確認した。失敗ログを成功で上書きせず保持する。

Actionsの2ワークフローはdisabled_manually。PR22限定のCI代替承認は今回へ流用しない。実装と検証を具体化し、hosted CIまたは今回の代替承認の条件が揃うまでマージ・main回帰・清掃は未完了。最終SHA/CI/レビュー/mergeの証跡は同PRへ記録する。

2026-11-30追補: cdcda93427a9f3a0023c3b34a543c1645f1e56c1の全39項目ローカルCIは合格（`.workflow-state/memory-guidance-ci-final/summary.json`）。その後のユーザー追加依頼により確認元欄のラベル・入力例・説明を改善。旧ラベルに対する期待の失敗を先に確認し、修正後のUI64件・対象Prettier・本番buildは合格。追加差分は表示説明と関連テスト・文書のみで、料金別必須条件・送信・保存・認証処理は変更しない。実API/Computer Useは実施せず、新依存もない。全39項目の結果は追補前SHAに対する証跡として区別する。

2026-11-30再発調査: 利用者の再発報告に対し既存開発DBをmode=ro/query_onlyの読取トランザクションで調査。本文・キー・保存済み要求本文は表示せず、最新jobの状態・応答分類・数値使用量だけを抽出した。最新jobはResultMissing、HTTP200、result=Invalid、resultFailure=Truncated。要求max_output=1413、記録output=1413（reasoningOutput=1270）。要求時profileはcontextLimit=1024000/maxOutput=256000。今回は明示的なTruncated記録があり、旧記録のカウンターだけからの推測とは区別する。mainのrunnerはbefore.tokens()-1で上限を絞る旧実装で、今回PRの独立した生成枠と原因案内はmain未反映。同一条件の再送、実API実行、DB書込みは行っていない。

再発に合わせた追加回帰: 再起動時にjobのfailureがMemoryResultMissingへ集約されても、同一job/current generationの保存済みTruncatedを通知へ投影する期待を追加しResponseUnknownで失敗するRedを確認。MemoryProviderFailedとMemoryResultMissingの両方で限定された証跡参照を行うよう修正。旧世代の理由を引き継がない検査は維持する。

進行条件の訂正: 利用者の既存の「ローカルCI合格後にマージまで」という指示を適用し、今回のmain未反映を説明後の「おねがいします」によりマージまで継続する。PR別のCI代替再承認を必要とした以前の判断は訂正する。停止中のActionsを再有効化せず、最新headのローカルCI合格とレビュー・競合確認を条件とする。a3a4f78の再CIは制限環境のloopback接続がConnect/Unknownで失敗したため成功扱いせずログを保持。localhost接続を含む承認済み通常CIを制限外で再実行し、外部LLMは呼ばない。


## 最終結果・main回帰

- CI対象: `8e397db869ae13a6d6503b584e58d33751443ca8`。`scripts/local_ci.ps1` の全40項目合格（`.workflow-state/memory-guidance-ci-restart/summary.json`）。過去の39項目表記は集計誤りで、summary.stepsの実件数40を正とする。
- PR #23: 通常merge済み。main `ca30cafb258207893294f5a7f685f61c3cd3a690` と検証済みheadのtree差分なし。
- マージ後のmainで `cargo test -p mederium-desktop --test memory_storage --locked` 26件、`cargo test -p mederium-desktop --lib memory::player::tests --locked` 5件、`npm test` 64件、`python scripts/check_docs.py` 合格。
- 差分/安全性自己レビュー済み。レビュー投稿/未解決threadは0件で、独立第三者レビューは未実施。Actionsの停止は維持し、利用者指示のローカルCIを適用。実API/Computer Useは実施しない。
- 今回採用したR23/AC55の範囲は完了。実LLMの品質・各モデルの完了保証・他OSの実機は未検証。旧Prepared要求の上限を自動変更しないため、利用者は一時停止後に「変更した設定でやり直す」で再評価し、必要な確認後に明示的に再開する。
- この追補は文書だけの変更で製品コードを変更しない。文書/台帳検査後に通常マージし、専用worktreeの削除確認はPRとローカル作業記録へ残す。
