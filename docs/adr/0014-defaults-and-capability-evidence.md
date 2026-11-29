# ADR0014: default設定・能力観測・予算方式の候補

状態: Proposed（2026-11-29）。R17〜20、IMP-020〜026。採用は後続判断。

LLMはapp一式の動的継承/agent個別一式、予算は作成時templateコピーを推奨。LLMの作成時コピーは将来変更の一括効果がなく、多段継承は複雑なので選ばない。予算の動的継承は既存B/実績/holdを変え得るので選ばない。未設定はdraft可、実行不可。既存agentは個別設定を保持する。

Provider AdapterをAPI契約差に限定し、Connection/Observed Capabilities/Metadataと純粋BudgetModeResolverを分ける。モデルID網羅カタログ/独自配信server/pluginなし。接続testは短い実推論を明示承認し、専用口座と既存gatewayで予約/intent/結果/精算/Unknownを通す。metadata取得は実接続合格と表示しない。

[LLM_INTEGRATION](../design/LLM_INTEGRATION.md)、[CONFIGURATION](../simulation/CONFIGURATION.md)、[BUDGET_ACCOUNTING](../simulation/BUDGET_ACCOUNTING.md)が詳細候補。初期MEMORY/STATE、倍率、画像、DEV保存先は各担当仕様の比較とQ42〜49を残す。新機能の実装/実API実行許可ではない。
