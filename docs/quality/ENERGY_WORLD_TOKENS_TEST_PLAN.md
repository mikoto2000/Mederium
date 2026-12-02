# 元気・世界token cap 受入試験計画

R29〜32 / AC77〜94。[正本契約](../design/ENERGY_WORLD_TOKENS.md)。C0は試験計画の整合性検査だけ。以下の製品試験はC1〜C5でRed→Greenを記録し、実行SHA/PR/mainを紐付ける。

| AC | 主な検証（境界・失敗を含む） | 主Phase |
|---|---|---|
| AC77 | 未確定block、有限日/月/Manualと明示Uncapped、cap途中増減/切替でC/H保持、モデル変更でresetなし | C1 |
| AC78 | input+output/内数cache・reasoning、部分/無効/未知usage、Reported優先/Tokenizer/保守推定、隠れたoutputのUnknown、上界なし送信禁止 | C1/C3 |
| AC79 | 世界+本人atomic reserve、同時cohort、重複execution拒否、send intent/claim、通信await中transactionなし、revision/資格/route変更取消 | C1/C3 |
| AC80 | 未送信証明のみ解放、送信/本文/usage/口座別結果独立、response消失/精算失敗/再起動hold保持、超過全量計上・修正上界と明示reviewなし解除禁止、承認新ID/旧hold保全 | C1/C3 |
| AC81 | 日/月半開/DST/Manual一回更新、繰越なし/欠落period大量付与なし、途中timezone、逆行/60s乖離/再起動確認、old hold guard | C1 |
| AC82 | cohort不足で全員無送信Dormant、intent保持時だけrefill/increase再開、明示pause/stop/step/restartは開始なし、theme/care受理・元記憶/行動保持 | C1/C3 |
| AC83 | stamina5段階/空SOUL3/不正Pending、接続/予算なし保留、明示retry新ID、worldだけ消費、CAS一回確定、モデル/restartで不変 | C2/C3 |
| AC84 | 5容量/使用量消費、hold/超過/正の小元気、R>capacityの準備エラー、回復でworld増額なし、fatigue75/50/25ちょうどと前後、LLMに内部数値なし | C2/C3 |
| AC85 | 全3活気のNORMAL/REST/MAINTENANCE、本人排他、他者一回・speaker恩恵・提供者自己除外、不在なし、0回復、失敗/中断/停止/休眠なし | C2/C3 |
| AC86 | user care25%最大基準/上限、不在含む/Pending除外、同command再送二重なし、ターン中受理後境界、停止/休眠で可、LLM/経験/世界予算なし | C2/C3 |
| AC87 | decision-v4必須5key/null pair/同本文kindだけ変更拒否/長文/余計key/重複、Keep/未設定NORMAL、utterance本人staging、意味評価は別 | C2/C3 |
| AC88 | 確率参加なし/適格全員独立、post-settle精密比×desire・正の候補保持、応答順不変、最大一発話/全false沈黙、失敗再抽選なし | C3 |
| AC89 | normal turn+action+経験+回復atomic、duplicate commit/crash/rollback二重なし、一部失敗全員回復なし、全低元気witness/世界不足区別、他者秘密/未確定非混入、正常沈黙入力維持 | C3 |
| AC90 | 既存世界観/狭幅、WORLD/SOUL閲覧、world設定/ゲージ/評価保留/簡単care/Dormant、%/容量/内部enumが本文/ARIA/hidden/dataへ非混入、旧money/Requests欄なし、IMP042/046/047回帰 | C4 |
| AC91 | threshold境界/ONOFF/Uncapped、period/revision receipt/同値保存/restart重複なし、明示変更再arm、alertで停止なし | C4 |
| AC92 | world/期間/接続model集計とrequest snapshots、現在cap別枠、Measured/推定/Unknownを0化しない、別scope接続試験、CSV UTF-8/quote/改行/formula攻撃/禁止情報非混入 | C4 |
| AC93 | diagnostic-dev限定/normal入口なし、既存Inspector保持、全指定記録/関連ID、queue/file/record bounds/rotation/drop/closed stderr/破損末尾、追加LLM/RNGなし/観測OFFON一致、profileに私的値なし | C5 |
| AC94 | G2別保存先/旧ファイル・キー非破壊/起動Paused/schema未来拒否、500正常turn長期Fake、A同条件比較と追加複数人条件、実LLM未実行/有限Alpha計画 | C3/C5 |

通常のunit/engine試験はI/Oなし。adapterは固定HTTP/TLS fixtures、SQLiteは一時DBとfailpoint/再open、clock/RNG/LLM/ストレージportを差替える。通常版のDOM/CSV/IPCには個別reason/Memory/内部kind/capacityや認証文字列を入れない。DEVの理由もcredential echo検査通過後だけ記録する。

G1〜G6/既存Tauri registry・権限/CSP/資格情報・transport・MemoryHeadの回帰を標準local CIへ含める。旧金額/方式の試験は廃止箇所を明記し、生きた安全条件を新token試験へ移す。件数合わせの同型テストや有料API接続はしない。

合格証跡はフェーズ別RUN_RESULTSとCI manifest、自己レビュー/第三者レビュー/未検証を分離する。実モデルの生活リズム/意味的秘密/反復/品質はこのFake試験の合格から導かない。


## C5 R15/R29〜32・AC93〜94の実証と最終CI

[実装/局所結果](../verification/resource-diagnostics/RUN_RESULTS.md)、[500正常turn/回復1500/care50](../verification/resource-diagnostics/LONG_RUN.json)、[コード118369bの有限性能正本](../verification/resource-diagnostics/PERFORMANCE.md)、[実行しない有限Alpha計画](../verification/resource-diagnostics/ALPHA_PLAN.md)。実Native pipelineを生I/OだけFakeにして、追加LLM/GameClock/RNGなし・ON/OFF/実worker書込失敗の不変性、Unknown/失敗終端、モデルrevision/期間/明示停止、短い所有OS資格情報echo除外を検証する。通常/診断/InspectorのDebug・Releaseと型/IPC/実binary分離を、従来回帰を含む65項目の最終CIへ組み込む。

合格の現在値は最終CI対象SHAとmain回帰/cleanupを[記録](../verification/resource-diagnostics/RUN_RESULTS.md)で確認し、局所試験を未実施の最終CIや全ACの合格へ読み替えない。全員不足後の活動再開はturn番号で照合し、Unknown/欠損/過去理由を現在状態や0から推測補完しない。実LLM品質・自然な生活リズム・全OS/配布GUIは未検証。
