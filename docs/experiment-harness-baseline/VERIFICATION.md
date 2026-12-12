# Baseline ビルドの検証と再現

設計条件は `mederium-old-memory-600-v1`。[計画・実利用の承認台帳](https://github.com/mikoto2000/Mederium/pull/133) と [データ・監視契約](CONTRACTS.md) を参照。通常利用中のDB・実会話・実SOUL・実資格情報は試験に使用していない。

## 最終受入レビュー後のビルド

製品基線は `d919e7740997135b3b6f77bb6822d9ea05bcd9c0`。今回のRust workerとPython ownerはともに `19b8bafe8d276dd7ed1d7c55fdde9351769bee60`。合成試験に使用したWindows x64デバッグPEのSHA-256は `2193f6bc87a4b4ff3323a1a779e35b2c282db0456c0f8e945235d4f1647c085d`。試行、原本との比較、回帰の結果は[レビュー対応記録](REVIEW_RESPONSE.md)を参照。

~~~powershell
git worktree add --detach $freshCheckout 19b8bafe8d276dd7ed1d7c55fdde9351769bee60
Set-Location $freshCheckout
cargo build --offline --locked -p mederium-desktop --features experiment-dev --bin mederium-experiment-dev
Get-FileHash -Algorithm SHA256 target/debug/mederium-experiment-dev.exe
~~~

同じコードとCargo.lockでビルドし、配備するPEのバイト列を個別に固定する。今回の試験では生成後に専用の `target/acceptance-f01-f04-19b8baf/` に複写して使用した。rustc 1.99.1・cargo 1.99.1、ターゲットはx86_64-pc-windows-msvc、Pythonは3.12.10。製品基線と実行許諾は[計画PR](https://github.com/mikoto2000/Mederium/pull/133)で照合する。

## 独立レビュー前のビルドの同定

|項目|固定値／確認方法|
|---|---|
|製品基線|d919e7740997135b3b6f77bb6822d9ea05bcd9c0、#123|
|実験workerのソース|f8f147c8d5fe6253967921d7fba3110077328617。以後のPythonと証跡の変更はCargo入力への差分ゼロ|
|Python owner・独立監視・収集|b1b8c599b7f2b6cefb25114023c82a5630f8b842|
|対象とコンパイラ|x86_64-pc-windows-msvc、rustc 1.99.1 (58cf8f9c3)、cargo 1.99.1、Python 3.12.10、Cargo.lock固定|
|試験したworker、SHA-256|target/sealed/debug/mederium-experiment-dev.exe、`31c4979b3339ec2c964e8baeca00637fa1bec1adf884589e25776680dc2ea80e`|
|checkpointとの互換ビルド識別子|`581b2c9992dc480d5eefcfa45b0042ce4e7ff114ed7b71f919bfada154b49171`。ビルド入力からworkerが算出|
|本運転の条件識別|Phase 3bで上記のバイナリSHA・owner版・原資料照合値・凍結した私有planの正規JSON digest・trial IDを紐付ける。実行許諾と最終条件digestは未発行|

再生成時は #134 のソースから独立checkoutを作り、下記を実行する。生成物の実バイトを毎回照合する。コンパイラ、PE/PDB、ビルドパスが異なる再ビルドでは別のSHAになりうる。

~~~powershell
git worktree add --detach $freshCheckout b1b8c599b7f2b6cefb25114023c82a5630f8b842
Set-Location $freshCheckout
cargo build --offline --locked --target-dir target/sealed -p mederium-desktop --features experiment-dev --bin mederium-experiment-dev
$env:MEDERIUM_TEST_WORKER=(Resolve-Path target/sealed/debug/mederium-experiment-dev.exe).Path
Get-FileHash -Algorithm SHA256 $env:MEDERIUM_TEST_WORKER
~~~

基線からの製品側記憶コード差分は、既存の可視経験投影関数のRust内可視性とDEV用の再エクスポートのみ。domain・engine、旧整理・確定・登録、通常会計・抽選・元気・公開ルールに変更なし。`compression_turn_count` が通常100経験到達で古い20%を選ぶ。サイズ目標は素材の半分切上げ、プロンプトはsummary-v2。memory_rules、resource_payload、G2記憶回帰で照合。#132を含むmainのツリーはこのバイナリの入力に入らない。共通基盤差分については main b85062f に対して `git merge-tree --write-tree --name-only origin/main HEAD` で機械的な適用可能性を確認した。Candidateの実行検証は別試験。

## 段階ごとの検証

|工程・判定|Red／差分の起点|Green・整理・証拠|
|---|---|---|
|0 設計確定 PASS|基線側の用途設定、境界計量、不変な確定後本文、独立更新の不足を確認|計画 #133 の決定・承認・実運用の3つを分け、運転手順と未承認提案を更新。設計文書の工程にコードRedは適用しない|
|1 E1 PASS、050b85a|旧validatorは能力契約を受け付けない。違反注入前の合成providerは整理を成功扱い|既存の目的別payload/G2検査を使用。TLS loopbackで4用途を実測、Summaryにだけnone。違反時は試行停止、確定jobとhead更新0、請求対象要求数を照合。API種別・能力版・サポート不一致拒否。fork後も能力書証と設定を保持し、子試行は新しい資格・許可を要する|
|2 E2 PASS、11926d5|旧観測JSONにresidentMemoryが存在しない|同一transactionのG2記録から住人別に計測。異なる経験数、本人/他人のSelf、正常25と物理26、沈黙、英字・日本語・絵文字を独立の期待値と照合。短期8バイトの別ターン投影が3単位、再読は同値。初期持続力評価前の元気は未生成の理由付きnull。予定境界では欠損を拒否|
|3 E3 PASS、533c8ee、1231439|基線に確定参照・失敗履歴がなく、高ケース401ページが256を超過。枠予約と切替receipt欠落のテストで不足を再現|確定と同一transactionでsourceを保存。複数確定と失敗、head更新後の保持、未承認取得拒否、source範囲・revision・両本文・SHAを照合。512枠を再起動後も保持し513件目を拒否。ページ保存直後のowner終了から同じファイルで復旧。切替前後の参照を除去したreportは不完全となる|
|4 E4 PASS、5b2903f、d5e6c50、69971a3|既存手動更新では監視CLI・発行元からの署名と失効ラッチがない|注入時計で60秒tickを48時間通し、6時間leaseを期限前更新、絶対期限で停止。Nativeの手動経路でも別資源・署名改変、予算/期限変更・更新拒否・owner喪失・競合・残存処理を拒否。重複operationは一つのreceipt。異常停止後の自動resume入口なし|
|5 統合|250で保持する単一試行と、署名付きの前後資源での全区間を追加|外部事業者を使わず実際のCLI・worker・台帳・checkpointを接続。下記のオフライン実行結果を参照|
|6 手順・承認|modeだけ変更した提案を拒否する既存契約を維持|計画側のcheck_proposal.pyを基線と追加実装の両validatorに照合。後者では27観測・2 checkpoint・3本文区間を合成定義で受理。実定義・送信・課金・実接続は禁止状態|

## 回帰・境界・異常系

~~~powershell
$env:RUST_MIN_STACK='8388608'
cargo test --offline --locked --workspace
cargo test --offline --locked -p mederium-desktop --features experiment-dev --lib experiment
cargo fmt --all -- --check
cargo clippy --offline --locked -p mederium-desktop --features experiment-dev --lib
python -B -m unittest discover -s scripts/tests -p 'test_experiment*.py'
$env:MEDERIUM_TEST_600='1'
python -B -m unittest scripts.tests.test_experiment_campaign_acceptance.CampaignAcceptance.test_full_handoff
python -B -m unittest scripts.tests.test_experiment_campaign_acceptance.CampaignAcceptance.test_baseline_three_segments
python -B scripts/check_product.py
python -B scripts/check_docs.py
# 通常製品バイナリはexperiment-devを付けずにビルドする。
cargo build --offline --locked -p mederium-desktop --features desktop-shell --bin mederium
python -B scripts/check_experiment_worker_binary.py $env:MEDERIUM_TEST_WORKER target/debug/mederium.exe
git diff --check
~~~

- 通常製品とDEVは別ビルドで検証した。DEV用の承認ゲートを通常製品の通信テストにも適用した混成feature行列では送信前拒否と待機が生じたため、その実行は中止した。Windowsの既定テストスレッドでは長いasyncテストでスタックを使い切った。Phase 2で使った8 MiBのテスト用スタックで再実行し、DEV31件が通過した。実験用プロセスのスタック設定は変更していない。
- 通常製品のRustワークスペースは475 pass・既定ignore 22・失敗0。DEVは31 pass。Pythonのハーネス回帰は41件中39 pass・明示長時間試験2件をskipし、長時間2件は別コマンドで実施した。checkpoint復元後のG2能力証拠・予算/期限改変拒否の追加確認も通過した。Clippyは成功、既存のneedless_borrow、too_many_arguments、type_complexityの警告3件。fmt、Python AST、製品境界、文書リンク・書式、差分検査が通過。通常製品exeには実験専用markerが混入していない。GitHubには必須チェック結果の掲載がなく、ローカル実行を証跡とする。
- TLS異常・部分usage・Unknownでの予約保持、予算上限、owner消失、送信直後の応答喪失、権限無しのresume/子試行、期限・競合・発行元応答欠測をテストした。不可逆な生成を同一execution IDで再送しない。異常からの復旧操作は明示する。
- 400件の36,000バイト超の合成公開本文と「日本😀A」×7,000の長い本文を格納。1行ごとに採取し404ページ、本文合計14,400,000バイト以上を実際に読み書きした。大きい本文は4分割後に完全復元した。ページ上限512 KiB・試行512ページ。容量不足による開始拒否、ページ保存後の中断と再利用、digest・cursor・省略拒否を別々に検査した。ディスク全体を占有する試験は行っていない。

## セキュリティレビュー

|確認項目|結果と残る実環境条件|
|---|---|
|送信・精算|loopbackで最終dispatch前の経路・予算・資源条件を検証。未許可・失効・Unknownは停止し保留を維持した。互換先の設定と料金根拠は公式経路と別に照合する。実機の価格上界・TLS・資格情報は未確認|
|観測・採取|本人のSelfとPlaceだけを可視投影し、別住人の非公開素材を除外した。参照先の差替え、同意範囲外、破損ページ、候補の確定本文への混入を検証。本文・ソウル・checkpointの実体をGitに含めていない|
|更新権と解放|ownerは署名を生成しない。元条件・lease・operationと発行元署名を検査し、予算・期限・宛先の変更、外部処理残存時のreleaseを拒否した。実発行元の鍵保管・OS権限分離・queue/in-flightの観測元・実データ保持ACLは3bで確認|
|配布境界|通常製品とDEV workerの機能マーカーを別々の実行ファイルで確認。Cargo.lock既収録のringをDEVのみで使用。Pythonへの新規外部依存なし|

## 統合試行の結果

固定workerで再実行した既存の500＋100試行 `0fa736d5-2203-48c1-b218-84e6cc0d279e`（618.2秒、復元子試行 `b16d5321-b91a-4a6f-8843-7b2b57be95fd`）は24観測・2 checkpoint・fork、25件の整理、969 Fake要求／38,760 token、保留0で成功した。次に同じ試行の250＋250＋100へ移し、独立した合成発行元、モデル切替、署名付きdrainと2つのlease解放まで検査した。

固定worker・合成住人1名の試行 `7a542000-f992-4060-8719-84832834a53c` は664.3秒で600正常ターンに到達した。予定24件に初期と切替前後を加え27観測。測定部分1.340〜13.896 ms、中央値5.736 ms。確定25 job、重複を除いた本文30ファイル926,071バイト、checkpoint 7,729,152／8,654,848バイト、969要求・38,760 token、保留0。フェイクの会話品質と利用量は実モデルの見積もりに使用しない。

固定worker・合成住人3名の試行 `7b02dcd8-869b-4f88-af0f-c98720631609` は1,325.4秒で完走した。60秒ごとの監視・発行元署名・更新・drainを使い、両leaseを解放した。600正常のうち沈黙100。定期24件×3名の経験数、可視投影のUTF-8バイト数と推定単位、現行要約、短期・長期digestを最終checkpointのimmutable/read-only DBから別実装で再集計して一致。500時点でも最初の20境界を独立照合した。各境界のwatermarkまでの確定・失敗ジョブ数から求めたrevision・件数も全住人で一致した。初期・切替前後を含む27観測の住人計測時間は1.341〜51.433 ms、中央値22.173 ms。

|合成3名の集計|取得結果|
|---|---|
|区間終了時の確定job累計|250で24、500で60、600で75。各jobの前後・出典・revisionを照合。500と600の共通jobは同じ取得済みreceiptを参照|
|本文採取・checkpoint|重複を除いた80ページ、2,539,578バイト。500／600のDBは16,896,000／19,427,328バイト|
|利用台帳|Fake 2,378要求・95,120トークン。保留の金額・件数・トークン、上限超過件数はいずれも0。仮想料金2,378単位はconservativeCost。実請求0|
|独立検査|最終reportのmaterialsComplete=true。切替失敗を別の合成試行で注入し、正常境界のcheckpointのバイト列とtrialId・到達済み進捗が保存されることを確認|

Fake試行のターン間隔は1秒。旧整理の100経験・20%・相対50%・summary-v2を維持した。監視・更新の48時間相当は別の注入時計試験で検証した。実機の180秒ターンでの推論時間や6時間の実利用許可は未測定。

実際のWORLD/PLACE/SOUL・実プロバイダー・実発行元・実GPUを使用した検証はPhase 3bの承認待ち。実生成／課金／実計数／モデル一覧／実サービスへの接続確認はそれぞれ0件。本番データ・サーバー設定の変更はない。
