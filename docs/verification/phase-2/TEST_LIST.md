# Phase 2 テストリスト

base: Phase 1 merge `4abea33`。R02/R03/R04/R06/R07/R10、AC02/03/04/06/07/10/27/28/32、C01/02/05/06/09/10/30/31を対象とする。

1. 固定時計: 180秒、600秒推論、重複なし、埋め合わせなし、沈黙継続。
2. 固定乱数: 元気率参加、判断精算後の重み、順序非依存、連続同一話者、最大1発話、失敗後再抽選なし。
3. lifecycle: pause/stop/sleep/crashでrun_intent解除、guard全入口、BudgetWaiting管理適用、全退出停止。
4. 単一actor: 推論中も操作受理、新規送信禁止、永続FIFO・対象revision・依存失敗、turn安全境界。
5. DB: publication_pendingは実turnだけで公開、テーマで履歴不変、公開/在席経験/確定発話を原子的記録。途中crashの確定範囲保全、未知推論再送0。
6. 本人投影: 同一公開snapshot、直近本人経験のみ、他者SOUL/理由/不在/技術情報不在。budget0の在席者も公開経験を取得。
7. 実UI: 明示mock/有限予算、サンプル参加、timeline/元気/活動/沈黙/待機/controls/theme。
8. G2: Windows実sleep通知・推論/commitとの競合、復帰Paused。注入試験と実OS試験を区別し、未達なら自動連続実行は解放しない。

各項目を短いRed→Greenで実装し、実行結果・未検証・セキュリティレビューを記録する。実LLMは呼ばない。
