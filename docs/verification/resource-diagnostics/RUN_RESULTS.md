# C5: DEV診断・長時間・性能・有限Alpha計画

base main `cfbe627ed0e58dc8f672f5bed82c05f5be180030`。R29〜32/AC77〜94・IMP-043/006/007/026/031・ADR0020。C4のPR57は全48CIとmain回帰/通常cleanupまで完了し、本worktreeの最初の文書追補で正本へ記録する。

## 実装と受け入れの範囲

- diagnostic-dev限定で現在のApplication/ResourceDriver/通常画面を使う。独立identifier dev.mederium.simulation、DB/cache/lock/OSキーを通常版・read-only Memory InspectorからDebug/Releaseとも分離する。
- 型付きDEV JSONLへ検証済み持続力理由、元気/回復/行動種別/本人疲労、判断省略/意思/欲求/実抽選値、用途別usage/世界予約精算/Unknown/休眠再開safe codeを記録する。通常buildに型・writer・診断入口を含めず、profileは従来のmetadata-only。
- 有限queue256/record16KiB/file8MiB×4、nonblocking/drop/sequence/開始終了/静的警告。ログ故障でcommitや送信可否を変更しない。追加LLM・GameClock・GameRNG消費なし、prompt/生応答/Memory/資格情報/URL/生errorなし。
- 現在のNative cycleと実count/parser/ledger/turn/Memoryを通す決定的Fakeで最低500正常commitを検証。SQL seed/管理/失敗/休眠step/旧Alpha/stub Completedは正常ターンへ数えない。5持続力・3活気・活動/休息/他者効果/care/不在/全員元気不足/世界cap/Unknown復旧/Memory/モデル変更/reopenを扱う。
- trace/profile有無・欠損故障で意味結果/会計/LLM/RNG不変を確認する。Phase Aと可能な限り同条件のDebug/Release比較を、他CIやbuildと並行せず実測し、比較条件の差と実LLM未検証を明記する。
- 実APIを送信しない有限Alpha評価計画を作る。固定モデル/能力/料金/計数料金/期限/人数/回数/出力/tokenと見積金額/Unknown停止/自動再送なしを明示し、実行は別途明示許可を要する。product token capを料金保証にしない。

## 現在の状態

この文書追補時点ではC5製品コード・500正常turn・性能計測・全CI/PR統合は未着手。新規依存0、実API/LLM0。IMP-043/031は採用/実装中、IMP-026は採用/一部実装済みを維持する。IMP-006/007の既存残作業全体を今回の限定診断だけで完了扱いしない。


## 診断ビルドの保存先分離

[PR58](https://github.com/mikoto2000/Mederium/pull/58)。feature/configがないRed2件を確認し、diagnostic-dev（app-shellを使用）とmederium-diagnostic-dev入口を追加した。入口は既存Application::runを呼び、通常と同じfrontend/commands/CSPを使う。固定identifier dev.mederium.simulation、DEVと分かるタイトルで、実行時の任意ビルド選択はない。既存Memory Inspectorとの同時buildは既存app-shell/Inspector compile_errorで拒否する。

Debugはdev.mederium.simulation/worktrees/<build ID>、Releaseは固定identifierのapp領域を使う。OSキーはMederium.Simulation.Generation2（DebugはWorktree ID付き）で、通常/Inspector/旧世代の値を読まない。既存ファイルやキーの移行/コピー/削除は行わない。

構造2件と実Tauri contextのDB/config/local/cache/log分離1件、実registry4件、OSキーストアnamespace定数1件が成功した。既存の通常identifier固定テストは診断feature時だけ別の固定値を検証し、通常版の期待値は維持する。通常に戻したregistry3件・起動契約3件も成功し、全診断targetのNative Clippyは警告0。npm公式registryでのci/buildも成功した。通常registry/保存先を診断版へ流用する不足を実検証で見逃していない。

これは分離基盤までの実装で、writer/診断観測/500正常turn/Release全検証/性能/全CIと統合は継続中。現時点で診断ログ完成や依頼全体完了とは扱わない。新規依存0、実API/LLM0。
