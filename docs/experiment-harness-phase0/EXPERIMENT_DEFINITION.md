# 600ターン実験の宣言定義

提案。JSON v1 と直列フェーズだけで始める。次は未承認の設計例で、未解決の設定や予算を含むため実行できない。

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
    "memoryDiffs": true,
    "llmLogicalIO": false,
    "retentionPolicyRef": "approved-private-retention"
  },
  "on": {
    "unexpectedOutcome": "stop",
    "unknownUsage": "block",
    "resourceLost": "drain-and-block",
    "requiredArtifactMissing": "stop",
    "deadlineOrBudget": "close-admission-and-drain"
  },
  "phases": [
    {"id": "baseline", "binding": "cloud", "target": {"unit": "completed_turn", "absolute": 500}, "checkpoint": "after-500"},
    {"id": "continuation", "changeFrom": "after-500", "binding": "local", "resource": "approved-exclusive-local-slot", "target": {"unit": "completed_turn", "absolute": 600}, "checkpoint": "after-600"}
  ],
  "evaluation": ["conversation", "memory", "switch-continuity"]
}
```

1. 開始前に定義・モデル対応表・上限・採取許可・価格/能力・経路・締切・disk 容量を版付きで凍結する。参照未解決、null 上限、費用が上界不能な接続は実行ゲートを閉じる。隔離 DB で準備と必要な持続力評価等を既存手順で行い、初期化時点の正常数0、経験0・空の記憶を検証する。有料になりうる準備も上限に含める。
2. 実時間で OpenAI に進め、確定正常500で停止し、会話と記憶比較資料および after-500 を確定する。ローカルの利用権と停止証拠を得られなければその時点で待機。500は再実行しない。
3. 住人別差分を承認した設定版へ切替。既存の記憶・経験、公開履歴、元気、世界設定を照合する。互換性不足や旧モデルに束縛された未解決の記憶処理は明示復旧まで停止する。ローカル上限を別途確認し、絶対目標600まで進める。after-600 と完全性判定を保存する。
4. 中断時は journal と DB の確定境界・予算・資源を照合し、承認済みの残目標から再開する。元チェックポイントから分岐する場合は新 trial とし消費を引き継ぐ。強制終了や timeout は送信不存在、リモート停止、無課金の証拠にしない。

### 評価の出力

- 会話の自然さ、人格一貫性、話題多様性、反復、沈黙・発話分布を、会話窓・住人・季節性のある時系列情報とともに保存。自己言及と他住人混同を採点する。
- 記憶は前要約＋対象経験を原本として、保持・部分保持・矛盾・欠落、根拠のない追加、圧縮率、成功/失敗を job ごとに報告。欠損と未採点を別表示する。
- 変更前後の等長窓（初期案は最後/最初の各100正常ターン）で出来事の想起、人格、話題や関係の継続を比較する。モデル別 latency と token 根拠、キャッシュ・設定・失敗も添える。この一試行には時系列と接続先も変わるため、品質差をモデルの因果効果と解釈するには別途、同じ after-500 を使った対照分岐と複数試行が必要。
- ルーブリック版・対象 ID・データ範囲・欠落件数・評価者・入力 digest と根拠を保存。初回はローカル集計と人手のブラインド評価。外部評価器への送信は別の許可・上限。[既存採点](REUSE_STRATEGY.md)
