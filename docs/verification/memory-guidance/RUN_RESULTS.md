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
