# 入力計数の限定実API試験

通常製品ではない専用binary。`desktop-shell,custom-protocol,secret-boundary-proof` を明示してbuildする。通常テストとCIは純粋な承認条件/fixture検査だけで、mainや実APIを実行しない。依存の追加はない。

2026-11-29のチャットで限定試験の承認を得た。実行条件は[試験計画](../../docs/verification/phase-3/COUNTED_PROVIDER_TRIAL.md)。有効なJSONがあるだけではエージェントへの利用許可にならず、対応する明示承認を別に要する。旧LAN許可は使用しない。

## 制約

公式 `https://api.openai.com/v1` と固定snapshot `gpt-5.4-mini-2026-03-17` のみ。HTTPは計数1回と生成1回、直列、自動retryなし。生成は入力計数1024以下・最大出力128（reasoning含む）で、全体4金額口座は各0.002 USD、接続確認活動は有限2回。同じ通信の制約なので4倍の費用枠ではない。

新しいDB/browser profile・専用connection UUIDだけを作る。キーは通常のset-onlyフォームへ利用者が手動入力し、OS保管する。CLI引数/環境変数/manifest/fixtureへキーを渡さない。保管後にネイティブの経路同意、計数見積り、上限内の新しい生成承認を一度だけ行う。UIから別の実推論は起動できない。通常のG1 browser readbackと所有windowのG2 power通知を使い、電源epoch・経路・期限・閉じる操作で中断する。キー入力待ちも30分に含む。

終了時は送信済み事実・Unknownを保存し、試験専用キーを削除する。result.jsonはnumeric会計/状態/cleanup確認のみで本文・キー・hashを含まない。cleanupが未確認なら成功としない。同じmanifestのdirectoryは作成済みとなり、再実行を拒否する。途中失敗でも自動的に新ID・新予約へ差し替えない。

## 操作

1. 最新clean HEADのローカルCIとレビューを済ませる。
2. 明示承認の範囲を確認し、開始直前にprivateなmanifestを作る。`starts_at_ms`から`expires_at_ms`まで最大1,800,000ms。evidence_directoryは絶対パスの未作成ディレクトリとする。
3. `mederium-counted-proof --authorized-trial <manifestの絶対パス>` を一度だけ起動する。
4. 利用者が接続先画面の試験専用接続へキーを入力・OS保管すると試験が開始する。キー入力中は画面captureを行わない。新規キー発行やアカウント設定変更を自動化しない。
5. result.jsonと実績、専用キーcleanupを確認する。結果不足・失効・Unknownは保持し、通常製品のgateを開かない。

manifest schemaはmain.rsのApproval（未知field拒否）。authorized、approval_id、endpoint、model、max_http_requests=2、max_generations=1、max_output_tokens=128、max_money_nano_usd=2000000、starts_at_ms、expires_at_ms、standard_nonregional_pricing=true、evidence_directoryだけを持つ。キーfieldはない。
