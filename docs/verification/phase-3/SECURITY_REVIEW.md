# Phase 3 セキュリティ自己レビュー（作業中）

実LLM・実キー保管・Paid送信は未解放。Phase 2のWindows x64固定mock連続運転だけを引き継ぐ。G1/G3の完成や外部レビュー承認を主張しない。通常テストはFake/一時SQLite/IANA変換のみで、旧LAN試験の許可・期限・残回数を再利用しない。

## 予算の純粋計算

- B/G/C/H/Dと債務吸収・refundを分離し、負残量を保持。overflowを無制限枠へ変換しない。
- 5scopeを必須とし、guard・負残量・未吸収債務は無課金にも適用。料金欠落を無料と認定しない。
- token単価型と固定回数型の上界を区別し、厳格token方式は保証上界を要求する。profile/priceの根拠・期限・bindingはまだnativeへ未接続。
- origin coverageは利用者が採用した二重控除防止方針。台帳を根拠に入力し、UIでcovered値を指定させない。旧Cの訂正と現在refundを重ねない。

## 期間と永続化

- IANA変換はnativeだけ。domainにはUTC半開区間を渡す。OS時刻・timezone・LLM server設定を変更しない。
- 適用済みmigration1〜6はmainと同一bytes/LF。追加schemaは一時DBで先に検証し、実アプリのデータへ未確定migrationを当てない。
- active-period互換投影とorigin-periodを分離。SQL triggerは投影コピーと差分記録のみで、補充・精算の判断はdomain/applicationに置く。
- 送信意図のない予約だけを元期間から解放する。旧Unknownを新期間へ移動したり、期間更新だけで解除したりしない。
- 新規期間・pointer・付与・差分journal・command receiptは同じtransactionで保存する。期間切替の公開IPCは追加していない。
- 現時点では負残量の期間更新と旧期間の超過精算を閉じている。債務台帳・並行訂正・照合経路の実装/回帰後に置換する。

## 以後の必須確認

G1のrelease WebView/IPC/CSP・資格情報のprivate reader/binding・OS失敗、G3の全IP分類とpin/HTTPS検証/明示HTTP/redirect・proxy・retry禁止/timer/body上限、口座別usageと結果の独立保存、旧債務/coverageの原子化と再構成、実UIの費用・送信先表示を残す。sample3人のFake操作試験後、別途明示許可を得た範囲だけで製品の実LLM試験を行う。現時点でPlayable Alphaは未完成。
