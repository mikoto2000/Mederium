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
- migration8で期間切替前にorigin coverage/未払いを記録し、旧超過・吸収・訂正/返金を同じtransactionへ統合。未吸収債務が残る口座は無料を含め新規予約を止める。既知usageを債務effectと二重に請求集計しない。
- 債務effect保存失敗の注入、別接続の同時精算・古い訂正revision、commit後の実process強制終了と再起動を確認。一般のOS強制終了の全タイミングや製品実送信の合格をこのDB試験だけで主張しない。
- migration9で実用口座のscope/unit/refill/owner/world/agentを固定し、登録済み設定からsnapshotを作る。定義のない実用計画をmock枠へfallbackしない。実用口座はlegacy予約経路を拒否し、5scope計画にも保存したscope/owner/activeを照合する。
- 接続テスト用活動口座を本人活動と分け、未登録agentでも全体4上限を省略しない。初回定義の保存失敗で付与/period/journalもrollbackし、既存履歴の単位・所有者を再ラベルできないことを確認。公開IPC・実接続目的/profile/priceとのbindingはまだ未接続。

## 以後の必須確認

時計確認は専用receiptとsnapshot revisionを要求し、native clockと60秒超ずれる承認を拒否する。過去UTCへ高水位を戻さず、飛越時も現在期一回だけ。削除できるguardは対応revisionのbudget-calendarだけで、他の照合待ちは保持する。承認receipt保存失敗で期間/guard/sessionを全rollbackし、旧Unknownの元期間/持越控除も保持することを確認した。公開IPC/driverへの接続・実操作は後続検証とする。

時計UTC高水位/確認理由を保存し、復旧で確認を消さない。単調時計の固定anchorとの差を評価し、小さい時刻変更の累積も検出する。隣接期間の全口座・receipt・高水位と、異常時のguard/Pausedをatomic保存する。最終口座の保存失敗でメモリsessionも進めない。未設定のmockへ実用時計の制約を流用しない。承認操作によるguard限定解除/飛越更新とtimezone変更は未完了であり、汎用解除や期間更新IPCをまだ公開しない。

管理設定はcommand receiptと同じtransactionへ保存する。全体上限は4口座同時更新し、独立worldを明示relinkなしで上書きしない。活動口座の単位/補充方式切替は停止中の新accountとし、旧Unknown・数量を保持する。旧残高の移動・消費リセット・同じcommandでの追加付与は行わない。金額/累積数量のwire形式は十進文字列で、JS数値精度に依存しない。これらの管理経路を公開IPC/画面へ接続する検証は未完了。

予算設定/本人補充の3 IPCをmanifest/handler/local ACLへ同時追加し、実registryのmock runtimeでlocal許可・外部origin拒否・大きい数量の文字列/一回補充を検証した。UI9 testsは十進文字列の保存・両target revision・fresh command ID、負残量/旧口座表示・本文のescapeを確認する。任意期間更新や資格情報read commandは追加しない。この検証だけで本番release WebViewのG1合格とは扱わない。

G1のrelease WebView/IPC/CSP・資格情報のprivate reader/binding・OS失敗、G3の全IP分類とpin/HTTPS検証/明示HTTP/redirect・proxy・retry禁止/timer/body上限、口座別usageと結果の独立保存、旧債務/coverageの原子化と再構成、実UIの費用・送信先表示を残す。sample3人のFake操作試験後、別途明示許可を得た範囲だけで製品の実LLM試験を行う。現時点でPlayable Alphaは未完成。
