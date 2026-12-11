# 600ターン実験の宣言定義

採用方針を反映した JSON v1 の例。運用値や実 API 利用は未承認のため、この例は実行できない。

```json
{
  "schemaVersion": 1,
  "experimentId": "mederium-600",
  "product": "mederium",
  "initial": {
    "definitionSet": "approved-world-and-residents",
    "include": ["world", "place", "residents", "souls"],
    "memory": "empty",
    "experiences": "empty",
    "clock": "real",
    "interval": "from-frozen-world"
  },
  "bindings": {
    "cloud": {"connectionRef": "approved-openai", "residentModelMapRef": "cloud-models"},
    "local": {"connectionRef": "approved-local", "residentModelMapRef": "local-models"}
  },
  "limits": {
    "approvalRef": null,
    "maxCostMicrousd": null,
    "maxProviderTokens": null,
    "maxProviderRequests": null,
    "maxWallSeconds": null,
    "allowAutomaticRenewal": false
  },
  "capture": {
    "metadata": true,
    "publicTranscript": true,
    "publicActions": true,
    "memoryDiffs": true,
    "llmLogicalIO": false,
    "retentionPolicyRef": "approved-private-retention"
  },
  "on": {
    "continuableFailures": {"mode": "stop-first"},
    "unknownUsage": "block",
    "resourceLost": "drain-and-block",
    "requiredArtifactMissing": "stop",
    "deadlineOrBudget": "close-admission-and-drain"
  },
  "observations": {
    "everyCompletedTurns": 25,
    "targets": ["residentState", "energy", "memorySize", "publicEventCursor"],
    "on": ["beforeModelChange", "afterModelChange", "beforeMemoryConsolidation", "afterMemoryConsolidation"]
  },
  "phases": [
    {"id": "baseline", "binding": "cloud", "resource": {"mode": "unrestricted", "ref": "approved-cloud"}, "target": {"unit": "completed_turn", "absolute": 500}, "checkpoint": "after-500"},
    {"id": "continuation", "changeFrom": "after-500", "binding": "local", "resource": {"mode": "monitored-shared", "ref": "approved-local-resource", "onMonitoringGap": "stop"}, "target": {"unit": "completed_turn", "absolute": 600}, "checkpoint": "after-600"}
  ],
  "evaluation": ["conversation", "memory", "switch-continuity"]
}
```

1. 開始前に定義・モデル対応表・上限・採取許可・価格/能力・経路・締切・disk 容量を版付きで凍結する。参照未解決、null 上限、費用が上界不能な接続は実行ゲートを閉じる。隔離 DB で準備と必要な持続力評価等を既存手順で行い、初期化時点の正常数0、経験0・空の記憶を検証する。有料になりうる準備も上限に含める。
2. 実時間で OpenAI を使う。25正常ターンごとに時系列を観測し、記憶整理前後の job データを保存する。正常500で停止し、完全 checkpoint の after-500 を確定する。ローカルの使用権と指定モードの条件、旧処理の停止証拠が揃わなければ500で待機する。
3. 切替直前を観測し、住人別差分を承認した設定版へ切替。停止を保持したまま切替直後を観測する。既存の記憶・経験、公開履歴、元気、世界設定を照合する。互換性不足や旧モデルに束縛された未解決の記憶処理は明示復旧まで停止する。ローカル上限を別途確認し、絶対目標600まで進める。完全 checkpoint の after-600 と、観測・監視の完全性判定を保存する。
4. 中断時は journal と DB の確定境界・予算・資源を照合し、承認済みの残目標から再開する。元チェックポイントから分岐する場合は新 trial とし消費を引き継ぐ。強制終了や timeout は送信不存在、リモート停止、無課金の証拠にしない。

正常数500と600は物理連番と独立し、途中の異常は加算しない。初回は `stop-first` を選ぶ。方針変更は安全に確定した異常にだけ適用し、製品ガード・予算・権利・復旧条件を維持する。 `onMonitoringGap` の `stop` は例。共有での `record-constraint` は安全と利用権が別に確認でき、計画で承認された場合に限る。cloud の `unrestricted` も送信許可・利用上限・復旧に従う。 [停止と継続](CONTROL_INTERFACE.md#異常の分類と実験方針)・[資源と予算](SECURITY_AND_ISOLATION.md)

### 評価の出力

- 会話の自然さ、人格一貫性、話題多様性、反復、沈黙・発話分布を、会話窓・住人・季節性のある時系列情報とともに保存。自己言及と他住人混同を採点する。
- 記憶は前要約＋対象経験を原本として、保持・部分保持・矛盾・欠落、根拠のない追加、圧縮率、成功/失敗を job ごとに報告。欠損と未採点を別表示する。
- 変更前後の等長窓（初期案は最後/最初の各100正常ターン）で出来事の想起、人格、話題や関係の継続を比較する。モデル別 latency と token 根拠、キャッシュ・設定・失敗も添える。この一試行には時系列と接続先も変わるため、品質差をモデルの因果効果と解釈するには別途、同じ after-500 を使った対照分岐と複数試行が必要。
- ルーブリック版・対象 ID・データ範囲・欠落件数・評価者・入力 digest と根拠を保存。初回はローカル集計と人手のブラインド評価。外部評価器への送信は別の許可・上限。[既存採点](REUSE_STRATEGY.md)
