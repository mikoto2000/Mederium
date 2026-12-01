# C3b-2 登録・公開DTO・製品入口のG2切替

専用codex/resource-app-cutover、base main411f057（PR43/44のCI/main回帰/cleanup後）。R29〜R32、AC83/90/94の部分証拠、ADR0020、IMP-031/043。実API・有料LLMなし。[計画](../../development/ENERGY_WORLD_TOKENS_PLAN.md)。

## 断面1: 通常画面の許可リストDTO

EnergyGaugeとplayer_snapshotの未定義API Redをそれぞれ確認し、Nativeの元気から表示比と定性的な段階だけを作るDTO、同一read transactionで定義・公開住人・参加・公開履歴を読むprojectionを追加した。内面・Memory・評価理由・元気raw/capacity/level・活動kindをSerializeしない。モデルprofileも旧課金分類を含まない型へ射影する。ゲージは保留控除後のavailableと固定capacityを使う既存domainを参照し、Reactにルールを移さない。

2件の試験で、異なるcapacityでも同じ表示比、Pending、負残高、Selfイベント・未定義種別・公開payloadの余分な理由を非公開にすること、snapshotが実行/intentを作らないことを確認。Native lib Clippy/空白検査成功。新依存なし。OSキー/HTTPなし。製品入口とIPCはこの断面ではまだ旧Alphaのまま。登録時一回評価・管理操作・必要UI・App/Power/Inspectorの原子的切替と全CIは未完了であり、C3全体/IMP完了ではない。
