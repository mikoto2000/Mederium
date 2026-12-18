# Phase 4-B1 統合後の Native Fake 回帰

利用者承認済みの統合基点は `a93a52973c1cf8622c7a9566e9910936b4901565`。追跡は Issue #151、統合修正はドラフト PR #152。B1 の正式完了は修正 PR の独立レビューと main 統合後。対象は Windows x64、Rust 1.99.1、合成・オフライン試験。

## 原因と比較

すべて同じ Native Fake の `experiment::integration_contracts::reaches_500_and_600_without_starting_an_extra_native_cycle` を使用。新規の合成試行ごとに同一の定義・注入時計・固定乱数・絶対目標で実行した。試行 ID は互いに独立。

|ツリー|今回の実行結果|
|---|---|
|`44e8ec0` 両 PR 前|PASS。前の2 PR を含まないツリーを専用 worktree でビルドして再実行。|
|`71ae312` #149 のみ|FAIL。元の試験と診断付きの再実行を実施。149ターン目の `tick_offline` が `GateClosed`、H1 は `ResultMissing / MemoryProviderFailed`。|
|`1069fe3` #150 のみ|PASS。前回の独立再レビューでこの SHA から独立ビルドした試験 exe を今回再実行。|
|`a93a529` 統合後|FAIL。統合時に元の試験を2回実行し再現。今回、異常時の診断表示だけを加えたコードで149ターン目、`resource-memory-h1-v1 / ResultMissing / MemoryProviderFailed` を実測。|

最初の異常はターン149の前処理で行う H1 の Responses 生成。旧合成 Fixture は `ownMemorySource` オブジェクトを自由記述要約として処理し、H1 の候補配列はどの生成分岐にも一致せず `InvalidConfiguration` を返した。計数は入力を JSON として読めるため旧 Fixture でも成功する。実際の Fake 送信入口の失敗は、`resource_runner::network_error` が `Transport → Blocked(ProviderFailed)` に分類し、`resource_driver::native` の通常整理前処理で `GateClosed` になる。H1 リセット要求や予算枯渇を示すエラーではない。

最初の応答修正後も二つの境界で Red を確認した。計数・生成の要求分類は従来の object だけを処理しており、凍結 H1 配列は admission の `Unapproved`。台帳を伴わない Native Fake は評点の受理後、ローカル計測1,320相当が上限512を超え `MemorySummaryValidationFailed`。公開会話付きの Python 500＋100 も70候補、2,041バイトの評点を計測すると1,249相当になった。H1 の厳格な結果検証・枠そのものは仕様どおり。

|確認事項|H1 導入で生じた差|
|---|---|
|初期状態と能力|いずれも合成の空初期記憶で、同じ Fake の持続力3と短期・長期レベル1を既存の製品評価から登録。容量は8,000・4,000単位。Fake の試行・住人登録と評価応答は同じ。|
|整理|現行の短期容量をもとに発動する。旧方式の要約リクエストから H1 の凍結候補配列・評点への変更が差。原資料の選定、長期容量、正準本文の生成・確定は製品処理に従う。|
|計数・予約|従来の証跡付き計数・予約・送信意図・精算を使用。#149 の R4 で凍結された正規 H1 Summary 版が追加された。Fake の計数値37と合成 usage 報告は既存契約。|

## 最小修正

`4a388d9` で Red を確認。正規 H1 リクエストの計数は通過し、生成から `InvalidConfiguration` が返る単体テストを追加した。長時間試験は正常ターンの期待値を保ち、異常時にターン番号と記憶ジョブ状態だけを出す。

`5325549` で Green を確認。DEV 専用 `FixtureWire` が正規 H1 の SYSTEM を識別し、候補配列の ID すべてに固定評点3を返す。タイプの異なる入力はそのまま拒否する。固定評点は試験応答に限り、候補決定、評点検証、記憶容量、選定、記憶の確定、会計はいずれも製品処理を通る。通常要約と他用途の合成応答、停止・Unknown・登録・承認・予約・精算、B1 の研究運転拒否を維持。過去ゴールデン、固定旧 Baseline、旧成果物に書き込みなし。

`0e1be88` で admission の Red と、長時間試験で結果失敗を照合する診断を追加。`6c5a51e` は正規 `Summary`・H1 版・SYSTEM・厳格な候補行を `system` と既存の `ownMemorySource` に分類する。計数・生成を同じ方法で束縛し、承認範囲欠落、空配列、余分な欄を拒否する。ループバック TLS 側も対応する評点 JSON を返すため、既存の reasoning 違反試験が H1 の経路を通る。`b8d0964` では合成の沈黙と公開発言の判断理由を共用し、規定の512枠内で評点可能な候補件数になる合成経験にした。発話傾向・公開行動・目標ターン・モデル切替の期待値は試験のまま。

## 回帰と受入

技術判定 **PASS**、独立レビュー提出 **READY**。実行対象のコードは `b8d0964`。B1 の正式完了は PR #152 の独立レビューと main 統合を待つ。

|検証|結果|
|---|---|
|Native Fake 500・600|PASS。500・600で追加ターンなし、正常600・観測24件、公開ページ整合、同一試行のモデル切替、最終 checkpoint の restore と利用量・容量の照合。|
|Python 500＋100|PASS。正常600・観測24件・checkpoint 500/600、500からの fork の進捗と会計分離、981要求・39,240トークン、残留予約0、H1 記憶整理36件。追加の600 checkpoint 復元でも600ターン・記憶ヘッド1件・利用量981行が一致。|
|Python 250＋250＋100|PASS。250・500で同じ試行を停止・継続し、正常600・観測24件・checkpoint 500/600、住人ごとの観測と本文、H1 記憶整理108件、2,414要求・96,560トークンと残留予約0を照合。600 checkpoint を別の停止済み試行に復元し、600ターン・記憶ヘッド3件・利用量2,414行を元 DB と比較して一致。|
|B1 研究専用検証・IR-06|現在／旧版の研究容器7変種拒否と正規対照、研究 Python 5件、研究 state の共通18ベクトルと再起動・receipt、現行／旧 DEV の restore／fork 拒否を再実行。合成正例12件で37点を校正し、負例18プロセスの392拒否・staging 単独の追加3拒否で禁止到達0。IR-06 JSON の SHA-256 は `0d605cea3be07a4e4ae54a7e22485cfb2c8597934eedeb8adc4add8cd868ac25`。配布用 DEV に試験フックなし。|
|#149 R4〜R8|計数済み予約と凍結 payload 照合、臨時整理の承認前拒否と送信後状態保全、公式固定モデルの出力下限と等号、原イベント4,096／4,097 の境界を既存回帰で再実行。R6 の固定 localhost TLS 2件は通常 feature の隔離試験で通過。無予約の実ソケットを許さない DEV feature で同じ通常製品用 R6 を起動する予備試験はシナリオを進めなかった。実験専用のループバック TLS では H1 の Summary 非推論と違反時の保全も成功。|
|全体品質|通常 Rust workspace 518件、DEV 317件・Native 統合15件、通常 Python 56件、UI 53件と関連画面の8シーンが成功。既存除外は通常 Rust 25、DEV 18、Python 長時間オプトイン2（上記で別実行）。Tauri 型検査、Clippy（既存警告4件）、整形、文書・リンク・差分検査が成功。|

B1-1 は現行と対象旧版の実 open、B1-2 は共通検証、B1-3 は隔離・再起動・receipt、B1-4 は拒否・通常製品と研究経路の分離、B1-5 は合成の統合経路で照合する。P4A-IR-01・02・06・07 と P4B1-IR-01〜03 の要件は [受入条件と追跡](REVIEW_TRACEABILITY.md) に従う。#149 の R4〜R8 は製品側の既存回帰と [H1 レビュー対応](../design/memory-capacity/H1_PROVISIONAL_REVIEW_RESPONSE.md) を参照。

374ターンの既存 H1 研究ゴールデンを読取り専用で再実行。178候補から正準本文、SHA-256 `4a692293d6ed87706bfd6ca7096a3c2d7b02e0eb4a737ce01de18a3e9d34f0ba` と3,993単位を照合し、4入力ファイルの SHA-256 が実行前後で一致した。その他の旧証跡は旧仕様・安全契約の参照に使用。長時間 Fake の合否は今回の実行による。

GitHub CI は未実行。物理電源断、実プロバイダー、実モデル計数は今回の検証範囲外。実 LLM、有料 API、実計数、モデル一覧取得、実推論接続は各0件。Phase 3b-2 以降の HOLD、Phase 3c の NOT READY と B2 の個別承認待ちを維持する。

## 最終統合の再発防止

現状は個人所有の非公開リポジトリ。管理権限があり、main の保護は無効・必須チェック0。rules API は GitHub Pro または公開化を要求して403。GitHub のマージ API の `sha` は PR HEAD を照合する。[マージ API](https://docs.github.com/en/rest/pulls/pulls#merge-a-pull-request)

- 現状の運用では、PR 単位の開発を並行し、main のマージ担当と時間枠を一つにする。枠の中で公開 base と PR HEAD を読み、`git merge-tree --write-tree <base> <head>` で候補ツリーを固定する。前回の検証と組合せが異なる場合は候補を隔離ビルドで再検証し、承認を得る。マージ直前に両 SHA を再照合して承認済み HEAD を指定する。マージ完了・fetch 後に第1親・第2親・ツリーを照合する。枠の外からの書込みは運用上の調整を要し、API 自体には base の条件指定がない。
- プランと管理承認が揃えば、必須チェックと strict な最新 base 要件を有効にし、合成回帰を必須にする。チェックを出せる CI と、更新時に再検証する運用が必要。[保護ブランチ](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches)
- マージキューは組織所有または対象プランへの変更を要する。個人所有の現在の非公開リポジトリでは利用できない。採用時は `merge_group` に必須チェックを設定して、キュー上の実候補を検証する。[マージキュー](https://docs.github.com/en/enterprise-cloud@latest/repositories/configuring-branches-and-merges-in-your-repository/configuring-pull-request-merges/managing-a-merge-queue)

GitHub 設定への変更はない。今回の推奨は最初の直列化手順。PR #152 の統合は独立レビュー・利用者承認後。

## 再現

```powershell
cargo +1.99.1 test --offline --locked -p mederium-desktop --features experiment-dev --lib experiment::integration_contracts::reaches_500_and_600_without_starting_an_extra_native_cycle -- --exact
cargo +1.99.1 test --offline --locked -p mederium-desktop --features experiment-dev --lib --test experiment_worker
# 現行の実験専用 worker と固定 dc8f8ac の互換試験 worker を環境変数で指定。
$env:MEDERIUM_TEST_600='1'
python -B -X utf8 -m unittest scripts.tests.test_experiment_campaign_acceptance.CampaignAcceptance.test_full_handoff scripts.tests.test_experiment_campaign_acceptance.CampaignAcceptance.test_baseline_three_segments -v
# IR-06 は Cargo が表示する DEV ライブラリ試験 exe を渡す。
python -B -X utf8 -m scripts.tests.ir06_evidence <試験exe> target/ir06-integration-fix.json
cargo +1.99.1 test --offline --locked --workspace
cargo +1.99.1 test --offline --locked -p mederium-desktop --lib local_resource_tls_pressure_ -- --ignored --test-threads=1
```

ローカルの詳細出力と比較結果は専用 worktree の `target/matrix/`。過去の独立レビューと統合時の報告書は別 worktree に保持。

## 独立再レビュー対応 B1-MR-01

正規の H1 入力は非空の候補配列で、各行は文字列の `id` と `text` を持つ JSON オブジェクト。従来の Serde 構造体は位置配列も読めたため、正しい凍結 digest と承認を与えると外部予算の最終予約を通過した。候補行ごとの元の JSON を保持し、オブジェクト構文を要求してから既存の厳格なデシリアライズを適用する。未指定・型違い・未知・重複フィールド、空 ID、SYSTEM、版、承認範囲の検査は維持する。

| 段階 | 独立指摘への対応 |
| --- | --- |
| Red `a3ec3b3` | 計数と生成の各位置配列が、最終予約1件、消費0件、計測用 Fake 呼び出し1件に達することを再現。実通信0件。 |
| Green `1128aa5` | 各候補のオブジェクト構文を要求。位置配列と混在を含む負例を拒否し、正規オブジェクトは両用途で製品経路の最終予約を通過。 |
| Refactor `c85099f` | 変異した入力ごとの digest を使い、分類前拒否と最終予約での承認拒否を個別に確認。SYSTEM と版の不一致、用途別承認と本人記憶の scope 欠落を含む。負例は計数・生成とも外部予算予約、消費、Socket 送信、Fake 送信が各0件。 |

再現は Windows x64 で `cargo +1.99.1 test --offline --locked -p mederium-desktop --features experiment-dev --lib rejects_invalid_candidates_before_wire -- --nocapture`。実装用 worktree の `target/matrix/mr01-red.log`、`mr01-green.log`、`mr01-refactor.log` を参照。Fake は正規入力の通過と禁止入力の到達数を測り、Socket へ接続しない。

修正 HEAD の試験と、公開 main を第1親とする候補ツリーでの試験を区別する。検証した両親・候補ツリーの SHA と回帰結果は [PR #152](https://github.com/mikoto2000/Mederium/pull/152)・[Issue #151](https://github.com/mikoto2000/Mederium/issues/151) に記録する。最終統合前は main と PR HEAD の両方を照合し、いずれかが変わった場合は新しい組み合わせで候補を再検証する。最終統合は単一担当で直列化し、独立再レビューと利用者承認を待つ。
