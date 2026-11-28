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
