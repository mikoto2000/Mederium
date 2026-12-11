# Phase 3 への引き継ぎ

## 現行の Phase 2b-1 手順

1. validate と init で定義と試行を凍結し、prepare で隔離設定を登録する。
2. https-configuration で設定を確認し、approve-route で承認済みアドレスを照合する。credential-set に専用キーを非表示で入力し、版を確認する。
3. 実験に用いる原資料を運用者が確認し、独立に承認した terms digest を register-pricing と register-allocation へ渡す。approval-preview で送信可能データ・用途・試行・期限・予算・割当条件を確認し、authorize-https で承認する。
4. preflight でローカル照合を行う。固定の接続確認を行う場合は別途、接続確認を含む有限枠と operation ID で connection-test を実行する。start・status・pause・stop と明示 resume を使用する。採取物は artifacts と report で確認する。

Phase 3 の実環境の宛先、資格情報、料金・資源証拠、有限予算、期限、送信・本文保持の利用者承認は別途必要。資源の失効・解放および Unknown 調停の実装判定は [チェックリスト](REMAINING_WORK.md) に記載する。

Phase 3 の技術的前提は未成立。[Phase 2b の残作業](PHASE_2B.md)

| 分類 | Phase 3 に向けた状態 |
|---|---|
| 技術実装済み | Python CLI の開始／停止／再開、定期観測、本文、checkpoint、レポート。Rust の承認付き HTTPS 最終境界、専用 OS 資格情報 lease、有限枠予約と確定／保守的消費／Unknown 保留はループバックで検証済み。 |
| 実環境の設定・確認・承認 | モデル、送信先、OS キー、料金契約と上界、予算・期限、送信データ、実運用の資源と監視、採取本文と保持期間。 |
| 追加実装 | worker と CLI の実接続設定登録・専用資格情報の登録手段・preflight・停止時切替。資源の発行元、利用権の更新・失効・解放、G2 の後続使用量調停、予算と資源制御を有効にした発話あり600ターンの統合。 |

[CLI](CLI_REFERENCE.md) の手順で Fake を再現できる。未承認の実験定義例は500正常ターンで完全 checkpoint を取得し、停止中の切替を経て600まで進む計画だけを表す。実験開始には、対象定義と送信可能データ、実際の宛先・モデル・資格情報参照、価格上界と費用・トークン・回数・期限、ローカル推論資源の利用権と監視、本文保持期間・閲覧範囲に明示承認が必要。

報告書は沈黙や発話分布、記憶 job・利用量・境界の状態、採取範囲を示す。人格や記憶の品質は、完全性を確認した評価資料を用いて事後に評価する。Phase 3 で追加作業が必要な契約は検証記録に記す。

将来に Go へ移す場合も、成果物・イベント・凍結定義と外部操作は JSON と SQLite の契約を使う。移植対象候補は進行、operation receipt の照合、owner lock、子プロセス・パイプ管理、予算・資源の外部制御。品質評価とレポートは別に維持できる。互換性に関わる正規化、型、時刻、SQLite と復旧は [永続化と復旧](JOURNAL_AND_RECOVERY.md) に記録した。予算と資源の互換性では SQLite の整数枠、排他更新、承認版、UTC 期限、実行 ID と usage revision の比較を維持する。Python 側で Rust の最終送信 gate を再実装する必要はない。移植の判断は Phase 6 以降。
