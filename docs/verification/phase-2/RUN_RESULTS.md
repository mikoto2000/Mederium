# Phase 2 実行記録（作業中）

base: `4abea33`、専用branch `codex/phase-2-turn-driver`。実LLM/実キー/有料APIは使用しない。

## 最初のRed→Green

`cargo test -p mederium-domain --test turn_control --offline`は未実装の`turn` module不在で失敗。純粋なScheduler/参加抽選/発話者選定を実装して8 PASS。

- 180秒、600秒推論中の重複拒否、完了後一回だけ開始、短いturnの残り待機。
- 沈黙継続、pause後の編集で自動再開しない、active中のpause/stop優先。
- BudgetWaitingの意図/guard条件、全退出、sleep/復旧の明示開始。
- 時計巻戻り・加算overflowで新規送信禁止。
- 判断後energyで重みを計算。100で割って切り捨てず正の小重量を保持し、agent ID順で応答到着順に依存しない。候補重複/値域拒否、ゼロ重みは沈黙。

この段階は純粋ルールのみ。native actor/DB/実OS sleep/UIは未検証・未実装であり、G2達成や自動連続実行解放を意味しない。

`cargo test -p mederium-engine --test turn_machine --offline`: `turn` module不在のRedを確認後、凍結snapshot・本人投影・判断結果確定・一回の抽選/一回の生成を実装して6 PASS。応答到着順反転、他者SOUL/経験sentinel、判断/生成失敗と沈黙の区別、budget0、interrupt後の生成禁止を確認。技術失敗から本人の理由を生成しない。

Phase 1の終了確認: [PR #5](https://github.com/mikoto2000/Mederium/pull/5)は通常merge `4abea33`。同commitのWindows製品CI・P0回帰・文書CIと、local mainのRust/React/format/build/文書/境界検査がPASS。専用worktreeとlocal branchは削除済み。G1/G2残条件は維持する。

SQLiteターン保存: 未実装methodのRedを確認。テーマ/入退出の公開待ち、実turn開始、公開経験/本人経験、確定結果を実装。最初は「LLM executionなしの途中turn」を初回扱いでStoppedへ復元する1件が失敗し、turn履歴も検査するよう修正後、統合3 PASS。terminal commitの同結果冪等/異結果拒否、重複ID/重複active turn拒否、在席budget0の公開経験、不在者へ経験を渡さないことを確認。

追加のDB trigger障害試験1 PASS: 私的判断eventを挿入した後の公開event保存で失敗させ、本人経験・公開・turn終端のすべてがrollbackされる。先に確定した公開待ち移送は保全される。P2/P3の直近本人経験は最大100経験turnへ有限に限定する暫定経路で、P4のactive memory/圧縮範囲にはまだ対応しない。

設定の永続FIFO: 未実装Change/queueのRedを確認し、5種類の設定変更についてaccepted/applied revision・preview・command結果を保存。最初はpendingだけがあるDBを初回起動扱いする1件が失敗し、pending履歴も復旧条件へ追加後、queue統合4 PASS/既存configuration4 PASS。active turn中の受理と適用禁止、再open後Pausedでの適用、同ID同内容の冪等/別内容拒否、対象別競合、失敗chainと無関係targetの続行、明示rebaseでrevision1→4を確認。SQLは閉じた列挙から選ぶ静的文字列とbindだけとし、任意SQLを受け付けない。キー登録はdurable payloadに含めない。

間隔編集は`set_interval`不在のRed→Green後、Scheduler9 PASS。active中の編集を拒否し、適用後の待機はmax(前開始+新間隔,前完了)、Pausedは再開しない。Clippy全target（desktop-shellなし）はPASS。native command/UIはまだPhase 1のままで、これらの内部経路は未接続。

参加/退出/テーマ/モック補充はChange variant不在のRed→Green。管理境界だけで適用し、公開は実turnまで待つ。初回の明示参加はmock専用口座へ100回を付与し、退出/再参加では増やさない。補充は正の有限deltaで、基本容量/保留を変更しない。誤ったagent IDが境界全体をStorageエラーにするRedを追加し、当該操作だけRejectedにする修正後、management6/turn_storage3 PASS。

乱数portは失敗を返せる型へ変更。範囲抽選の未実装/型不一致Redを確認後、rejection samplingを追加して1 PASS。範囲0・OS失敗・偏りを生む値の棄却・故障源の有限128回打切り・bound1を検証。固定値やUUIDへ自動fallbackしない。
