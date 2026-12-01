# Phase A / IMP-041 検証記録

基点main 5327dd265780814b5f2e9615a87b377c11cc06b4。専用worktree/branch codex/imp-041-performance-profile。通常版に私的payloadを渡せない[性能ログ](../../design/PERFORMANCE_PROFILE.md)。関連 R15 / AC70〜72 / ADR0018。実LLMは使用していない。

## TDD

1. writer未定義によるRed→無効時非作成、親子/並行/失敗/中断/秘密非記録のGreen。
2. Fake統合テストはmissing turnでRed→turn/decision/utterance/予約精算/commit計装でGreen。同じ入力の公開イベント種別・消費/保留・RNG呼出し数が一致。
3. 非同期ラッパーを重ねた初案で標準stack overflowを検出。単一Futureをpin射影で保持する方式へ修正し、標準stackでGreen（stack設定変更を最終合格へ使わない）。
4. ログ有限容量、キュー欠損の最終件数、rotation障害隔離、排他的writer、環境subprocessの有効/無効を検証。

## Fake baseline（旧元気・会計・抽選のまま）

Windows x64 / Rust1.99.1 / メモリSQLite / FixedClock・FixedRandom / DemoGateway::immediate / 1在席者、5組×10ターン。各turnのdriver.run_oneをInstantで測り、DB準備と開始controlは除外。実HTTP/GUI/実LLM/記憶圧縮負荷を再現しない。sleep挿入なし。`cargo test -p mederium-desktop --lib profile_mock_baseline --locked -- --ignored --nocapture`。

| 条件 | turns | p50 µs | p95 µs | mean µs | calls | committed summaries |
|---|---|---|---|---|---|---|
| Debug OFF | 50 | 30100 | 40919 | 30107 | 100 | 0 |
| Debug ON | 50 | 30273 | 42064 | 30804 | 100 | 0 |

この一回では平均+2.3%。OS scheduling/キャッシュの影響を含み、改善・劣化の統計的保証ではない。C5で同じFake条件を再実行する。Release値/4構成/最終CIは検証後追記。

## 安全性自己レビュー

固定enum/UUID/整数のみで本文/URL/エラーをwriterへ渡さない。try_sendで業務transactionを待たせず、失敗を固定stderrと未終端/最終lossで識別。シミュレーションRNG・推論gateway・会計契約・通常/DEVのIPC公開は追加/緩和しない。専用ファイルロックで同時writerによる破損を防ぐ。4MiBの全run共通固定リング。既存データは削除しない。新直接依存は既存lockのpin-project-lite0.2.18 (MIT OR Apache-2.0)。独立第三者レビューは未実施。

## 制限・未検証

実LLM/GUI起動・実際の配布exe操作/他OS実機・長時間のディスク枯渇/停電は未検証。File write不能時の障害自体を永続化することは保証できない。runEnd不在/sequence欠落を確認する。UI反映、connect単独、TTFT、full scheduler待機は未計測。DEV read-onlyアプリはturnを実行しない。IMP-006/007全体、Phase B/Cは未完了。

## PRと途中CI

PR [#32](https://github.com/mikoto2000/Mederium/pull/32)。a3641faの全CIはRust workspace/フロントテスト76件/format/observation layout/budget UIが合格した後、DEVの実読込計測等の自己レビュー修正を先に反映するためmodel-confirmation UI段階で中断した。これは最終合格ではなく、修正後HEADで全CIを再実行する。Windows PowerShell5の起動は引数配列の扱いで開始前に失敗、正規実行はPowerShell7のpwshを使用。

## 自己レビュー修正

DEV実読込のmemoryRead欠落を既存read-only試験でRedとして確認し、agents/detail/stepの固定処理名計測へ修正。本文やLimitReached等の私的状態を性能ログへ渡さないassertを追加。入力計数・精算のexecution UUIDを関連付け、並行spanの時間重なりとFake公開本文/話者/sequence/turn番号の同一性も明示検証する。壁時計の参照点が得られない場合は0を合成せず計測起動を無効化する。

警告出力の追加Red: stderr pipeの読み手を閉じたsubprocessで、ログ起動失敗のeprintlnがpanicし起動を失敗させることを再現。警告を失敗無視のwritelnへ置換し、ファイルが出せずstderrも閉じている場合でもstartup成功・既存ファイル保持を検証する。a346173の途中CIもこの修正のため中断し、最終SHAで全CIを再実行する。

14401e8の全CIでは通常/DEVの4ビルドと通常ReleaseのIPC登録が合格後、新規normal-debug-profileのコマンドが既存application::testsのtauri::testを利用するためのtauri/test feature不足でコンパイル失敗した。製品ビルドの失敗ではない。新規4テストコマンドを既存registry試験と同じtauri/test付きへ修正する。4種類の製品ビルド自体はテストfeatureなしで検証する。

## 最終コードの4構成と基準値

製品コード14401e8（以後の変更はCIコマンド/記録とcfg(test)補助の移設のみ）で、通常/DEV×Debug/Releaseのprofile対象試験各10件成功。2件のignoredは直接実行用environment helperと有限baselineであり、helperは有効/無効/閉じたstderrのsubprocessから、baselineは以下のコマンドから実行済み。通常Releaseを含め、共通の実起動関数from_environmentがJSONLを作成し、OFFは作成しない。GUI配布exe操作の合格とは区別する。

CIの同時実行を止めて再測定した正本値（Windows x64 / Rust1.99.1 / 5組×10turn / 1在席者 / SQLite memory / FixedClock/Random / DemoGateway即時）:

| 条件 | turns | p50 µs | p95 µs | mean µs | calls | committed summaries |
|---|---|---|---|---|---|---|
| Debug OFF | 50 | 30021 | 32851 | 29483 | 100 | 0 |
| Debug ON | 50 | 29981 | 31984 | 29929 | 100 | 0 |
| Release OFF | 50 | 30409 | 31740 | 29752 | 100 | 0 |
| Release ON | 50 | 30911 | 31763 | 30522 | 100 | 0 |

```powershell
cargo +1.99.1 test -p mederium-desktop --lib --features app-shell,custom-protocol,tauri/test profile_mock_baseline --locked -- --ignored --nocapture
cargo +1.99.1 test --release -p mederium-desktop --lib --features app-shell,custom-protocol,tauri/test profile_mock_baseline --locked -- --ignored --nocapture
```

平均はDebug約+1.5%、Release約+2.6%。単発の有限計測で統計的な上限や改善を保証しない。計測起動・writer終了待ちは各turn時間の外。LLM通信/GUI/記憶圧縮/rotation時の性能はこのbaselineから評価しない。以前の途中Debug値とCI同時実行中の暫定Release値を最終値へ混ぜない。LLM呼出し回数はexecutions正本から集計し、親子で重なるspanのcount/合計をリクエスト回数/turn実経過と混同しない。

製品境界検査の追加Red: check_product.pyはcfg(test)内も含めsrc配下のstd::process::Commandを禁止するため、環境subprocess補助の配置を検出した。禁止ルールを緩和せず、補助3件をtests/support/profile_environment.rsへ移し、lib.rsのcfg(test)限定moduleから読み込む。製品の実行経路・計測内容は不変。境界検査とprofile対象10件がGreen。以後は変更のないUI入力/試験の成功を479f510から根拠SHA付きで保持し、変更の影響を受けるRust全体・全native build/registry・4構成・Clippy・安全性・文書を最新HEADで実行する。

## 最終受け入れ・main統合

- 実装PR [#32](https://github.com/mikoto2000/Mederium/pull/32)、head `8554c2b833d08e3a8e07cdbecfcb4f933aba5c55`。R15 / AC70〜72 / ADR0018。
- [CI manifest](CI_RESULTS.json): 全47項目を合格。Rust/native全ビルド・登録・4構成計測・Clippy・境界・Mock TLS/native・文書/台帳・隔離検証38項目は最新headで実行。UI9項目は`479f510`の成功を、ui/scripts/npm/TS/Vite/HTMLの入力差分なしを確認し元SHA付きで保持した。最終HEAD/clean一致を確認。
- Hosted workflowsは停止中。READMEの継続ローカルCI運用に従う。個別PRの例外や未実施チェックを合格へ流用していない。自己レビューで重大な未解決指摘なし。独立第三者レビュー・承認は未実施、GitHubレビュー/スレッドなし。
- 既存layout試験の最終stressケースが一度no-resultになり、同じ479f510の一回の再実行で全5ケース成功。geometry失敗や製品UI変更はない。原因を断定せず、既存headless揺らぎとして失敗ログを保持する。
- PR #32はexpected headを固定して通常merge。main `0dc48c8f4310593ed0887ab985c501e427fbb841`をclean fast-forwardし、`git diff --exit-code 8554c2b HEAD`でtree完全一致。
- main回帰: `cargo +1.99.1 test --workspace --locked`、`npm test`（76成功/0失敗）、`python scripts/check_product.py`、`python scripts/check_docs.py`成功。main clean。4 buildは同一treeの上記CIで成功しており、root worktreeの回帰も別に確認した。
- IMP-041の一覧/詳細を採用/完了へ更新。Windows Alphaの計測採用範囲と、配布GUI操作/他OS/実LLM/長時間圧縮の未検証を区別する。IMP-006/007全体は完了にしない。
- この最終記録はmain統合・回帰確認の後に文書のみの追補PRで保存する。追補PR統合/清掃の実結果は同PRとローカル作業記録へ追記する。Phase B/Cは未着手。

実装コミット: `fa890a5` writer、`a3641fa` 計装/仕様、`a346173` DEV読込等、`14401e8` warning障害隔離、`479f510` test feature/最終baseline、`8554c2b` test補助の製品src外への移設。

ローカル証跡は `.workflow-state/imp-041/ci-8554c2b/summary.json` と各step log、main-product-tests.log、main-ui-tests.log、baseline-final-debug.log、baseline-final-release.log、state.md。秘密やユーザーの実会話を含まない。専用worktree削除後もrepository rootに保持する。
