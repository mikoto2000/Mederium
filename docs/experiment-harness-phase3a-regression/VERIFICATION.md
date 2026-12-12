# 検証記録

AR-01〜AR-03 修正後の記録は [今回の検証](AR_VERIFICATION.md) に記載する。以下は初回実装時の記録。

2026-12-12、Windows x64、Rust 1.99.1、Python 3.12.10、Node 24.22.1。origin/main `389b42d` から専用worktreeを作成した。通常利用のmainと他のworktreeは検証に使っていない。DEV用の合成データ、明示的なlocalhost TLS、Fake、注入時計を使用した。実LLM・有料API・実計数・実モデル一覧・実サービス接続はいずれも0件。

## 再現から修正まで

| 段階 | Red | Green・変更点 |
| --- | --- | --- |
| 元の統合回帰 | 同一mainのworkerとPythonで47件中29成功、14失敗、2エラー、2 skip | [個別の失敗と影響](ROOT_CAUSE.md)。閉鎖記録のworld-schemaの最小再現と一致 |
| 契約・早期拒否 | 新版の正例を旧validatorが拒否 | `657d487`。strictな現行定義、凍結版、実worker照会・initializeの共通ベクトル |
| 製品の評価と観測 | 容量の観測キーがなくKeyError。実験初期化に暫定容量の直接投入を発見 | `5a3aa96`。製品経路による評価と採否・精算、同一境界の容量観測。Native 500+100から試験用容量の直接投入を除去 |
| TLS・本文・承認 | 新しい記憶力評価の1要求分の費用差、18ターンでは記憶整理が発動しない2件、空のSOUL・予約語入りの原文をNativeだけが受理 | `02fc5f5`。評価利用量を照合し、合成会話を38ターンまで実行。Nativeも入力原文・ID・nullの有無を確認。previewにplanのdigestを固定 |
| 住人別容量 | 全員に同じ合成応答を返すと別のSOULも8,000/4,000となる | `fbad0ff`。合成TLS応答の2軸を明示し、異なる住人の2組の確定値と別executionを確認 |
| 旧件数を前提とした事後監査 | 正常完走した新方式の3名試行に対し、再集計が旧試行の75件を要求して失敗 | `36ee431`。G2と確定イベントのjob ID集合・件数を照合。複数ページを横断して欠落資料の拒否を確認。分岐時は親の確定集合と比較 |
| 旧観測の読取互換 | 現行の容量項目がない旧E2観測を読取専用検査が拒否 | `c03df0b`。旧定義の読取検査と新しい実行時契約を分離。現行の観測欠損・旧定義での実行は引き続き拒否 |

21件の言語非依存ベクトルで現行の正常定義2件（異なるSOULを含む）と異常19件をPython validator・実Rust initializeに入力。旧WORLD、混在、未知、欠落、型、範囲、非対応版、秘密様文字列、本文改変、欠落nullで古い承認digestを使う例を含む。別に未承認proposalとmodeだけを変えた2件をCLIで検査し、3件ともjournal作成前に拒否。版不一致は試行とownerの取得前に診断できる。

## 検証範囲

| 項目 | 結果と観測内容 |
| --- | --- |
| 通常 Rust workspace | 489成功、失敗0、既定ignore 23。DEVと通常製品を別ビルドで検証 |
| 実験DEV | 32成功。Nativeの厳密500→600停止、restore、HTTPS最終予約、Unknown、競合する停止、所有者喪失、drain、異常停止、期限を含む |
| Native外部プロセス | 定義版導入後、旧起動引数のままの独立Rustクライアントで15件が失敗。起動時の契約指定、言語共通fixture、初期評価2件と判断1件の予算境界に更新。生のパイプからの停再開・異種ビルド/破損checkpoint拒否を含む15件を検証 |
| Python通常 | 55件中53成功、既定の長時間2件skip、失敗・エラー0。別枠2件は下表の長時間試験 |
| TLS | loopbackでの住人2名の容量8,000/4,000と14,000/5,000（別execution ID）、記憶力評価の不採用・usage保全、Summaryだけのeffort=none、違反時の不採用、再起動・資格情報・モデル変更。通常Rustの既定ignore中、記憶力評価不採用・timeout、2住人の順次整理、本人の記憶だけの圧縮の3件を個別に実行し成功 |
| E2・E3・F02 | 住人別の本人投影、境界内の容量・元気・記憶revision、確定時の元出典集合・前後本文・差分。再封印した改変ページも拒否。404ページ相当の分割・再構成と512ページ・256 MiB上限、同一ページの再取得を検査 |
| E4・F01・F03・F04 | 独立した発行元による署名付き監視、欠測・更新拒否、停止と最終予約の直列化、drain・新しい利用権・明示resume。48時間の注入時計、最終2観測の期限丸めと期限到達後の予約拒否。異常停止後の自動resumeは発生しない |
| UI・通常製品 | UI 52成功、production build成功。通常exeとDEV exeで専用マーカーの存在・排除を実測。product境界チェック成功 |
| ビルド・静的検査 | cargo fmt・clippy成功。Clippy警告4件。既存3件に、共有した記憶力評価関数の引数8個に対する警告1件が加わった。DEVテストビルドに既存の未使用fixture警告あり |
| 対象外 | 既定ignore全体は一括実行していない。実サービス、実資格情報、実モデルの会話品質・速度・料金は未検証 |

## 合成600ターンの受入結果

| 指標 | 合成住人1名 | 合成住人3名 |
| --- | --- | --- |
| 同一試行の停止境界 | 500→600 | 250→500→600 |
| 正常ターン / 沈黙 | 600 / 257 | 600 / 100 |
| 確定整理job | 7 | 累計6→18→24 |
| Fake要求 / トークン | 952 / 38,080 | 2,330 / 93,200 |
| 外部台帳保留・超過 | 0・0 | 0・0 |
| 試行 ID | `9bbdb74f-9ef9-402b-993e-28a24fc13584` | `cdcc7e17-0a96-4889-b578-d00d1898525e` |
| 定義 SHA-256 | `4cdfd75543d1c9de7708ba0000ab0e29d9a4adffd04b6721c8b6aa6dc2d1113f` | `1ef2ea076d0a68b6b1ad0baa61383035e04b772ec2f4550c2001161ca0528467` |

3名の試行で定期24、初期1、モデル切替前後2の計27観測を照合した。各定期境界を最終checkpointの読取専用独立集計と比較。確定job24件・出典manifest24件、Experience 4,592件、PreviousSummary 21件、公開606行、差分53ページ（2,687,884バイト）。全2,330 executionのG2利用量と外部台帳をIDごとに照合。利用権2件はReleased。出典を除外して全ページの件数・cursor・SHAを再計算した複製はFrozenMemorySourceMismatchとなった。別試行 `dd93255b-07a4-4854-b1ff-9b444eaeafe3` はCP500の18出典manifestを引き継ぎ、旧jobを再採取できた。

3名のCP500 DBは17,010,688バイト、SHA-256 `8605068fd3b4a355d226009aaf0bad48725ec3063cc889a9e90b66dbbd317392`。CP600 DBは19,714,048バイト、SHA-256 `ae129a47aa8c54d4aaafa762bfbe420dd2b2dcd8a04c86c006949c3724d0d59c`。compatibleBuildは共通の `5f9498068a198070b024645ddf4998b834c18bc66055a775149f23b256af5ac8`。

異なる実装ビルドで作成した合成CP500を最終workerへ渡す実験も行った。復元はexit 3 / `IncompatibleSnapshot`、親試行のsnapshotは前後で一致した。

3名試行を再検証するには、テストが表示した試行フォルダーとUUIDを `python -B -m scripts.tests.experiment_acceptance_recount <directory> <trial>` に渡す。`--fork-worker <exe> --fork-directory <未作成の専用フォルダー>` を追加すると、CP500から別試行へ復元し、継承した確定ジョブの出典と本文を再採取する。新しいモデル利用権を発行せずに確認できる。

合成応答が短い場合も長期記憶の容量上界や再試行を独立に確認する。通常製品の `over_capacity_final_summary_retries_at_most_once_with_known_world_usage`、`oversized_candidate_with_unknown_usage_spends_no_capacity_retry`、`capacity_retry_slot_and_dispatch_facts_survive_reopening` で上限超過時の採否・回数・会計を検証した。固定旧版の発話率・記憶整理件数は新方式の期待値に使用していない。

既存のGitHub Actionsワークフロー Documentation・Product Foundation は確認時ともに `disabled_manually`。Windowsジョブに共通ベクトルの適合性試験を追加した。上記の合否はローカルの同等ツリーで得た結果。Tauri起動構成テスト3件、旧依存の退役境界36件、UI書式・Python AST・文書リンク・差分も確認した。

## 再実行

[製品定義の検証手順](DEFINITION_CONTRACT.md)のworkerを指定した上で、以下をリポジトリ直下から実行する。長時間試験を通常試験から外す既存の環境フラグは維持した。

```powershell
$env:RUST_MIN_STACK='8388608'
cargo test --offline --locked --workspace
cargo test --offline --locked -p mederium-desktop --features experiment-dev --lib experiment
cargo test --offline --locked -p mederium-desktop --features experiment-dev --test experiment_worker
cargo fmt --all -- --check
cargo clippy --offline --locked -p mederium-desktop --features experiment-dev --lib
python -B -m unittest discover -s scripts/tests -p 'test_experiment*.py' -v
$env:MEDERIUM_TEST_600='1'
python -B -m unittest -v scripts.tests.test_experiment_campaign_acceptance.CampaignAcceptance.test_full_handoff
python -B -m unittest -v scripts.tests.test_experiment_campaign_acceptance.CampaignAcceptance.test_baseline_three_segments
npm ci --offline --ignore-scripts
npm test
npm run build
cargo build --offline --locked -p mederium-desktop --features desktop-shell --bin mederium
python -B scripts/check_experiment_worker_binary.py $env:MEDERIUM_TEST_WORKER target/debug/mederium.exe
python -B docs/experiment-harness-phase3a/check_proposal.py --harness-root .
python -B scripts/check_product.py
python -B scripts/check_docs.py
git diff --check
```

## 保全庫照合

開始前と最後にCLOSEOUT_SHA256.jsonの41項目とevidence-sha256.jsonの256項目をそれぞれ実ファイルから照合し、全件一致した。索引自身のSHA-256も前後で一致した。

| 索引 | SHA-256 |
| --- | --- |
| CLOSEOUT_SHA256.json | `72b6f9e438341f34018217b0c6ea4be022d31c4fa635502447351dce798e7054` |
| evidence-sha256.json | `30dcb3eaf2ffbea8342590877365ce8cff2fa0c14aa96d85356f8d37983583cf` |

旧workerのSHA、固定ソース、両試行のjournal、checkpoint、独立レビューzip、引き継ぎ資料も含む。保全コピーから展開した一時複製で、受入済み試行 `23e7a766-ca9b-4202-b1f6-06ef7491d794` と旧試行 `fe2d7d36-8a99-4955-8eeb-8113560679e2` の各3区間を読取再検証した。最終eventCursorはそれぞれ10,093と10,018。旧2試行の再集計でもjob数は各区間24/60/75となり、出典を1件除外して再封印した複製を両方とも `FrozenMemorySourceMismatch` で拒否した。旧試行の再運転はしていない。

本検証の現行DEV exeのSHA-256は `ff1c39696efa1417d232c8926ec8d41e5d581134e4798ebedc52bf4a857d48f5`、通常製品exeは `f961fe6c5a92c9b7516f406545628b9b92ae444327a749e847c3e4c46240d8b4`。これらは今回検査した実ファイルの識別子で、保全済みBaselineの配布workerは別のハッシュで固定されている。
