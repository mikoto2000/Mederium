# フェーズ別実装計画

状態: 基本設計レビュー用、2026-11-28。**Phase 0を含め、実装開始は次の明示許可後**。今回の成果物は文書のみ。関連全R/AC、対応は [REQUIREMENTS_TRACEABILITY](../quality/REQUIREMENTS_TRACEABILITY.md)。

## 順序と安全ゲート

`設計レビュー → P0 → P1 → P2 → P3 → P4 → P5 → P6`。P0の実API検証は任意の別ゲートであり、P1/P3の必要安全基盤完成前は実行しない。接続互換性はまずmock/認証なしローカルで検証する。実APIには利用者の明示許可、最大USD額/回数/対象モデル/終了条件を記録する。通常CIに実キーを登録しない。

P1で予約・不明保持・秘密・最小永続化を先行し、P3で補充/複数上限の全仕様を完成する。P5に永続化を全て後回しにするとP2の公開/課金復旧が成立しないため、P1に前倒す。これは機能追加ではなく既定の安全基盤の依存整理である。

| Phase / branch | 作業と依存 | 終了条件 / 必須検証 |
|---|---|---|
| 0 `codex/phase-0-feasibility` | 許可後、使い捨て技術検証。3OS/CPU、OS store、capabilities/CSP、sleep、モデル能力/usage/価格、E2E、installer/署名費用、ライセンスと版調査 | Q03/05/08/14/15/17の実装阻害点に判断または明示延期。T04/07/09/10の検証記録。mockと実API結果を区別し、未検証OSを成功扱いしない |
| 1 `codex/phase-1-foundation` | P0判断後にTauri/Reactひな形、3Crate、ports、定義CRUD、SQLite/migration/排他、set-only credential、gateway、全scope原子予約/Unknown基盤、allowlist IPC | AC01/08/09のmock検証、T03/04/05/07、C03/04/11。再起動Paused、保存失敗で送信禁止。実APIはまだ必須にしない |
| 2 `codex/phase-2-turns` | P1上でactor、180秒、同一snapshot、参加/発話抽選、境界テーマ/所属、最大一発話、公開commit、pause/stop | AC02〜04、C01/02/08/09、固定RNGで応答速度不依存・沈黙継続・生成失敗再抽選なし |
| 3 `codex/phase-3-budget` | P1基盤とP2利用経路上で3方式、日次/月次/手動、app/world重複上限、timezone、超過/Unknown精算UIの最小部 | AC05、C03〜05、M07精算。送信後crash・補充跨ぎ・減額/単位変更・価格不明を検証。ここまでの秘密/永続化/会計完了が有料APIゲート |
| 4 `codex/phase-4-memory` | P2/P3、本人experience、100/20%、token予算、累積/段階要約、head CAS、滞留/補充再開 | AC06/07、C06〜08。元範囲不変、他者sentinel不在、失敗/Unknown再送なし |
| 5 `codex/phase-5-ui-data` | P1〜4、全26画面の完成、history検索/paging、snapshot再同期、ZIP/backup/import/初期化/削除 | AC10/11、T06/08 C09/10/12。旧archiveと別installationでgrant非復元、悪性ZIP拒否、keyboardと戻る |
| 6 `codex/phase-6-release` | 全P、3OS統合、脅威検証、性能目標実測、配布/署名、docs/notice/検証記録 | AC01〜13、T01〜10。実機matrixと既知制約、SBOM/checksum/署名状態。T11は予算許可がある場合のみ。公開前Q01/Q02/Q03確定 |

## 各フェーズの作業運用

1. 最新mainのclean状態と既存worktreeを確認し、専用worktree/上記branchを作る。P0も分離する。無関係な変更を破棄しない。
2. phaseの対象R/AC・未決判断を記録し、小さいTDDサイクルで進める。Redは狙った失敗と確認してからGreen、refactor後に関連回帰。安全基盤の迂回を仮実装で残さない。
3. diff/秘密/依存license/境界をレビュー、必要なformat/lint/test/buildを実行。記録に変更要件ID・結果・未検証・security findingsを残しcommitする。
4. PRに問題/変更後の動作/根拠/検証/残件を記載。対象SHAのレビューと必須CIを確認し、未解決指摘/権限不足時は未完了とする。force mergeしない。
5. merge後mainで該当回帰と必要な実機smokeを行い、merge SHAと結果を記録。未push/未保存変更がないことを確認して専用worktree/branchを削除する。

権限・remote・CI・対象OSが不足した場合、実施済み工程と未完了条件を報告して成果物を保持する。設計文書のレビュー/mergeはアプリ実装許可と同義にしない。P0結果が確定方針と矛盾する場合はOPEN_ISSUESと必要ADRで判断を求め、別技術やスコープへ無断変更しない。

## レビュー順と受渡し

最初にQ06/07/16/18/20（会計）とQ08/19/22（記憶）、次にQ12/14/17（実行/モデル）、最後にUI値域/配布を確認する。各PRのverification記録はphase、commit、OS、R/AC/テストID、実行コマンド、結果、未検証、security/依存所見を共通項目とする。テスト許可のない実API品質は「未評価」と残し、自然な会話の成立をmockから主張しない。
