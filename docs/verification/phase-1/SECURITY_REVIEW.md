# Phase 1 自己セキュリティレビュー

2026-11-28。対象はこのPRのtree（最終SHA/CIはPRを参照）。外部レビュアーの承認とは区別する。R05/R08/R09/R10/NFR01、C03/04/09/11/31/35/36を対象とした。

| 境界 | 確認結果 | 残条件 |
|---|---|---|
| domain/engine | domain依存0、engineはdomainのみ。時刻/RNG/LLM/Storeはportまたは入力 | ターン/記憶/全会計は後続phase |
| SQLite | FULL/WAL/FK/STRICT、versionとSQL全文照合、未来版拒否、短いBEGIN IMMEDIATE、全予約rollback、revision付き口座別差分精算 | 期間/債務/全scope構成、電源断/容量不足全行列はP3/P6 |
| 異常復旧 | 送信意図なしだけ解放、送信意図ありUnknown、既精算保持、guard保持、Paused/intent=false。3段階の実process終了試験PASS | 実sleep、実HTTP/commit競合は未完 |
| 資格情報 | OS adapterはset/deleteのみ、Local persistence、URL設定revisionにbinding、Zeroizing入力、raw OS errorを返さない。dummy試験PASS | 拒否/lock全行列・release IPCまで製品のset/delete gateは閉じる。平文fallbackなし |
| IPC | 業務9commandのみ。実登録のMockRuntimeでgetter/report/shell/remote origin拒否。generic fs/http/SQL/shell commandなし。cfg(test)の試験を製品handlerへ含めない | release実WebView全行列は未完 |
| WebView/React | CSP wildcard/evalなし、外部遷移hook拒否、ユーザーMarkdownはtext表示。IPC importはplatform adapterだけ | 全26画面/全a11y/native releaseの検証は後続 |
| 接続設定 | userinfo/query/fragmentを拒否。unknown JSON field拒否。保存でHTTPを起動しない。profileのEndpointTested偽装を受け付けない | DNS/TLS/timer/credential送信はP3。製品実送信なし |
| 依存 | lockとlicense宣言、OSV460package/npm runtime監査、Windows逆依存到達性を確認 | Linux glib gate閉鎖、全NOTICE/配布監査はP6 |

有効な製品操作に対して、自己レビュー時点で未対処のCritical/High指摘は検出していない。ただしこれはG1〜G6全達成や実APIの安全性を意味しない。意図的に未解放の実キー/実送信/自動連続実行を有効化して未検証を隠さない。G1の未達項目は[実行記録](RUN_RESULTS.md)に残す。

検出し修正した実装上の問題: (1) dev port衝突は1426/strictPortと埋込custom-protocol標準で解消、(2) Windows test exeのCommon Controls manifest不足を全targetへのlinkで解消、(3) 成功後の新規登録フォームを新draftに切り替えて旧入力の再登録を防ぐ。安全制約/OS設定を無効化して通していない。

許可済みLAN試験はPhase 0補完として隔離し、製品から呼ばない。実キー/環境設定の探索はしていない。有料API0回、隔離無課金推論3回、製品推論0回。
