# ADR0014: default設定・能力観測・予算方式の候補

状態: Proposed（2026-11-29）。R17〜20、IMP-020〜026。採用は後続判断。

2027-01-02注記: [#381](https://github.com/mikoto2000/Mederium/issues/381) の利用者採用指示により、LLM のアプリ共通の既定モデルを本人モデル未指定の住人へ動的継承する方針を採用し、判断・発話・評価・記憶整理・準備判定の実行境界で既定モデルを解決する実装と、既定のモデル変更時の影響表示を追加した。個別指定は維持し、世界単位・用途別の継承階層は追加しない。ADR 全体（予算templateの作成時コピー等）の Proposed は維持する。

2026-11-30棚卸し注記: このProposedはdefault継承/予算template等の未決案に維持する。後続の[活動・金銭分離依頼](../development/BUDGET_SEPARATION_TASK.md)と[ADR0015](0015-activity-and-money-separation.md)により、接続試験/方式判定/網羅Capability保守回避・条件変更の安全制約は対象範囲を限定して採用・実装した。本ADR全体をAcceptedへ変更する判断ではない。現在の項目別採否/対応状況は[改善台帳](../product/IMPROVEMENT_BACKLOG.md)を参照。

LLMはapp一式の動的継承/agent個別一式、予算は作成時templateコピーを推奨。LLMの作成時コピーは将来変更の一括効果がなく、多段継承は複雑なので選ばない。予算の動的継承は既存B/実績/holdを変え得るので選ばない。未設定はdraft可、実行不可。既存agentは個別設定を保持する。

Provider AdapterをAPI契約差に限定し、Connection/Observed Capabilities/Metadataと純粋BudgetModeResolverを分ける。モデルID網羅カタログ/独自配信server/pluginなし。接続testは短い実推論を明示承認し、専用口座と既存gatewayで予約/intent/結果/精算/Unknownを通す。metadata取得は実接続合格と表示しない。

[LLM_INTEGRATION](../design/LLM_INTEGRATION.md)、[CONFIGURATION](../simulation/CONFIGURATION.md)、[BUDGET_ACCOUNTING](../simulation/BUDGET_ACCOUNTING.md)が詳細候補。初期MEMORY/STATE、倍率、画像、DEV保存先は各担当仕様の比較とQ42〜49を残す。新機能の実装/実API実行許可ではない。
