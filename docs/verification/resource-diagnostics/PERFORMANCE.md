# C5 性能比較（最終有限Fake / 実LLMなし）

対象コード`118369be99fb58fe1ead658a339a8b61d4749e37`。rustc 1.99.1 (58cf8f9c3 2026-10-13) / Windows x64。Debug/Releaseそれぞれ5fresh round×10正常turn×profile/診断の4条件。全400正常turn、生成800/count metadata800に、計測外の初期評価40/metadata40がある。実HTTP/有料API0。他のbuild/CI/benchmarkを並行していない。[全raw値・hash・span集計](PERFORMANCE.json)。

## 条件と限界

現行diagnostic-devビルドで通常と同じResourceDriver→Native cycle→count/generation/parser/予約/独立精算/Memory判定/原子commitを通し、生I/OだけをFakeにした。SQLite memory・1在席/持続力3・入力37/出力3・最大出力512/context4096、全員ではなくこの1人が毎回発話希望し、10正常発話を確定する。個別判断10/発話10、圧縮0。GameClock/SplitMix64を固定し、1roundの実RNGは10words。初期設定/持続力評価/log開始/終了待ち/時計の180000ms前進は測定外。外側Instantの各tick時間をturn全体とし、親子spanの合計で置換しない。

Phase Aの正本は[旧ベースライン](../performance-profile/RUN_RESULTS.md)。同じ5×10・1在席・SQLite memory・即時Fake・圧縮0に揃えたが、旧DemoGatewayは現行Nativeのcount・frozen source/route/credentialの検証・metadata台帳等を通っていない。現行は各50turnに通常生成100/metadata100、初期評価5/metadata5は別枠。旧値との差を元気ルール単独の回帰・実HTTP速度・請求額・省コスト効果と解釈しない。現行のtrace OFFもdiagnostic-devのcompiled checksを含み、通常Releaseの実動作と除外は別CIで検証する。各条件で公開結果/E/World/実RNG/Clock読取回数が一致した。

## 外側tickの実測

| 世代/条件 | p50 µs | p95 µs | mean µs | 正常turn | 通常生成 | metadata | 圧縮 |
|---|---:|---:|---:|---:|---:|---:|---:|
| Phase A debug profile False | 30021 | 32851 | 29483 | 50 | 100 | 別計測なし | 0 |
| Phase A debug profile True | 29981 | 31984 | 29929 | 50 | 100 | 別計測なし | 0 |
| Phase A release profile False | 30409 | 31740 | 29752 | 50 | 100 | 別計測なし | 0 |
| Phase A release profile True | 30911 | 31763 | 30522 | 50 | 100 | 別計測なし | 0 |
| G2 debug profile False / trace False | 186493 | 216615 | 186972 | 50 | 100 | 100 | 0 |
| G2 debug profile False / trace True | 202523 | 243083 | 203973 | 50 | 100 | 100 | 0 |
| G2 debug profile True / trace False | 199737 | 244915 | 199912 | 50 | 100 | 100 | 0 |
| G2 debug profile True / trace True | 228249 | 330962 | 241155 | 50 | 100 | 100 | 0 |
| G2 release profile False / trace False | 109994 | 125368 | 113257 | 50 | 100 | 100 | 0 |
| G2 release profile False / trace True | 125959 | 142220 | 125598 | 50 | 100 | 100 | 0 |
| G2 release profile True / trace False | 124554 | 181987 | 126931 | 50 | 100 | 100 | 0 |
| G2 release profile True / trace True | 127061 | 189538 | 136084 | 50 | 100 | 100 | 0 |

平均比較（同じ現行経路、単発の有限測定）:

- debug: profileのみ +6.92%, 診断のみ +9.09%, 両方 +28.98%。

- release: profileのみ +12.07%, 診断のみ +10.90%, 両方 +20.16%。

OS/cache/実行順序のばらつきを含む。統計的上限・改善・ゼロ負荷を保証しない。ログdrain自体の終了待ちはtick外で、workerの並行write/任意のDEV読取は有効時の負荷に含む。認証なしのFakeなので実OSキー読取・DNS/TLS/ネットワーク/モデル待ち・GUI・複数人や圧縮時の性能は外挿しない。

## 現行の内訳（profile ON / 診断OFF）

| build | operation | count | p50 µs | p95 µs |
|---|---|---:|---:|---:|
| debug | turn | 50 | 189457 | 233403 |
| debug | tokenCount | 100 | 37644 | 48779 |
| debug | budgetReserve | 100 | 1749 | 2711 |
| debug | budgetSettle | 100 | 1007 | 1687 |
| debug | energySettle | 100 | 1114 | 1832 |
| debug | turnCommit | 50 | 4872 | 8068 |
| debug | energyRecovery | 50 | 251 | 477 |
| release | turn | 50 | 121010 | 174331 |
| release | tokenCount | 100 | 21128 | 33409 |
| release | budgetReserve | 100 | 978 | 1763 |
| release | budgetSettle | 100 | 632 | 1042 |
| release | energySettle | 100 | 678 | 1160 |
| release | turnCommit | 50 | 2616 | 4921 |
| release | energyRecovery | 50 | 129 | 310 |

budgetReserveはNative/Memoryのreserve_turn_in（owner/clock/guardと新World/Eの予約/admission）を含む実区間。呼出側transactionのbegin/commitと全事前準備は別、budgetSettleはWorld、energySettleは元気口座、turnCommitは原子確定、energyRecoveryはその内側の実回復計画/SQLite反映。transactionの最終commit前に回復spanが終わっても、正常確定の証明はterminal receiptで行う。turnはNative cycleで、外側Driver.tick全体との差もある。turnPollはharnessと内側runnerで2境界を記録するため、countをターン数として使わない。llmRequestも親子で重なるため生成数ではない。

判断参加人数はこの比較では変更前後とも1。500ターンの複数人シナリオは判断443/省略1057・全員不足256・圧縮323を別に記録する。これらを1人benchmarkの速度・消費量へ混ぜない。実LLMの品質/トークン量/自然さの確認は[別の有限Alpha計画](ALPHA_PLAN.md)に残る。

## 再実行

他のbuild/CIを終えた状態で、共有targetと有限出力先を設定して以下を一つずつ実行する。通常のCIはbenchmarkをignoredのまま扱い、機能/境界検証と実測を混ぜない。

```powershell
$env:CARGO_TARGET_DIR="F:/project/mederium/.workflow-state/product-target"
$env:CARGO_INCREMENTAL="0"
$env:MEDERIUM_C5_BENCH_DIR="F:/project/mederium/.workflow-state/resource-diagnostics/performance-rerun"
cargo +1.99.1 test -p mederium-desktop --lib --features diagnostic-dev,custom-protocol,tauri/test --locked current_native_profile_benchmark -- --ignored --nocapture
cargo +1.99.1 test --release -p mederium-desktop --lib --features diagnostic-dev,custom-protocol,tauri/test --locked current_native_profile_benchmark -- --ignored --nocapture
```


初回8c5a8beの測定（performance-01）はNativeの予約span不足を集計で検出したため履歴へ分け、118369bの全400ケースをperformance-02で取り直した。初回OFF平均Debug241485/Release123306µsから最終186972/113257µsへも変動したが、変更は計測点の補正であり、この差をルールの性能改善と扱わない。背景負荷・cache・実行順序の影響を分離した実験ではなく、変動の原因も特定していない。今回の平均差を安定した上限や再現保証として提示しない。
