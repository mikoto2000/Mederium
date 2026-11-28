# イベントカタログ（論理案）

| イベント | 公開範囲 | 発生条件 |
|---|---|---|
| ThemeIntroduced | PLACE | テーマをターン境界で反映 |
| AgentJoined / AgentLeft | PLACE | 参加変更確定 |
| UtterancePublished | PLACE | 完成発話の確定 |
| SilenceRecorded | PLACE | 発話なしのターン（失敗と区別） |
| ActivitySkipped | 本人/観察者 | 参加抽選不参加・予算不足 |
| SpeakingIntentDeclared | 本人/観察者 | 検証済み判断結果 |
| SpeakingRightGranted / Denied | 本人/観察者 | 抽選結果（本人分のみ） |
| MemoryCompacted | 本人/観察者 | 要約・参照範囲確定 |
| TurnStarted / Completed / Failed | 管理 | ターン処理の状態変化 |
| BudgetReserved / UsageRecorded / UsageUnknown / BudgetReplenished | 管理 | 会計状態変化 |
| WorldPaused / Resumed / Stopped | 管理 | ライフサイクル変更 |
| SettingsChanged | 管理 | 設定リビジョン確定 |

共通項目案: event ID、world ID、place ID（該当時）、turn ID、sequence、agent ID（該当時）、visibility、schema version、payload、管理用記録時刻。管理時刻をエージェントに見せない。公開発話はターンごと最大1件。失敗・未完成の発話は公開イベントにしない。完全なイベントスキーマと原子性は基本設計で確定する。
