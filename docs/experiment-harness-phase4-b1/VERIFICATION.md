# 検証

2026-12-13 JST。Windows x64、Rust 1.99.1、Python 3.12。合成素材と既存の Fake または隔離ループバックを使用。通常利用の DB・実資格情報、固定旧 Baseline、既存の研究素材は検証対象外。

|ステップ|Red と Green の証跡|コミット|
|---|---|---|
|B1-1|旧履歴を持つ通常 SQLite は拒否前に保全ファイルを作成。独立形式で現行・旧版とも7変種を副作用前に拒否。両版の正規 DB open／再 open 成功|`88c42ab`|
|B1-2|検証なしの拒否実装で正例が失敗。型付き検証後、共通ベクトル、型・来歴等の負例が成功|`35b1a50`|
|B1-3|導入未実装で正例が失敗。隔離公開、同一操作の receipt、異なる操作の拒否、再起動と未完了隔離が成功|`81519f0`|
|B1-4|旧 DEV は研究 hello を返せない。新 DEV では合成導入と再起動、Native の禁止操作群、正規起動による再 open の拒否を確認|`1ed5b00`|
|B1-5|正規 checkpoint を対照とし、実 worker が確定した研究容器に差し替えた場合に、現行・旧 DEV の Native restore と CLI fork を拒否。意図書込み、staging、公開の各境界で障害を注入|`6a457ca`、`d6a1638`|

## 実測結果

- 通常 Rust workspace は終了コード0。製品ライブラリは254件成功、23件は既存明示実行用の除外。既存の移行・復旧・会計と新しい形式試験を含む。
- 最終 Rust 差分 `8a99692` のフィルターなし DEV ライブラリは292件成功、16件除外。500・600ターンの Native Fake 境界、loopback TLS の予約・中断、401ページの保全を含む。
- 最終の出典 ID 衝突対策では Red で世界 ID の流用を再現し、Green で研究 Rust 6件が成功（`8a99692`）。Python／Native の ResearchSeed 4件も成功。意図同期前後、staging同期後、公開後の応答消失、実際の staging open 失敗、owner競合、確定後の入力差し替えを検証。
- Native worker 統合15件成功。通常オプションの Python ハーネス回帰は58件中56件成功、600ターンの明示オプトイン2件はこの実行では除外。Python の500＋100長時間オプトインは成功。正常600ターン、境界観測24件、checkpoint 500・600、停止 checkpoint からの fork、整理7件、Fake 952要求・38,080トークン、保留0件を照合。250＋250＋100の追加回帰も成功。同一試行で正常600ターン、境界観測24件（住人別の独立 SQL 監査を含む）、checkpoint 500・600、整理24件、Fake 2,330要求・93,200トークン、保留0件を確認。500＋100の重複分は打ち切り、別の単独実行の完走結果を採用した。
- 通常 Tauri バイナリ構成のオフライン型検査は成功。通常 feature で DEV バイナリを指定すると Cargo が feature 要件で拒否。DEV の型検査と整形、Markdown 347件のリンク・製品境界検査、差分検査は成功。Clippy は終了コード0。差分外の既存警告4件を記録した。
- Python capability 検証の追加 Red では JSON の `true` を数値1として受理し、Green では版の型と capability リストの要素・重複を検査して拒否。`e951a2e`

## 再現コマンド

```powershell
$env:RUST_MIN_STACK = '8388608'
cargo +1.99.1 test --offline --locked -p mederium-desktop --test research_format_open -- --nocapture
cargo +1.99.1 test --offline --locked --workspace
cargo +1.99.1 test --offline --locked -p mederium-desktop --features experiment-dev --lib
cargo +1.99.1 build --offline --locked -p mederium-desktop --features experiment-dev --bin mederium-experiment-dev
$env:MEDERIUM_TEST_WORKER = (Resolve-Path target/debug/mederium-experiment-dev.exe).Path
# 旧版の照合時のみ MEDERIUM_B1_LEGACY_WORKER を旧版の隔離ビルドに設定
python -E -s -B -X utf8 -m unittest discover -s scripts/tests -p 'test_research*.py' -v
$env:MEDERIUM_TEST_600 = '1'
python -E -s -B -X utf8 -m unittest discover -s scripts/tests -p 'test_experiment*.py'
cargo +1.99.1 fmt --all -- --check
cargo +1.99.1 check --offline --locked -p mederium-desktop --features experiment-dev
cargo +1.99.1 check --offline --locked -p mederium-desktop --features app-shell --bin mederium
python -B -X utf8 scripts/check_docs.py
git diff --check
```

版固定と旧版同等条件は [永続形式](PERSISTENCE_FORMAT.md) を参照。実測した旧 DEV worker SHA-256 は `9cef435a9e879528129ec59a4b92e632673555337f9b607a9446f06e1ea43984`。この旧 worker は互換性試験用の隔離ビルド。初回 B1 検証の DEV worker（Rust 差分 `8a99692`、通常とは別の `target/b1-final` を使用）の実測 SHA-256 は `f262aff207ce7cdb9a6069127db03916bd09711e221d08ef25000b5ccf82912b`。

## IR-06 追補の最終回帰

試験対象のソースは `c3a4b88c22092b7791e10f04ab5f9c2f7458a881`。追補文書のコミットに製品コードの差分はない。

- 通常 Rust workspace 成功。通常 Tauri の型検査と DEV の Clippy、整形、文書・リンク・差分検査も成功。Clippy の警告4件は既存箇所。
- 無フィルター DEV ライブラリ296件（既存除外16件）と Native pipe 統合15件が成功。DEV に含まれる500・600ターン境界、観測 v3、TLS、承認、台帳・資源も再検証。
- Python の研究用4件と既存ハーネス56件が成功。除外2件は既存の長時間オプトイン。現行・旧 DEV で、確定容器と空の staging に差し替えた checkpoint の restore／fork が拒否された。
- 旧版 `dc8f8ac` の通常製品 DB open 試験を再実行。7変種を拒否、所有ロック以外の差分0。現行版でも通常 workspace の形式試験が成功。永続形式、排他、原子的公開のコードは変更していない。
- Python の500＋100および250＋250＋100の長時間証跡を再利用した。配布コードの変更は同じ argv を受け取る関数への抽出。承認・計数・送信・観測・checkpoint は従来どおりで、追補の観測は Rust 試験バイナリに限定される。

## 独立レビュー指摘対応後の回帰（2026-12-14 JST）

コードと fixture の検証対象は `c3fe2d2a81f0099cdc91913ce6dd5a2af1406379`。その後の PR HEAD との差分は本資料群のみ。[試験・配布用 exe の SHA-256 と計測 JSON](IR06_EVIDENCE.md)、[各指摘の Red・Green](INDEPENDENT_REVIEW_RESPONSE.md)を参照。

|検証|結果|
|---|---|
|通常 Rust workspace|PASS。通常版のライブラリ254件成功、既存除外23件。ワークスペース内の統合・他 crate も成功|
|DEV ライブラリ・Native pipe|ライブラリ299件成功、既存除外16件。Native pipe 15件成功。合成500／600ターン境界、401ページ、ループバック TLS、最終予約、承認、接続・計数・調停、観測 v3 を含む|
|Python|研究5件と通常ハーネス56件成功、既存長時間オプトイン2件を除外。通常定義 v2 は同一ベクトルを Python と Native initialize で実行|
|IR-06|正例12件、観測37点、負例18プロセス。禁止操作392件、staging 単独での追加状態拒否3件。到達は各0|
|通常 open・restore／fork|現行と旧版 `dc8f8ac` の実 open を再実行。7変種ずつ拒否し、許容する所有ロックを除くファイル差分は0。通常 DB 対照は受理。現行・旧 DEV の確定容器／空 staging の restore・fork を再実行|
|型・整形・静的・文書|通常 Tauri 型検査、DEV Clippy（既存警告4件）、Rust 整形、文書・リンク・製品境界検査、Git 差分検査は成功|
|GitHub チェック|未実行。上記はレビュー対象のコード・fixture と同じ専用 worktree でのローカル検証|

Python の500＋100、250＋250＋100の長時間 Fake 実測は先行証跡を再利用した。IR-01 は試験条件でのみ計測を加え、IR-02 は研究入力の先行検証、IR-03 は研究専用ストアの隔離判定に限定した。通常の進行・計数・観測・保存は既存経路のまま。DEV の500／600ターン境界と Python の既定回帰は再実行した。既存試験の除外条件の変更はない。

Red 出力は専用 worktree の `target/b1-evidence/ir01-red.log`、`ir02-red.log`、`ir03-red.log`。今回の通常・DEV・Python・現行と旧版の open・Tauri・Clippy の出力は同じディレクトリの `rereview-*.log`。

## ローカル証跡

専用 worktree の `target/b1-evidence/` に、両版の実 open、導入障害、Native、通常 workspace、DEV、Python 回帰の主要出力を保存。合成600ターンの追加作業領域、バイナリ、DB 本体は専用 worktree または専用試行領域にあり、Git に登録しない。既存設計の B1 見積もりは5〜10人日。今回の時刻と変更規模はコミットで追跡し、人日としての実績換算は行っていない。

## 計測境界

正規 open では DB 全バイトと副生成物を比較し、所有ロックの生成・不変・解放を独立測定した。研究の Native pipe では拒否前後の全試行ファイルの内容を比較した。排他中の `owner.lock` はバイト比較から除外し、所有・解放は別に試験する。正規 restore の宛先に SQLite が生成されないことも検査する。receipt の実行・ターン・整理・会計増分は0、usage は未報告。研究 worker に通常の dispatch／台帳／資格情報を渡す構成がないことを確認した。

IR-06 追補では、台帳 open・資格情報保管・grant・lease・G2・送信口を同じ負例プロセスで個別計測した。[実入口と正負の計測結果](IR06_EVIDENCE.md) を参照。通常版の Tauri invoke 登録表に汎用 DB 取込み・checkpoint restore は存在せず、対応する通常版の取込み起動試験は対象外。旧 DEV の restore は研究固有の名前空間を拒否。確定容器を正規 checkpoint の状態ファイルへ差し替えてファイル digest を合わせる試験は現行・旧 DEV で実施した。Native は `IncompatibleSnapshot`、CLI fork は `ArtifactDigestMismatch`。fork のローカル手続 journal は既存挙動どおり残るが、両入口とも宛先の G2 DB を作らず、元の checkpoint も変化しない。通常の利用者保管や実環境を参照する試験は実施しない。実 LLM、有料 API、計数、モデル一覧取得、実サービスへの接続は各0件。
