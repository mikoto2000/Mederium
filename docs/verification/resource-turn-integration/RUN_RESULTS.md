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


再起動の実際のRed（Evaluatingが残る）→G2専用openの排他OS lock下で、未送信の証明/Unknown/保存候補を区別した復旧を追加。通信しないまま旧予約を取消すか、送信済みMissingをUnknownで保持し、既知usageは独立口座へ精算、持続力候補は再送なしに一回確定する。候補有効・usage Unknownでも確定し、世界Hは保持。再openで元気を満タンへ戻さない。汎用ResourceLedgerのpool openへ自動復旧を追加していない。

未完ターンをInterruptedにし、checkpointをPaused/intent=falseへ一transactionで保存。正常経験/自律回復/新しい生成要求を作らず、受理済みテーマを保持する。careが再起動後に適用されない追加Red→全既知コスト精算後の安全境界で一度だけqueueを適用。判断の7tokenを先に引いた後のcare creditが7となる順序と再open冪等を確認した。起動復旧2件（持続力4断面、care有無）・G2保存3件・Native Clippyが成功。

起動復旧は既存のMemory head/source/candidateを初期化せず保持する。未完Memory jobの新adapter結合・独立候補後処理・明示復旧、通常ターンの原子commit/回復、OSキーnamespace、製品起動/driver/Native通信は未完了であり、これらの合格には読み替えない。実LLM/有料APIなし。


キーnamespaceの旧値が残る実際のRed→Generation2を含む固定serviceへ変更し、通常版/InspectorとDebugのworktree digestを分離した。Releaseはsource checkoutを実行時に参照せず固定namespaceを使う。旧serviceの読込/削除/コピー/fallbackを追加していない。headless native buildにもbuild時のworktree IDを埋め込む。通常/Inspector各Debug・Releaseの4構成でnamespace試験成功、OS資格情報への実アクセスは0。

build scriptの実依存sha2をCargo外のrustcで解決できない既存起動fixtureの失敗も確認した。fixtureはCargo --locked --offline --message-format=jsonで得た実際のheadless build artifactを実行する形へ変更し、stub依存や固定artifact推測を避けた。Windows/Android/iOS/Linuxというtarget入力でWindows linker flagの有無を確認する起動3件が成功（他OS製品実行の証拠ではない）。Native Clippy/製品境界/空白も成功。標準local CIにDEV Debug/Release・通常Releaseのnamespace確認3項目を追加し、C3標準は現時点51項目。全51項目の実行と製品のG2起動切替はこれからであり、C2の48件記録を変更しない。新依存なし。


通常ターンのNative API未定義Red→同一poolで凍結した本人Memory/公開行動/定性的疲労から判断contextを準備し、全適格者分の世界・元気予約とターン開始を一transactionにした。全員分が入らない場合は一人分も予約せずDormant、全員元気不足の場合は安全な最小判断Rが世界予算に収まる証拠がある場合だけ無推論ターンを開始する。証拠は生成要求や0usageに変換しない。元気容量を超える要求は準備エラーとする。

正常沈黙で公開イベント・本人経験・活動本文/kind・終端・排他的な回復receiptを一括確定する。最後の回復書込を故障させると全正常変更がrollbackし、既知usage/精算済み元気と未消化テーマは残る。最終停止境界での取消もrollbackしてInterruptedに確定し、再確定は冪等。精算済みでも上限違反guardを迂回して確定できる追加Redを確認し、世界guardを最終transaction内でも検証した。未使用の安全上限による回復証拠にも、過去の契約改訂floorを適用する。

この段階のG2ターン5件は正常沈黙・全員予約不足・無推論回復・書込故障・上限違反・最終取消を検証する。発話予約/実gateway、Memory wave、製品driver/起動の切替は未完了。旧driverからはまだ使用されない。実LLM/有料APIなし、新依存なし。


発話予約API未定義Red→純engineが選んだ一人だけに、世界・元気を同一transactionで予約するNative portを追加した。非当選者・二重発話・別turn・prompt不一致・判断時の設定/記憶/契約/route/credential snapshot不一致を拒否し、全必須判断の有効結果と最新独立精算を要求する。発話の成功後も同じ当選者の予約との対応を確定時に検証する。port単独はHTTP送信権限ではない。

G2ターン7件成功。正常発話で25token実消費（判断7×2＋発話11）、発話者の本人REST回復はなし・他者MAINTENANCE回復だけ5000を確認した。一件の必須判断不正では全体Failed、発話/通常経験/行動変更/自律回復なし、既知コスト14と受理済みテーマを保持。実gateway/driverの切替・Memory waveとC4/C5は未完了。


中間回帰（4b4f9e7からビルドしたworkspaceバイナリ）: Rust 622 passed / 0 failed / 15 ignored。既定sandboxではlocalhost HTTP接続9件がConnect/Unknownとなったため、外部LLMなしのローカル接続を許可して同じworkspace試験を再実行し成功した。後続の表示名差分と最終51項目の証拠には流用しない。

モデル表示名のフィールド欠落Red→NativeRequestFactsへ必須の不変modelNameを追加し、IDとは別に保存する。名称変更で既存identityが変わらず、新identityとの差が残ること、空白/制御文字/過長の表示名拒否を確認。発話予約でも判断時の表示名との一致を要求する。更新したfixtureで資源43/G2ターン7/起動復旧2/持続力12件が成功。履歴UIとCSVはC4でこの凍結値を読む。新依存/実LLM呼出しなし。


resource payload未定義Red→decision-v4/utterance-v3を新engineの明示allowlistから凍結し、計数・生成のmodel/messagesを同じResponsesPayloadへ固定した。数値元気/容量/比率/kind/他者SOUL・内面/routing IDを入力へ足さず、本人の定性的疲労・有効な公開活動・本人の経験だけを使う。持続力入力はSOULだけ。安全上限portは完全な生成wire bytesを受け取り、reasoningを含む総出力上界が未証明なら拒否する。2件成功。これらは構造上のpayload/条件付き算術であり、計数値/生成/送信の承認ではない。Nativeでの実計数claim・catalog/route/keyのfresh bindingは後続。
