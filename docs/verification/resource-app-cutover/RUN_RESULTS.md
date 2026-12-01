# C3b-2 登録・公開DTO・製品入口のG2切替

専用codex/resource-app-cutover、base main411f057（PR43/44のCI/main回帰/cleanup後）。R29〜R32、AC83/90/94の部分証拠、ADR0020、IMP-031/043。実API・有料LLMなし。[計画](../../development/ENERGY_WORLD_TOKENS_PLAN.md)。

## 断面1: 通常画面の許可リストDTO

EnergyGaugeとplayer_snapshotの未定義API Redをそれぞれ確認し、Nativeの元気から表示比と定性的な段階だけを作るDTO、同一read transactionで定義・公開住人・参加・公開履歴を読むprojectionを追加した。内面・Memory・評価理由・元気raw/capacity/level・活動kindをSerializeしない。モデルprofileも旧課金分類を含まない型へ射影する。ゲージは保留控除後のavailableと固定capacityを使う既存domainを参照し、Reactにルールを移さない。

2件の試験で、異なるcapacityでも同じ表示比、Pending、負残高、Selfイベント・未定義種別・公開payloadの余分な理由を非公開にすること、snapshotが実行/intentを作らないことを確認。Native lib Clippy/空白検査成功。新依存なし。OSキー/HTTPなし。製品入口とIPCはこの断面ではまだ旧Alphaのまま。登録時一回評価・管理操作・必要UI・App/Power/Inspectorの原子的切替と全CIは未完了であり、C3全体/IMP完了ではない。


## 断面2: 登録の明示確認と一回だけの評価

未定義Driver APIのRedから、登録定義/Pending/command receiptを同一transactionで保存し、最初の呼出しの確認だけを現在のNative readinessへ結合した。通常保存・起動・後日の設定変更・同command再送は評価を起動しない。設定不足ならPendingで保存し、有効な評価が受信済みならusage Unknownや超過時のgatewayエラーでも保存済みAssessedを正本にする。開始intentを作らず、必要な評価は共通停止中lease/時計/network/取消しと既存Native Staminaの計数・新R・一回claim・精算を使う。テスト差替えはcfg(test)だけでrendererへ公開しない。

登録再送/確認変更拒否/別command重複拒否/通常rename後Pending維持の試験1件、Pending書込み障害のatomic rollbackと設定不足で計数/生成0の試験1件、公開DTO2件が成功。固定localhost TLS追加1件は既知/Unknown/超過の3ケース・HTTP6回で、各登録のmetadata claim1/生成claim1/評価attempt1、空SOULの実応答level3/full固定capacity、再送0、Paused/intent0を確認した。WorldはそれぞれC40/H0、C0/H53、C1200/H0を保持する。既存6ケースのNative Stamina試験を置換せず追加した。

Native全targets Clippyと空白検査が成功。テストfixture初回のArc所有権と定数SQLの型誤りは修正して再確認。新依存・実LLM/有料API・OSキー/信頼設定変更なし。実OS watcherを含む全体経路ではなく、同じNative gatewayと固定TLSの証拠。App/Power/Inspector/IPC/UIの切替・最新全CIは引き続き未完了。
