# Phase C3 個別判断・原子ターン・G2実行切替

base mainf04e72e、専用codex/resource-turn-integration。[Draft PR41](https://github.com/mikoto2000/Mederium/pull/41)。A/B/C0/C1/C2の通常merge/main回帰/cleanup後に開始。R29〜31/AC78〜89・94/ADR0020/IMP-043・031・032。実LLM/有料APIなし。

## 短いTDDと現在位置

resource lottery未定義Red→純domain4件Green。重みは欲求×精算後available/固定capacityをchecked u128の容量LCMで厳密に整数化する。1tokenだけの正の候補、本人hold、異なる保存済み容量、応答順に依存しないID順、全false/0/予約不可の除外、重複・範囲外・overflow拒否を確認。乱数や参加抽選はこのportに持たない。domain all-targets Clippy成功、新依存なし。

実engine/Native/HTTP/起動/UIはまだ旧経路。全適格者の個別判断・一部失敗による全体Failed・正常commitと回復/care境界、同一poolのcatalog/記憶/資源、実native factsとG1〜G6、G2保存先/キー分離・起動Pausedをこれから結合する。C4のUI/旧撤去、C5の診断・長時間・性能は後続。局所算術試験を製品全体の完了とは扱わない。

C2記録のAC84〜87説明対応のずれを正本試験計画に従って訂正した。C2の実装・試験・総受入範囲は変えていない。IMP-031は採用を維持し、対応状況だけを設計済みから実装中へ更新した。

u128抽選sampler未定義Red→既存の小さなboundは同じu64 samplerへ委譲し、広いboundは独立した2wordを合わせてrejection samplingする。modulo bias、上位bit切捨て、OS失敗のfallback、故障した乱数源の無限loopを避け、乱数試験2件とengine全target Clippyが成功。実turnへの接続はまだ行っていない。


resource_turn未定義Red→新しい純engine7件Green。参加drawなしで全適格者へ個別contextを作り、必須判断の一件失敗でも全体Failed/再抽選なし/通常行動・経験なしとする。型付きcontextは本人SOUL・定性的fatigue・本人stagingと他者の確定公開行動だけを持ち、kind/元気数値を持たない。post-settle厳密比の候補、全falseの正常沈黙、発話失敗・未公開中断、重複/不足応答とkind-only変更を確認。判断用contextのfatigueが応答記録後に変わる追加Redから、判断snapshotと発話用post-decisionを分離した。既存Memoryの経験allowlistへ公開行動本文だけを写し、kindを入れない。

現時点は新engineが局所Greenで、旧driver/起動/native gatewayからは未接続。資源口座・正常commit/回復/careと同一poolへの結合、実際のnative payload・権限・G2切替/旧入口遮断は引き続き未完了。engine全target Clippy・製品境界・文書・台帳12件成功、新依存なし。


Generation2Store未定義Red→同一resource poolへcatalog/管理/ターン/Memory/経路・資格情報metadataの新規logical schema1を追加。旧の金銭/住人予算/Requests会計表を作らず、旧MIGRATIONSを実行しない。native app-data下generation-2/mederium.dbと同ディレクトリのOS lockを使用し、旧root DBは存在確認だけ。旧DB/WAL/SHMへSQLiteでないsentinelを置き、非読込・非コピー・非破壊と二重open拒否を確認。未来schemaは拒否して元履歴を保持する。

定義の保存とPending資源登録を同transactionにし、Pending insert失敗でagent定義もrollback。WORLD/SOULのraw SQL更新は拒否、名前変更では評価状態/revisionを初期化しない。新規/再open Paused。G2保存3件と既存資源42/世界27/持続力12件、Native lib+G2試験Clippy・製品境界が成功。OSキーnamespaceの実接続、未完turn/Memoryの起動復旧、Native/gateway/製品起動の切替はまだ未実装で、ここまでの保存portを稼働経路の完了としない。
